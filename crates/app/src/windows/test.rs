//! Tries the cat on a real Windows, with real input. Run it with `--self-test <folder for pictures>` and keep the
//! hands off the mouse meanwhile.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use cat_core::follower::MouseSample;
use cat_core::maths::P2;
use cat_core::pose::Act;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BitBlt, CAPTUREBLT, ClientToScreen, GetDC, ReleaseDC, SRCCOPY};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, w};

use super::desk::{self, Hearing, Reach};
use super::dib::{Dib, swap};
use super::overlay::{Overlay, Test};
use super::pointer::{self, fingerprint};
use crate::checks::Log;
use crate::link::{Child, Say};
use crate::model::Model;

fn wait(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
/// Looks for up to three seconds.
fn soon(f: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end {
        if f() {
            return true;
        }
        wait(30);
    }
    false
}

fn send(kind: INPUT) {
    // SAFETY: the size of the struct is right.
    unsafe { SendInput(&[kind], size_of::<INPUT>() as i32) };
}
fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) {
    let mi = MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, ..Default::default() };
    send(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } });
}
/// Presses Shift, which does nothing by itself.
fn key() {
    for how in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] {
        let ki = KEYBDINPUT { wVk: VK_SHIFT, dwFlags: how, ..Default::default() };
        send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } });
    }
}

/// Takes a picture of a part of the screen.
fn shot(file: &Path, r: RECT) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let Ok(mut d) = Dib::new(w, h) else { return };
    // SAFETY: the screen is given back after the copy.
    unsafe {
        let screen = GetDC(None);
        _ = BitBlt(d.dc, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY | CAPTUREBLT);
        ReleaseDC(None, screen);
    }
    let mut p = cat_art::canvas::blank(w as u32, h as u32);
    p.data_mut().copy_from_slice(d.pixels());
    swap(p.data_mut());
    p.data_mut().iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
    _ = p.save_png(file);
}
fn around(p: POINT, r: i32) -> RECT {
    RECT { left: p.x - r, top: p.y - r, right: p.x + r, bottom: p.y + r }
}

type Seen = Arc<Mutex<(HashSet<Act>, u32, P2)>>;
fn watcher(seen: &Seen) -> super::overlay::Watch {
    let seen = seen.clone();
    Box::new(move |_, f| {
        if let Ok(mut s) = seen.lock() {
            s.0.insert(f.anim.act);
            (s.1, s.2) = (s.1 + 1, f.pos);
        }
    })
}

pub fn run(folder: &Path) -> ExitCode {
    _ = std::fs::create_dir_all(folder);
    let mut log = Log::new();
    let slow = cat_gpu::Gpu::new().is_ok_and(|g| g.is_slow());
    log.say("draws with", if slow { "the processor" } else { "a graphics card" });
    let mut m = Model::load(&crate::model::folder(), Vec::new());
    m.set.sounds = false;
    m.select("marmalade");
    scripted(&mut log, folder, &m);
    m.select("voltpaw");
    real(&mut log, folder, &mut m);
    settings(&mut log, folder);
    icon(&mut log, folder);
    login(&mut log);
    pointer::restore(true);
    log.end(folder)
}

