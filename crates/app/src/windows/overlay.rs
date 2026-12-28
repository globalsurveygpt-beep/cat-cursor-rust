//! The cat on the screen. Runs on its own thread, so nothing else ever makes it stutter.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Once};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cat_core::follower::{Follower, MouseSample};
use cat_core::library::Look;
use cat_core::maths::P2;
use cat_core::rng::Rng;
use cat_core::yarn::{Area as Room, Yarn};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{DWM_TIMING_INFO, DwmFlush, DwmGetCompositionTimingInfo};
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, BLENDFUNCTION};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

use super::desk::{self, Heard, Hearing};
use super::dib::Dib;
use super::pointer;
use super::screen::{Screen, raise};
use crate::cat::{Around, Cat, Pace};
use crate::model::{Wish, seed};
use crate::sounds;

enum Order {
    Wish(Box<Wish>),
    Yarn,
}

/// Replaces the real mouse, for the tests: what it does at a time, or `None` at the end.
pub type Script = Box<dyn FnMut(f64) -> Option<MouseSample> + Send>;
/// Sees every finished frame, for the tests.
pub type Watch = Box<dyn FnMut(f64, &Follower) + Send>;

#[derive(Default)]
pub struct Test {
    pub script: Option<Script>,
    pub watch: Option<Watch>,
    pub hearing: Option<Box<dyn FnMut() -> Hearing + Send>>,
}

pub struct Overlay {
    orders: Sender<Order>,
    stop: Arc<AtomicBool>,
    has_yarn: Arc<AtomicBool>,
    thread: Option<JoinHandle<std::result::Result<(), String>>>,
}

impl Overlay {
    /// `ended` is called when the cat stopped by itself.
    pub fn start(wish: Wish, test: Test, ended: impl FnOnce() + Send + 'static) -> Self {
        let (orders, inbox) = channel();
        let (stop, has_yarn) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (stop2, yarn2) = (stop.clone(), has_yarn.clone());
        let live = move || {
            // Also when something panics.
            struct Last<F: FnOnce()>(Option<F>, Arc<AtomicBool>);
            impl<F: FnOnce()> Drop for Last<F> {
                fn drop(&mut self) {
                    pointer::restore(false);
                    if let Some(ended) = self.0.take().filter(|_| !self.1.load(Ordering::Relaxed)) {
                        ended();
                    }
                }
            }
            let _last = Last(Some(ended), stop2.clone());
            Life::new(wish, inbox, yarn2, test).live(&stop2).map_err(|e| e.to_string())
        };
        let thread = std::thread::Builder::new().name("cat".into()).spawn(live).ok();
        Self { orders, stop, has_yarn, thread }
    }
    pub fn wish(&self, w: Wish) {
        _ = self.orders.send(Order::Wish(Box::new(w)));
    }
    /// Throws a ball of yarn, or puts it away.
    pub fn yarn(&self) {
        _ = self.orders.send(Order::Yarn);
    }
    pub fn has_yarn(&self) -> bool {
        self.has_yarn.load(Ordering::Relaxed)
    }
    /// Takes the cat away, and gives the arrow back.
    pub fn stop(mut self) -> std::result::Result<(), String> {
        self.halt()
    }
    fn halt(&mut self) -> std::result::Result<(), String> {
        self.stop.store(true, Ordering::Relaxed);
        let done = self.thread.take().map_or(Ok(()), |t| t.join().unwrap_or(Err("the cat's thread stopped".into())));
        pointer::restore(false);
        done
    }
}
impl Drop for Overlay {
    fn drop(&mut self) {
        _ = self.halt();
    }
}

/// What our windows were told.
#[derive(Default)]
struct Said {
    mouse: Heard,
    grab: bool,
    away: bool,
}
thread_local! {
    static SAID: RefCell<Said> = RefCell::default();
}
const CLASS: PCWSTR = w!("CatCursorLayer");

unsafe extern "system" fn hear(window: HWND, message: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    let note = |f: &dyn Fn(&mut Said)| SAID.with(|s| s.try_borrow_mut().map(|mut s| f(&mut s)).unwrap_or(()));
    match message {
        WM_INPUT => note(&|s| s.mouse.read(b)),
        WM_LBUTTONDOWN => note(&|s| s.grab = true),
        WM_RBUTTONDOWN => note(&|s| s.away = true),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        _ => {}
    }
    // SAFETY: passes on what Windows sent.
    unsafe { DefWindowProcW(window, message, a, b) }
}

/// Things that only need a look a few times a second.
#[derive(Default)]
struct Slow {
    scale: f64,
    swapped: bool,
    volume: desk::Volume,
    level: Option<f32>,
    said: Option<f32>,
    busy: bool,
    menu: bool,
    away: bool,
    deaf: bool,
    since: f64,
    raise: f64,
}

