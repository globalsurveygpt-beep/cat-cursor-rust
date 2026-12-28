//! The cat on the screen. Runs on its own thread, so nothing else ever makes it stutter.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Once};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cat_art::canvas::Canvas;
use cat_art::effects::{self, Extras};
use cat_art::{sheets, sticker, still};
use cat_core::follower::{Follower, MouseSample};
use cat_core::library::Look;
use cat_core::maths::{P2, V2};
use cat_core::pose::Act;
use cat_core::powers::Powers;
use cat_core::rig::{CANVAS, ORIGIN};
use cat_core::rng::Rng;
use cat_core::style::Animal;
use cat_core::yarn::{Area as Room, Yarn};
use cat_gpu::{Area, View};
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
use super::screen::{Scene, Screen, raise};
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
            Cat::new(wish, inbox, yarn2, test).live(&stop2).map_err(|e| e.to_string())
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

struct Cat {
    wish: Wish,
    inbox: Receiver<Order>,
    has_yarn: Arc<AtomicBool>,
    test: Test,
    follower: Follower,
    powers: Powers,
    rng: Rng,
    ball: Option<Ball>,
    slow: Slow,
    typing: bool,
    last_input: u32,
    /// Which pointer Windows shows because of us.
    pointer: String,
    fade: f64,
    script_time: f64,
    /// The extras are drawn here, and then handed to the graphics card.
    page: Option<cat_art::Pixmap>,
}