/// A made-up mouse, so that every move is seen.
fn scripted(log: &mut Log, folder: &Path, m: &Model) {
    // SAFETY: plain questions.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let s = desk::scale(POINT { x: w / 2, y: h / 2 });
    let (cx, cy) = (f64::from(w) / 2.0 / s, -f64::from(h) / 2.0 / s);
    let (seen, (end, over)) = (Seen::default(), mpsc::channel());
    let acts = seen.clone();
    let script = move |t: f64| {
        let mut m = MouseSample::at(cx, cy);
        let had = |a: Act| acts.lock().is_ok_and(|s| s.0.contains(&a));
        match t {
            ..1.5 => m.p = P2::new(cx + 300.0 * (t * 3.0).cos(), cy + 160.0 * (t * 3.0).sin()),
            ..3.0 => m.left_clicks = u32::from(t > 2.2 && !had(Act::LeftPaw)),
            ..4.0 => m.scroll = 5.0,
            ..5.5 => m.volume = (t > 4.4 && !had(Act::Meow)).then_some(0.8),
            ..7.0 => m.p = P2::new(cx + 160.0 * (t * 25.0).sin(), cy),
            ..10.0 => {}
            _ => return None,
        }
        Some(m)
    };
    let test = Test { script: Some(Box::new(script)), watch: Some(watcher(&seen)), ..Test::default() };
    let began = Instant::now();
    let cat = Overlay::start(m.wish(), test, move || _ = end.send(()));
    let middle = POINT { x: w / 2, y: h / 2 };
    for (ms, name) in [(700, "run"), (1800, "tap"), (1100, "roll"), (1200, "talk"), (3000, "dizzy")] {
        wait(ms);
        shot(&folder.join(format!("screen-{name}.png")), around(middle, 420));
    }
    let ended = over.recv_timeout(Duration::from_secs(20)).is_ok();
    let (secs, done) = (began.elapsed().as_secs_f64(), cat.stop());
    let (acts, frames, _) = seen.lock().map(|s| s.clone()).unwrap_or_default();
    log.check(
        "the cat runs on screen",
        ended && done.is_ok() && frames > 50,
        format!("{frames} frames in {secs:.1} s {done:?}"),
    );
    for a in [Act::Run, Act::LeftPaw, Act::Roll, Act::Meow, Act::Fall] {
        log.check(&format!("shows {}", a.name()), acts.contains(&a), "");
    }
}

/// Real input, sent through Windows itself.
fn real(log: &mut Log, folder: &Path, m: &mut Model) {
    // SAFETY: a plain question.
    let w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let arrow = fingerprint();
    let (seen, hearing) = (Seen::default(), Arc::new(Mutex::new(Hearing::All)));
    let says = hearing.clone();
    let test = Test {
        watch: Some(watcher(&seen)),
        hearing: Some(Box::new(move || says.lock().map_or(Hearing::All, |h| *h))),
        ..Test::default()
    };
    let cat = Overlay::start(m.wish(), test, || {});
    let saw = |a: Act| seen.lock().is_ok_and(|s| s.0.contains(&a));
    let now = |h: Hearing| *hearing.lock().expect("nobody panics while holding it") = h;
    wait(1500);
    let dot = fingerprint();
    log.check("the arrow turns into a dot", dot != arrow, "");

    for i in 0..40 {
        mouse((0.3 * 65535.0) as i32 + i * 655, 32768, 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE);
        wait(15);
        if i == 30 {
            shot(&folder.join("live-hero.png"), around(desk::pointer().unwrap_or_default(), 300));
        }
    }
    wait(900);
    let at = desk::pointer().unwrap_or_default();
    log.check("a made-up mouse moves the pointer", (f64::from(at.x) - 0.69 * f64::from(w)).abs() < 12.0, at.x);
    log.check("follows the real pointer", saw(Act::Run) || saw(Act::Walk), "");
    let (s, p) = (desk::scale(at), seen.lock().map(|s| s.2).unwrap_or_default());
    let far = p.distance(P2::new(f64::from(at.x) / s, -f64::from(at.y) / s));
    log.check("stands at the real pointer", far < 45.0, format!("{far:.0} points away"));
    shot(&folder.join("live.png"), around(at, 300));
    let mut name = [0u16; 64];
    // SAFETY: there is room for 64 letters.
    let n = unsafe { GetClassNameW(WindowFromPoint(at), &mut name) } as usize;
    let under = String::from_utf16_lossy(&name[..n]);
    log.check("clicks go through the cat", !under.starts_with("CatCursor"), under);

    mouse(0, 0, 0, MOUSEEVENTF_RIGHTDOWN);
    mouse(0, 0, 0, MOUSEEVENTF_RIGHTUP);
    wait(600);
    log.check("hears a right click", saw(Act::RightPaw), "");
    for _ in 0..6 {
        mouse(0, 0, -120, MOUSEEVENTF_WHEEL);
        wait(60);
    }
    wait(300);
    log.check("hears scrolling", saw(Act::Roll), "");
    cat.yarn();
    wait(500);
    log.check("throws the yarn", cat.has_yarn(), "");
    shot(&folder.join("yarn.png"), around(at, 420));
    cat.yarn();
    wait(300);
    log.check("puts the yarn away", !cat.has_yarn(), "");

    m.set.hide_pointer = false;
    cat.wish(m.wish());
    wait(500);
    log.check("shows the arrow when asked", fingerprint() == arrow, "");
    m.set.hide_pointer = true;
    cat.wish(m.wish());
    wait(500);
    // Typing hides everything, but clicks in an administrator program must not be mistaken for typing.
    let reach = Reach::new().now();
    log.check("asks Windows what it may hear", reach == Hearing::All, format!("{reach:?}"));
    key();
    log.check("typing hides the dot", soon(|| fingerprint() != dot && fingerprint() != arrow), "");
    now(Hearing::Administrator);
    log.check("the dot is back in an administrator program", soon(|| fingerprint() == dot), "");
    key();
    wait(700);
    log.check("and stays there", fingerprint() == dot, "");
    now(Hearing::Elsewhere);
    log.check("the permission screen gets the normal arrow", soon(|| fingerprint() == arrow), "");
    now(Hearing::All);
    log.check("and the dot returns after it", soon(|| fingerprint() == dot), "");
    let done = cat.stop();
    log.check("gives the arrow back", fingerprint() == arrow, "");
    log.check("no errors", done.is_ok(), format!("{done:?}"));
}