struct Life {
    cat: Cat,
    inbox: Receiver<Order>,
    has_yarn: Arc<AtomicBool>,
    test: Test,
    rng: Rng,
    ball: Option<Ball>,
    slow: Slow,
    last_input: u32,
    /// Which pointer Windows shows because of us.
    pointer: String,
    script_time: f64,
}

impl Life {
    fn new(wish: Wish, inbox: Receiver<Order>, has_yarn: Arc<AtomicBool>, test: Test) -> Self {
        Self {
            cat: Cat::new(wish),
            inbox,
            has_yarn,
            test,
            rng: Rng::new(seed()),
            ball: None,
            slow: Slow::default(),
            last_input: 0,
            pointer: String::new(),
            script_time: 0.0,
        }
    }

    fn live(&mut self, stop: &AtomicBool) -> Result<()> {
        static CLASS_ONCE: Once = Once::new();
        // SAFETY: the class stays registered, and its name and function live as long as the app.
        unsafe {
            // Refused if something in this thread chose already, and then that is fine too.
            _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let app = GetModuleHandleW(None)?;
            CLASS_ONCE.call_once(|| {
                let class = WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(hear),
                    hInstance: app.into(),
                    lpszClassName: CLASS,
                    ..Default::default()
                };
                RegisterClassExW(&class);
            });
        }
        let mut reach = desk::Reach::new();
        if self.test.hearing.is_none() {
            self.test.hearing = Some(Box::new(move || reach.now()));
        }
        let at = desk::pointer().unwrap_or_default();
        self.slow = Slow { scale: desk::scale(at), since: 1.0, ..Slow::default() };
        self.slow.level = self.slow.volume.read();
        let s = self.slow.scale;
        self.cat.follower.jump(P2::new(f64::from(at.x) / s + 60.0, -f64::from(at.y) / s + 30.0));

