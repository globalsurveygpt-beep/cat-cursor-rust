//! The app on Windows.

mod desk;
mod dib;
mod overlay;
mod pointer;
mod screen;
mod sound;
mod surface;
mod test;
mod tray;
mod typed;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Duration;

use cat_core::pose::Act;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, Result, w};
use winit::window::Window;

use crate::link::{Child, Say};
use crate::model::{self, Model};
use crate::sounds;
use crate::window::Wake;
use overlay::{Overlay, Test};
use tray::{Pick, TOUCHED, Tray};

/// Windows opens its list with keys, and a note in the settings says which.
pub const fn emoji_list() {}

pub use sound::speak;
pub use surface::Surface;

const ONE: PCWSTR = w!("Local\\CatCursor.App");
const SHOW: PCWSTR = w!("Local\\CatCursor.App.Show");

/// Something for the main thread to do. Other threads wake it with a message.
#[derive(Debug)]
enum Event {
    Menu(POINT),
    Open,
    Key,
    /// The taskbar was started anew.
    Taskbar,
    /// The settings said something, or were closed.
    Heard,
    CatEnded,
    Quit,
}
const WAKE: u32 = WM_APP + 2;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
}

struct App {
    window: HWND,
    model: Model,
    cat: Option<Overlay>,
    tray: Tray,
    settings: Option<Child>,
    told: bool,
}

/// A window that other threads may wake with a message.
#[derive(Clone)]
struct Waker(Arc<AtomicIsize>);
impl Waker {
    fn wake(&self, what: usize) {
        let window = HWND(std::ptr::with_exposed_provenance_mut(self.0.load(Ordering::Relaxed) as usize));
        // SAFETY: a message can be posted to any window, even to one that is gone.
        _ = unsafe { PostMessageW(Some(window), WAKE, WPARAM(what), LPARAM(0)) };
    }
}

/// Messages of the app's own, invisible window.
unsafe extern "system" fn hear(window: HWND, message: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    let push = |e: Event| {
        EVENTS.with_borrow_mut(|l| l.push_back(e));
        // The taskbar sends its messages instead of posting them. Those come here while `GetMessageW` goes on waiting,
        // so without another message nobody would look at the list.
        // SAFETY: our own window, and a message that means nothing.
        _ = unsafe { PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0)) };
    };
    match message {
        TOUCHED => match b.0 as u32 & 0xFFFF {
            NIN_SELECT | NIN_KEYSELECT => push(Event::Open),
            WM_CONTEXTMENU => {
                let at = |v: usize| i32::from((v & 0xFFFF) as u16 as i16);
                push(Event::Menu(POINT { x: at(a.0), y: at(a.0 >> 16) }));
            }
            _ => {}
        },
        WAKE => push([Event::Heard, Event::CatEnded, Event::Open].into_iter().nth(a.0).unwrap_or(Event::Heard)),
        WM_HOTKEY => push(Event::Key),
        WM_CLOSE => push(Event::Quit),
        // The computer goes off. There is no time for anything after this message.
        WM_ENDSESSION if a.0 != 0 => {
            APP.with(|app| {
                if let Ok(mut app) = app.try_borrow_mut()
                    && let Some(mut app) = app.take()
                {
                    app.cat = None;
                    app.model.save();
                }
            });
            pointer::restore(true);
            return LRESULT(0);
        }
        _ if message == taskbar_message() => push(Event::Taskbar),
        // SAFETY: passes on what Windows sent.
        _ => return unsafe { DefWindowProcW(window, message, a, b) },
    }
    LRESULT(0)
}
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
const NIN_SELECT: u32 = WM_USER;