/// The settings: a second process with a window, which is used with the mouse here.
fn settings(log: &mut Log, folder: &Path) {
    let mut c = match Child::start(|| {}) {
        Ok(c) => c,
        Err(e) => return log.check("the settings open", false, e),
    };
    let id = c.id();
    // Waits for the window, and for the first picture in it.
    let began = Instant::now();
    let open = soon(|| find_window(id).is_some());
    log.check("the settings open", open, format!("after {:.1} s", began.elapsed().as_secs_f64()));
    let Some(window) = find_window(id) else { return };
    wait(1200);
    let mut r = RECT::default();
    let mut corner = POINT::default();
    // SAFETY: plain questions about a window.
    unsafe {
        _ = GetClientRect(window, &mut r);
        _ = ClientToScreen(window, &mut corner);
    }
    let k = desk::scale(corner);
    let inside = RECT { left: corner.x, top: corner.y, right: corner.x + r.right, bottom: corner.y + r.bottom };
    shot(&folder.join("settings-1.png"), inside);
    let right = f64::from(r.right) / k;
    let point = |x: f64, y: f64| (corner.x + (x * k) as i32, corner.y + (y * k) as i32);
    let said = |c: &Child| c.heard().into_iter().filter(|s| matches!(s, Say::State { .. })).count();
    said(&c);

    // The name of the character, with a sign that only the emoji list of Windows types.
    click(point(right - 60.0, 189.0));
    wait(300);
    type_text("🐸");
    wait(500);
    let mut names = c.heard().into_iter().filter_map(|s| match s {
        Say::State { styles, .. } => Some(styles.to_string()),
        _ => None,
    });
    let last = names.next_back().unwrap_or_default();
    log.check("an emoji can be typed", last.contains("Midnight🐸"), "");
    shot(&folder.join("settings-typed.png"), inside);

    // The last tab, and then its first slider, which is for the size of the cat.
    let tab = point(right - 20.0 - 26.0, 78.0);
    click(tab);
    wait(500);
    shot(&folder.join("settings-2.png"), inside);
    let (from, to) = (point(right - 260.0, 190.0), point(right - 120.0, 190.0));
    move_to(from);
    mouse(0, 0, 0, MOUSEEVENTF_LEFTDOWN);
    for i in 0..=20 {
        move_to((from.0 + (to.0 - from.0) * i / 20, from.1));
        wait(16);
    }
    mouse(0, 0, 0, MOUSEEVENTF_LEFTUP);
    wait(400);
    let n = said(&c);
    log.check("dragging a slider is heard by the cat", n > 5, format!("{n} messages"));
    shot(&folder.join("settings-3.png"), inside);
    c.say(&Say::Show);
    wait(300);
    log.check("the settings stay open", c.alive(), "");
    let (began, _) = (Instant::now(), c.end());
    log.check("and close with the app", find_window(id).is_none(), format!("in {} ms", began.elapsed().as_millis()));
}
fn move_to((x, y): (i32, i32)) {
    // SAFETY: plain questions.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let part = |v: i32, of: i32| ((f64::from(v) + 0.5) * 65536.0 / f64::from(of)) as i32;
    mouse(part(x, w), part(y, h), 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE);
}
/// Text as the emoji list and other programs send it.
fn type_text(text: &str) {
    for unit in text.encode_utf16() {
        for up in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] {
            let ki = KEYBDINPUT { wScan: unit, dwFlags: KEYEVENTF_UNICODE | up, ..KEYBDINPUT::default() };
            send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } });
        }
    }
}
fn click(at: (i32, i32)) {
    move_to(at);
    wait(80);
    mouse(0, 0, 0, MOUSEEVENTF_LEFTDOWN);
    wait(60);
    mouse(0, 0, 0, MOUSEEVENTF_LEFTUP);
}
/// The visible window of another process.
fn find_window(process: u32) -> Option<HWND> {
    struct Search(u32, Option<HWND>);
    unsafe extern "system" fn look(w: HWND, search: LPARAM) -> BOOL {
        // SAFETY: Windows hands back the pointer from below, which is still valid then.
        unsafe {
            let search = &mut *std::ptr::with_exposed_provenance_mut::<Search>(search.0 as usize);
            let mut owner = 0;
            GetWindowThreadProcessId(w, Some(&mut owner));
            // The window library has a window of its own, which counts as visible but has no name.
            if owner == search.0 && IsWindowVisible(w).as_bool() && GetWindowTextLengthW(w) > 0 {
                search.1 = Some(w);
            }
        }
        BOOL(1)
    }
    let mut search = Search(process, None);
    // SAFETY: the search lives until the call returns.
    _ = unsafe { EnumWindows(Some(look), LPARAM((&raw mut search).expose_provenance() as isize)) };
    search.1
}