        // The graphics card can go away at any time: a driver is updated, or a laptop switches to its other one.
        let mut failed = 0;
        loop {
            let began = Instant::now();
            let ran = Screen::new(CLASS).and_then(|mut screen| self.run(&mut screen, stop));
            let Err(e) = ran else { break };
            failed = if began.elapsed() > Duration::from_secs(20) { 1 } else { failed + 1 };
            if failed > 8 {
                return Err(e);
            }
            std::thread::sleep(Duration::from_millis(400));
        }
        Ok(())
    }

    /// Lives until it is told to stop, or the screen is lost.
    fn run(&mut self, screen: &mut Screen, stop: &AtomicBool) -> Result<()> {
        desk::listen(screen.window)?;
        let (mut before, mut skip, mut asked) = (Instant::now(), 1, 1000);
        // Without a graphics card the processor draws the cat, and has better things to do.
        let slow = screen.gpu.is_slow();
        let mut at = desk::pointer().unwrap_or_default();
        while !stop.load(Ordering::Relaxed) {
            self.messages();
            self.orders();
            let now = Instant::now();
            let dt = (now - before).as_secs_f64().clamp(0.001, 0.05);
            before = now;
            at = desk::pointer().unwrap_or(at);
            self.look_around(dt, at, screen);

            let Some(mouse) = self.mouse(dt, at) else { return Ok(()) };
            let left = mouse.left;
            self.step(dt, &mouse);
            self.show(screen)?;
            screen.commit()?;
            if let Some(watch) = &mut self.test.watch {
                watch(self.script_time, &self.cat.follower);
            }
            self.roll(dt, at, left);

            let rolling = self.ball.as_ref().is_some_and(|b| b.yarn.moving());
            let pace = if rolling { Pace::Lively } else { self.cat.pace() };
            if self.test.script.is_some() {
                std::thread::sleep(Duration::from_millis(8));
            } else if pace == Pace::Asleep {
                std::thread::sleep(Duration::from_millis(55));
            } else if pace == Pace::Quiet {
                std::thread::sleep(Duration::from_millis(if slow { 40 } else { 26 }));
            } else {
                asked += 1;
                if asked > 600 {
                    (asked, skip) = (0, frames_to_skip());
                }
                pause(skip, now);
                if slow {
                    std::thread::sleep(Duration::from_micros(16_000).saturating_sub(now.elapsed()));
                }
            }
        }
        Ok(())
    }

    fn messages(&self) {
        SAID.with_borrow_mut(|s| s.mouse.read_waiting());
        let mut m = MSG::default();
        // SAFETY: only the messages of this thread's own windows.
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
    fn orders(&mut self) {
        loop {
            match self.inbox.try_recv() {
                Ok(Order::Wish(w)) => self.cat.wish(*w),
                Ok(Order::Yarn) => match self.ball.take() {
                    Some(_) => {}
                    None => self.ball = Ball::toss(&mut self.rng, self.cat.wish.set.look).ok(),
                },
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        self.has_yarn.store(self.ball.is_some(), Ordering::Relaxed);
    }

    fn look_around(&mut self, dt: f64, at: POINT, screen: &mut Screen) {
        let (s, real) = (&mut self.slow, self.test.script.is_none());
        (s.since, s.raise) = (s.since + dt, s.raise + dt);
        if s.since <= 0.2 {
            return;
        }
        s.since = 0.0;
        s.swapped = desk::swapped();
        screen.cover_all();
        let zoom = desk::scale(at);
        if zoom != s.scale {
            // Moved to a screen with another zoom level.
            let (f, k) = (&mut self.cat.follower, s.scale / zoom);
            f.jump(P2::new(f.pos.x * k, f.pos.y * k));
            self.cat.forget_trail();
            s.scale = zoom;
        }
        let level = s.volume.read();
        if let (Some(a), Some(b)) = (level, s.level)
            && (a - b).abs() > 0.004
        {
            s.said = level;
        }
        s.level = level;
        // SAFETY: these pointers belong to Windows and always exist.
        let waits = [IDC_APPSTARTING, IDC_WAIT].map(|c| unsafe { LoadCursorW(None, c) }.ok());
        s.busy = desk::shown().is_some_and(|c| waits.contains(&Some(c)));
        s.menu = desk::menu_open();
        let hears = self.test.hearing.as_mut().filter(|_| real).map_or(Hearing::All, |h| h());
        s.deaf = hears != Hearing::All;
        s.away = real && (desk::game() || hears == Hearing::Elsewhere);
        if !s.away {
            // The taskbar comes forward whenever it is used.
            screen.raise();
        }
    }

    /// What the mouse is doing. `None` when a test is over.
    fn mouse(&mut self, dt: f64, at: POINT) -> Option<MouseSample> {
        let heard = SAID.with_borrow_mut(|s| std::mem::take(&mut s.mouse));
        // Something was typed if Windows saw input and the mouse did nothing. No key is ever read.
        // Windows hides clicks in administrator programs from us, so there the guess would be wrong.
        let last = desk::last_input();
        let typed = last != self.last_input && heard.events == 0;
        self.last_input = last;
        if let Some(script) = &mut self.test.script {
            self.script_time += dt;
            return script(self.script_time);
        }
        let s = &mut self.slow;
        let (left, right) = if s.swapped { (2, 1) } else { (1, 2) };
        let (left_clicks, right_clicks) = if s.swapped { (heard.right, heard.left) } else { (heard.left, heard.right) };
        Some(MouseSample {
            p: P2::new(f64::from(at.x) / s.scale, -f64::from(at.y) / s.scale),
            left: desk::down(left),
            right: desk::down(right),
            other: desk::down(4),
            left_clicks,
            right_clicks,
            other_clicks: heard.other,
            scroll: heard.scroll,
            volume: s.said.take(),
            busy: s.busy,
            small: s.menu,
            typed,
        })
    }

    fn step(&mut self, dt: f64, mouse: &MouseSample) {
        let around = Around { away: self.slow.away, deaf: self.slow.deaf };
        let (cue, real) = (self.cat.step(dt, mouse, around), self.test.script.is_none());
        if let Some(cue) = cue.filter(|_| real) {
            sounds::play(cue, &self.cat.wish);
        }

        // The arrow becomes the dot. Asked again now and then, because Windows reloads its pointers when the theme changes.
        let (set, s) = (&self.cat.wish.set, &mut self.slow);
        let dot = set.show_dot && !self.cat.typing;
        let want = match () {
            () if !real || !set.hide_pointer || s.away => "own".to_owned(),
            () => format!("{} {}", if dot { "dot" } else { "none" }, s.scale),
        };
        if want != self.pointer || s.raise > 2.0 {
            if want == "own" {
                pointer::restore(false);
            } else {
                pointer::replace(dot, s.scale);
            }
            self.pointer = want;
        }
        if s.raise > 2.0 {
            s.raise = 0.0;
        }
    }

    fn show(&mut self, screen: &mut Screen) -> Result<()> {
        let (cat, s) = (&mut self.cat, self.slow.scale);
        let seen = cat.fade > 0.01 || self.test.script.is_some();
        screen.fade(if seen { (cat.fade * cat.wish.set.opacity) as f32 } else { 0.0 })?;
        if !seen {
            return Ok(());
        }
        screen.trail(&cat.trail(), s as f32)?;
        let (place, rig) = (cat.place(s), cat.rig());
        screen.cat(&cat.picture(&rig, &place.view), &place)
    }

    /// Lets the ball of yarn roll.
    fn roll(&mut self, dt: f64, at: POINT, held: bool) {
        let (grab, away) = SAID.with_borrow_mut(|s| (std::mem::take(&mut s.grab), std::mem::take(&mut s.away)));
        if away {
            self.ball = None;
        }
        if let Some(b) = &mut self.ball {
            b.step(dt, at, held, grab, self.cat.wish.set.look);
        }
    }
}

/// How many pictures of a very fast screen are worth a new cat.
fn frames_to_skip() -> u32 {
    let mut i = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    // SAFETY: the size of the struct is set.
    if unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut i) }.is_err() {
        return 1;
    }
    let r = i.rateRefresh;
    let rate = f64::from(r.uiNumerator) / f64::from(r.uiDenominator.max(1));
    ((rate / 170.0).ceil() as u32).clamp(1, 6)
}
/// Waits until the screen shows the next picture.
fn pause(frames: u32, since: Instant) {
    // SAFETY: a plain call.
    let shown = (0..frames).all(|_| unsafe { DwmFlush() }.is_ok());
    // While the screen is off or nobody is signed in, there is nothing to wait for.
    if !shown || since.elapsed() < Duration::from_millis(2) {
        std::thread::sleep(Duration::from_millis(15));
    }
}