fn taskbar_message() -> u32 {
    thread_local!(static ID: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    ID.with(|i| *i)
}

impl App {
    fn handle(&mut self, e: Event, waker: &Waker) -> bool {
        match e {
            Event::Open => self.open(waker),
            Event::Key => self.toggle(waker),
            Event::Taskbar => self.tray.show(),
            Event::Menu(at) => {
                let has_yarn = self.cat.as_ref().is_some_and(Overlay::has_yarn);
                match self.tray.menu(at, &self.model, has_yarn) {
                    Some(Pick::Toggle) => self.toggle(waker),
                    Some(Pick::Style(id)) => {
                        self.model.select(&id);
                        self.changed();
                    }
                    Some(Pick::Yarn) => {
                        if let Some(cat) = &self.cat {
                            cat.yarn();
                        }
                    }
                    Some(Pick::Sounds) => {
                        self.model.set.sounds ^= true;
                        self.model.touch();
                        self.changed();
                        sounds::play(Act::Meow, &self.model.wish());
                    }
                    Some(Pick::Customize) => self.open(waker),
                    Some(Pick::Quit) => return false,
                    None => {}
                }
            }
            Event::Heard => return self.listen(waker),
            Event::CatEnded => {
                let why = self.cat.take().map_or(Ok(()), Overlay::stop);
                self.oops(&why.err().unwrap_or_else(|| "the cat's thread stopped".into()));
            }
            Event::Quit => return false,
        }
        true
    }

    fn toggle(&mut self, waker: &Waker) {
        self.model.set.enabled ^= true;
        self.model.touch();
        self.run_cat(waker);
        self.changed();
    }
    /// Lets the cat out or takes it away, as the settings say.
    fn run_cat(&mut self, waker: &Waker) {
        match (self.model.set.enabled, self.cat.is_some()) {
            (true, false) => {
                let waker = waker.clone();
                self.cat = Some(Overlay::start(self.model.wish(), Test::default(), move || waker.wake(1)));
            }
            (false, true) => self.cat = None,
            _ => {}
        }
    }
    /// Tells everybody about a change made here.
    fn changed(&mut self) {
        if let Some(cat) = &self.cat {
            cat.wish(self.model.wish());
        }
        if let Some(c) = &mut self.settings {
            let (settings, styles) = self.model.state();
            c.say(&Say::State { settings, styles });
        }
        self.tray.draw(self.model.library.current());
    }

    fn open(&mut self, waker: &Waker) {
        if let Some(c) = &mut self.settings
            && c.alive()
        {
            // SAFETY: a plain call. Windows only lets a window come forward with the leave of the one in front.
            _ = unsafe { AllowSetForegroundWindow(c.id()) };
            c.say(&Say::Show);
            return;
        }
        // It reads the files itself.
        self.model.save();
        let waker = waker.clone();
        match Child::start(move || waker.wake(0)) {
            Ok(c) => {
                // SAFETY: as above.
                _ = unsafe { AllowSetForegroundWindow(c.id()) };
                self.settings = Some(c);
            }
            Err(e) => self.oops(&e.to_string()),
        }
    }
    /// Returns whether to go on.
    fn listen(&mut self, waker: &Waker) -> bool {
        let Some(c) = &mut self.settings else { return true };
        let (said, alive) = (c.heard(), c.alive());
        for s in said {
            match s {
                Say::State { settings, styles } => {
                    self.model.accept(&settings, &styles);
                    self.run_cat(waker);
                    if let Some(cat) = &self.cat {
                        cat.wish(self.model.wish());
                    }
                    self.tray.draw(self.model.library.current());
                }
                Say::Languages => self.model.read_languages(),
                Say::Sound(act) => sounds::play(act, &self.model.wish()),
                Say::Quit => return false,
                Say::Show => {}
            }
        }
        if !alive {
            self.settings = None;
        }
        true
    }

    /// Writes down what went wrong, and says so once.
    fn oops(&mut self, why: &str) {
        pointer::restore(true);
        model::note(why);
        if !self.told && std::env::var_os("CATCURSOR_DIR").is_none() {
            self.told = true;
            let file = self.model.folder.join("errors.txt");
            let first = self.model.lang.fill("error.stopped", &[("reason", why)]);
            let second = self.model.lang.fill("error.details", &[("file", &file.to_string_lossy())]);
            message(&format!("{first}\n\n{second}"));
        }
    }
}

/// Whether people switched off animations in Windows.
pub fn calm() -> bool {
    let mut on = windows::core::BOOL(1);
    // SAFETY: Windows writes a BOOL.
    let asked = unsafe {
        let to = Some((&raw mut on).cast());
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, to, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
    };
    asked.is_ok() && !on.as_bool()
}
/// Shows a file in the Explorer.
pub fn reveal(file: &std::path::Path) {
    use std::os::windows::process::CommandExt as _;
    // The Explorer has its own rules for quotes.
    let what = format!("/select,\"{}\"", file.display());
    _ = std::process::Command::new("explorer.exe").raw_arg(what).spawn();
}
/// The icons in the corner of a window and in the taskbar.
pub fn window_icon(window: &Window, art: impl Fn(u32) -> cat_art::Pixmap) {
    use winit::platform::windows::WindowExtWindows as _;
    let icon = |px| {
        let art = art(px);
        let plain = art.pixels().iter().map(|c| c.demultiply());
        let plain = plain.flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]);
        winit::window::Icon::from_rgba(plain.collect(), px, px).ok()
    };
    window.set_window_icon(icon(48));
    window.set_taskbar_icon(icon(128));
}
pub use typed::prepare;
pub fn dressed(w: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    w
}
pub fn dress(_: &Window, _: &Model, proxy: &winit::event_loop::EventLoopProxy<Wake>) {
    typed::hear(proxy);
}