/// The settings of a running app, once they can be seen.
fn opened() -> Option<HWND> {
    // SAFETY: plain questions. The first window of that name is not ours: this process has none.
    unsafe {
        let mut w = HWND::default();
        while let Ok(next) = FindWindowExW(None, Some(w), None, w!("Cat Cursor")) {
            let mut r = RECT::default();
            _ = GetWindowRect(next, &mut r);
            if IsWindowVisible(next).as_bool() && !IsIconic(next).as_bool() && r.right - r.left > 300 {
                return Some(next);
            }
            w = next;
        }
    }
    None
}
/// Starts the app the usual way, and clicks on its icon next to the clock.
fn icon(log: &mut Log, folder: &Path) {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut app = match std::process::Command::new(exe).spawn() {
        Ok(a) => a,
        Err(e) => return log.check("the app starts", false, e),
    };
    log.check("the app starts with its window", soon(|| opened().is_some()), "");
    wait(1500);
    // SAFETY: the app's own window, which has the icon.
    let owner = unsafe { FindWindowW(w!("CatCursorApp"), None) }.unwrap_or_default();
    let who = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: owner,
        uID: 1,
        ..Default::default()
    };
    // SAFETY: a plain question.
    let place = || unsafe { Shell_NotifyIconGetRect(&who) };
    log.say("the icon is at", format!("{:?}", place()));
    // SAFETY: a plain question.
    let front = || opened().is_some_and(|w| unsafe { GetForegroundWindow() } == w);
    let touch = |log: &mut Log, what: &str, name: &str| {
        if let Ok(r) = place() {
            click(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
            wait(800);
            // Windows may hide the icon behind a small arrow. Then that was the arrow, and the icon can be seen now.
            if let Some(r) = place().ok().filter(|now| *now != r && !front()) {
                click(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
            }
        }
        let done = soon(front);
        // SAFETY: plain questions.
        let screen = unsafe {
            RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) }
        };
        shot(&folder.join(format!("icon-{name}.png")), screen);
        log.check(what, done, format!("{:?}", opened()));
        if !done {
            // Tells a click that never arrived from a window that doesn't come.
            // SAFETY: a message for the app's own window.
            _ = unsafe { PostMessageW(Some(owner), super::TOUCHED, WPARAM(0), LPARAM(0x400)) };
            log.say("and after the message alone", soon(front));
        }
    };
    let tell = |m: u32, a: usize| {
        if let Some(w) = opened() {
            // SAFETY: what the buttons of a window send.
            _ = unsafe { PostMessageW(Some(w), m, WPARAM(a), LPARAM(0)) };
        }
        soon(|| opened().is_none())
    };
    let gone = tell(WM_CLOSE, 0);
    log.check("the window can be closed", gone, "");
    wait(500);
    touch(log, "a click on the icon opens it again", "closed");
    wait(1000);
    let small = tell(WM_SYSCOMMAND, SC_MINIMIZE as usize);
    log.check("the window can be minimized", small, "");
    touch(log, "a click on the icon brings it back", "small");
    // The console, or whatever else there is, comes in front.
    // SAFETY: plain calls.
    unsafe {
        _ = SetForegroundWindow(GetShellWindow());
    }
    wait(500);
    touch(log, "a click on the icon brings it to the front", "behind");

    // The other button opens the menu, and Escape closes it.
    // SAFETY: a plain question. This is the class of every menu in Windows.
    let menu = || unsafe { FindWindowW(w!("#32768"), None).is_ok_and(|w| IsWindowVisible(w).as_bool()) };
    if let Ok(r) = place() {
        move_to(((r.left + r.right) / 2, (r.top + r.bottom) / 2));
        wait(80);
        mouse(0, 0, 0, MOUSEEVENTF_RIGHTDOWN);
        wait(60);
        mouse(0, 0, 0, MOUSEEVENTF_RIGHTUP);
        log.check("the other button opens the menu", soon(menu), "");
        wait(300);
        shot(&folder.join("icon-menu.png"), around(POINT { x: r.left, y: r.top - 150 }, 260));
        for how in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] {
            let ki = KEYBDINPUT { wVk: VK_ESCAPE, dwFlags: how, ..Default::default() };
            send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } });
        }
        log.check("and Escape closes it", soon(|| !menu()), "");
    }
    let left = tell(WM_CLOSE, 0);
    // SAFETY: the app's own window. It ends the app.
    _ = unsafe { PostMessageW(Some(owner), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    let end = Instant::now();
    while end.elapsed().as_secs() < 5 && matches!(app.try_wait(), Ok(None)) {
        wait(50);
    }
    log.check("the app ends", left && !matches!(app.try_wait(), Ok(None)), "");
    _ = app.kill();
}

fn login(log: &mut Log) {
    let was = super::at_login();
    let on = super::set_at_login(true).is_ok() && super::at_login();
    let off = super::set_at_login(false).is_ok() && !super::at_login();
    log.check("starts with Windows when asked", on && off, format!("{on} {off}"));
    _ = super::set_at_login(was);
}