/// The ball of yarn has its own small window, because it can be grabbed.
struct Ball {
    window: HWND,
    yarn: Yarn,
    scale: f64,
    drawn: (u32, Look),
    fresh: bool,
}

impl Ball {
    fn toss(rng: &mut Rng, look: Look) -> Result<Self> {
        let at = desk::pointer().unwrap_or_default();
        let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
        // SAFETY: the class was registered by this thread.
        let window =
            unsafe { CreateWindowExW(ex, CLASS, w!("Cat Cursor yarn"), WS_POPUP, 0, 0, 0, 0, None, None, None, None)? };
        let scale = desk::scale(at);
        let from = P2::new(f64::from(at.x), -f64::from(at.y));
        let mut b = Self { window, yarn: Yarn::toss(from, scale, rng), scale, drawn: (0, look), fresh: true };
        b.paint(look);
        // SAFETY: our own window.
        _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
        raise(window);
        Ok(b)
    }
    fn step(&mut self, dt: f64, at: POINT, held: bool, grab: bool, look: Look) {
        if grab {
            self.yarn.grab();
        }
        let was = self.yarn.moving();
        let p = POINT { x: self.yarn.p.x as i32, y: -self.yarn.p.y as i32 };
        let r = desk::work_area(p);
        let room =
            Room { left: r.left.into(), bottom: -f64::from(r.bottom), right: r.right.into(), top: -f64::from(r.top) };
        // The button may only be noticed a moment after the click.
        self.yarn.step(dt, P2::new(f64::from(at.x), -f64::from(at.y)), held || grab, &room);
        if was || self.yarn.moving() || self.drawn.1 != look {
            self.paint(look);
        }
    }
    fn paint(&mut self, look: Look) {
        let n = (f64::from(cat_art::toys::YARN) * self.scale) as i32;
        let half = f64::from(n) / 2.0;
        let place = POINT { x: (self.yarn.p.x - half) as i32, y: (-self.yarn.p.y - half) as i32 };
        // It looks the same after a small turn, so most of the time only the window moves.
        let turn = (self.yarn.spin * 24.0).round() as i32 as u32;
        if !self.fresh && self.drawn == (turn, look) {
            // SAFETY: our own window.
            _ = unsafe {
                SetWindowPos(self.window, None, place.x, place.y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER)
            };
            return;
        }
        (self.drawn, self.fresh) = ((turn, look), false);
        layered(self.window, &cat_art::toys::yarn(n as u32, self.yarn.spin as f32, look), place);
    }
}
impl Drop for Ball {
    fn drop(&mut self) {
        // SAFETY: our own window, made by this thread.
        _ = unsafe { DestroyWindow(self.window) };
    }
}

/// Shows a picture as a window. Where it is see-through, clicks go through.
fn layered(window: HWND, p: &cat_art::Pixmap, at: POINT) {
    let Ok(d) = Dib::from(p) else { return };
    let blend = BLENDFUNCTION { SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
    let (size, zero) = (SIZE { cx: p.width() as i32, cy: p.height() as i32 }, POINT::default());
    let (to, size, from) = (Some(&raw const at), Some(&raw const size), Some(&raw const zero));
    // SAFETY: everything lives until the call returns.
    unsafe {
        _ = UpdateLayeredWindow(window, None, to, size, Some(d.dc), from, COLORREF(0), Some(&blend), ULW_ALPHA);
    }
}