pub fn message(text: &str) {
    // SAFETY: the text lives until the box is closed.
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Cat Cursor"), MB_OK | MB_ICONWARNING) };
}

/// The usual way to run: the cat, its icon and its settings.
pub fn run(background: bool) -> ExitCode {
    // SAFETY: the names are constants, and both handles stay open for as long as the app runs.
    let (one, show) = unsafe {
        let one = CreateMutexW(None, true, ONE);
        let first = one.is_ok() && GetLastError() != ERROR_ALREADY_EXISTS;
        let Ok(show) = CreateEventW(None, false, false, SHOW) else { return ExitCode::FAILURE };
        if !first {
            // Already running: just open its window. It may only come forward with our leave.
            _ = AllowSetForegroundWindow(ASFW_ANY);
            _ = SetEvent(show);
            return ExitCode::SUCCESS;
        }
        (one, show)
    };
    std::panic::set_hook(Box::new(|what| {
        pointer::restore(true);
        model::note(&what.to_string());
    }));
    guard_us();
    let done = life(background, show);
    pointer::restore(false);
    // SAFETY: opened above.
    _ = unsafe { one.map(|h| CloseHandle(h)) };
    if let Err(e) = done {
        model::note(&e.to_string());
        message(&e.to_string());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn life(background: bool, show: HANDLE) -> Result<()> {
    // SAFETY: the class and the window belong to this thread, and live until it ends.
    let window = unsafe {
        let app = GetModuleHandleW(None)?;
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(hear),
            hInstance: app.into(),
            lpszClassName: w!("CatCursorApp"),
            ..Default::default()
        };
        RegisterClassExW(&class);
        let (ex, style) = (WS_EX_TOOLWINDOW, WS_POPUP);
        CreateWindowExW(ex, class.lpszClassName, w!("Cat Cursor"), style, 0, 0, 0, 0, None, None, None, None)?
    };
    let waker = Waker(Arc::new(AtomicIsize::new(window.0.expose_provenance() as isize)));
    let second = waker.clone();
    let show = show.0.expose_provenance();
    // A second copy that was started asks for our window.
    std::thread::spawn(move || {
        // SAFETY: the handle stays open for as long as the app runs.
        while unsafe { WaitForSingleObject(HANDLE(std::ptr::with_exposed_provenance_mut(show)), INFINITE) }
            == WAIT_OBJECT_0
        {
            second.wake(2);
        }
    });
    // SAFETY: our own window. If another program has the shortcut, the menu still works.
    unsafe {
        let keys = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
        _ = RegisterHotKey(Some(window), 1, keys, u32::from(b'C'));
    }

    let model = Model::load(&model::folder(), languages());
    let mut app = App { window, model, cat: None, tray: Tray::new(window), settings: None, told: false };
    app.tray.draw(app.model.library.current());
    app.run_cat(&waker);
    if !background {
        app.open(&waker);
    }
    APP.set(Some(app));

    let mut m = MSG::default();
    // SAFETY: only the messages of this thread's own windows.
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.as_bool() {
        // SAFETY: as above.
        unsafe {
            _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let mut on = true;
        while let Some(e) = EVENTS.with_borrow_mut(VecDeque::pop_front) {
            // While a menu or a message is open, other messages are heard, so nothing may stay borrowed.
            let Some(mut app) = APP.take() else { return Ok(()) };
            on = app.handle(e, &waker) && on;
            APP.set(Some(app));
        }
        let Some(mut app) = APP.take() else { return Ok(()) };
        if !on {
            app.leave();
            return Ok(());
        }
        app.save_soon();
        APP.set(Some(app));
    }
    Ok(())
}

impl App {
    /// Saves a moment after the last change.
    fn save_soon(&mut self) {
        match self.model.due() {
            Some(Duration::ZERO) => {
                self.model.save();
                // SAFETY: our own window.
                _ = unsafe { KillTimer(Some(self.window), 1) };
            }
            Some(wait) => {
                // SAFETY: our own window. The message wakes the loop, which looks again.
                unsafe { SetTimer(Some(self.window), 1, wait.as_millis() as u32 + 5, None) };
            }
            None => {}
        }
    }
    fn leave(mut self) {
        self.cat = None;
        self.model.save();
        if let Some(c) = self.settings.take() {
            c.end();
        }
    }
}

/// Starts a second, sleeping copy of the app that gives the arrow back if this one is killed.
fn guard_us() {
    if let Ok(exe) = std::env::current_exe() {
        let id = std::process::id().to_string();
        _ = std::process::Command::new(exe).args(["--guard", &id]).spawn();
    }
}
pub fn guard(id: &str) -> ExitCode {
    let Ok(id) = id.parse() else { return ExitCode::FAILURE };
    // SAFETY: the handles are closed once, and only if they were opened.
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, id) {
            WaitForSingleObject(p, INFINITE);
            _ = CloseHandle(p);
        }
        std::thread::sleep(Duration::from_millis(150));
        // Unless it was started anew.
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, ONE) {
            Ok(again) => _ = CloseHandle(again),
            Err(_) => pointer::restore(true),
        }
    }
    ExitCode::SUCCESS
}