impl Cat {
    fn new(wish: Wish, inbox: Receiver<Order>, has_yarn: Arc<AtomicBool>, test: Test) -> Self {
        Self {
            wish,
            inbox,
            has_yarn,
            test,
            follower: Follower::new(seed()),
            powers: Powers::new(seed()),
            rng: Rng::new(seed()),
            ball: None,
            slow: Slow::default(),
            typing: false,
            last_input: 0,
            pointer: String::new(),
            fade: 1.0,
            script_time: 0.0,
            page: None,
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
        self.follower.jump(P2::new(f64::from(at.x) / s + 60.0, -f64::from(at.y) / s + 30.0));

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

            let was = self.follower.pos;
            let Some(mouse) = self.mouse(dt, at) else { return Ok(()) };
            let left = mouse.left;
            self.step(dt, &mouse);
            self.show(screen)?;
            screen.commit()?;
            if let Some(watch) = &mut self.test.watch {
                watch(self.script_time, &self.follower);
            }
            self.roll(dt, at, left);

            // Napping costs next to nothing: the fewer things happen, the longer it waits.
            let (f, act) = (&self.follower, self.follower.anim.act);
            let moving = f.pos.distance(was) >= 0.05 || self.ball.as_ref().is_some_and(|b| b.yarn.moving());
            let quiet = f.idle > 1.5 && !moving && act != Act::Play && self.powers.is_empty();
            if self.test.script.is_some() {
                std::thread::sleep(Duration::from_millis(8));
            } else if act == Act::Sleep && f.idle > 45.0 || self.fade < 0.01 {
                std::thread::sleep(Duration::from_millis(55));
            } else if quiet {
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
                Ok(Order::Wish(w)) => {
                    if w.style.id != self.wish.style.id || w.style.hero != self.wish.style.hero {
                        self.powers.clear();
                    }
                    self.wish = *w;
                }
                Ok(Order::Yarn) => match self.ball.take() {
                    Some(_) => {}
                    None => self.ball = Ball::toss(&mut self.rng, self.wish.set.look).ok(),
                },
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        self.has_yarn.store(self.ball.is_some(), Ordering::Relaxed);
    }

    fn look_around(&mut self, dt: f64, at: POINT, screen: &mut Screen) {
        let (s, f, real) = (&mut self.slow, &mut self.follower, self.test.script.is_none());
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
            f.jump(P2::new(f.pos.x * s.scale / zoom, f.pos.y * s.scale / zoom));
            self.powers.clear();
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
        if typed && !self.slow.deaf && self.wish.set.hide_typing && self.follower.idle > 0.3 {
            self.typing = true;
        }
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
        let (f, set, s) = (&mut self.follower, &self.wish.set, &mut self.slow);
        (f.size, f.allow_sleep, f.toy) = (set.size / 100.0, set.naps, set.toy);
        f.step(dt, mouse);
        let real = self.test.script.is_none();
        if let Some(cue) = f.cue.filter(|_| real) {
            sounds::play(cue, &self.wish);
        }
        if f.idle < 0.05 || s.deaf || f.calm > 30.0 && f.anim.act == Act::Play {
            // Long over: come back and play.
            self.typing = false;
        }
        let hidden = self.typing || s.away;
        self.fade += (if hidden { 0.0 } else { 1.0 } - self.fade) * (1.0 - (-10.0 * dt).exp());
        self.powers.step(dt, &self.wish.style, &sheets::hero_frame(f, &self.wish.style, f.size, self.fade < 0.5));

        // The arrow becomes the dot. Asked again now and then, because Windows reloads its pointers when the theme changes.
        let dot = set.show_dot && !self.typing;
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
        let (f, s, wish) = (&self.follower, self.slow.scale, &self.wish);
        let seen = self.fade > 0.01 || self.test.script.is_some();
        screen.fade(if seen { (self.fade * wish.set.opacity) as f32 } else { 0.0 })?;
        if !seen {
            return Ok(());
        }
        screen.trail(&self.powers.sparks(&wish.style, f.size), s as f32)?;

        let z = s * f.size * f.shrink;
        let (x, y) = (f.pos.x * s - f64::from(ORIGIN.x) * z, -f.pos.y * s + f64::from(ORIGIN.y) * z);
        let (left, bottom) = (x.floor(), y.ceil());
        // The picture keeps its size while the cat makes itself small.
        let room = |n: f32| (f64::from(n) * s * f.size.max(z / s)).ceil() as i32 + 2;
        let (w, h) = (room(CANVAS.x), room(CANVAS.y));
        let at = V2::new(((left - x) / z) as f32, ((y - bottom) / z) as f32);
        let view = View { area: Area::new(0, 0, w, h), scale: z as f32, at };

        let (style, a) = (&wish.style, &f.anim);
        let (rig, picture) = (still::rig(a, style), style.animal == Animal::Picture);
        let extras = picture || effects::active(a);
        if extras {
            let fits = self.page.as_ref().is_some_and(|p| (p.width(), p.height()) == (w as u32, h as u32));
            if !fits {
                self.page = Some(cat_art::canvas::blank(w as u32, h as u32));
            }
            if let Some(page) = &mut self.page {
                page.fill(cat_art::canvas::NOTHING);
                let mut c = Canvas::world(page.as_mut(), view.scale, at.x, at.y);
                let x = Extras { says: &wish.says, code: &wish.code, look: wish.set.look, bones: false };
                let behind = effects::behind(a);
                let draw_extras = |c: &mut Canvas<'_>| effects::draw(c, a, &rig, style, &x);
                if picture && behind {
                    draw_extras(&mut c);
                }
                if picture {
                    sticker::draw(&mut c, a, style);
                }
                if !(picture && behind) {
                    draw_extras(&mut c);
                }
            }
        }
        let page = self.page.as_ref().filter(|_| extras);
        let scene = Scene { rig: (!picture).then_some(&rig), extras: page, extras_behind: effects::behind(a), view };
        screen.cat(&scene, (left as i32, bottom as i32 - h))
    }

    /// Lets the ball of yarn roll.
    fn roll(&mut self, dt: f64, at: POINT, held: bool) {
        let (grab, away) = SAID.with_borrow_mut(|s| (std::mem::take(&mut s.grab), std::mem::take(&mut s.away)));
        if away {
            self.ball = None;
        }
        if let Some(b) = &mut self.ball {
            b.step(dt, at, held, grab, self.wish.set.look);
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