/// Prints into the console that the app was started from. Apps with windows have none of their own.
pub fn console() {
    // SAFETY: refused when there is none, which is fine.
    _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// The languages that people have chosen in Windows, best one first.
pub fn languages() -> Vec<String> {
    let (mut n, mut size) = (0, 0);
    // SAFETY: first asks for the size, then hands over that much room.
    let all = unsafe {
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, None, &mut size).is_err() {
            return Vec::new();
        }
        let mut all = vec![0u16; size as usize];
        let room = Some(PWSTR(all.as_mut_ptr()));
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, room, &mut size).is_err() {
            return Vec::new();
        }
        all
    };
    all.split(|c| *c == 0).filter(|l| !l.is_empty()).map(String::from_utf16_lossy).collect()
}

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("Cat Cursor");

/// Whether Windows starts this very app when somebody signs in.
pub fn at_login() -> bool {
    let (mut text, mut size) = ([0u16; 1024], 2048);
    // SAFETY: Windows is told how much room there is.
    let got = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size))
    };
    let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase();
    got.is_ok() && String::from_utf16_lossy(&text[..(size as usize / 2).min(1024)]).to_lowercase().contains(&exe)
}
pub fn set_at_login(on: bool) -> std::result::Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let text: Vec<u16> = format!("\"{}\" --background\0", exe.display()).encode_utf16().collect();
    // SAFETY: the text ends with a zero and is as long as Windows is told.
    let done = unsafe {
        if on {
            let from: *const c_void = text.as_ptr().cast();
            RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(from), size_of_val(&text[..]) as u32)
        } else {
            let gone = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
            if gone == ERROR_FILE_NOT_FOUND { ERROR_SUCCESS } else { gone }
        }
    };
    done.ok().map_err(|e| e.message())
}

pub use crate::window::run as settings;
pub use test::run as self_test;
