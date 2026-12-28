//! The app on a Mac.

mod bar;
mod desk;
mod menu;
mod overlay;
mod sound;
mod surface;
mod test;
mod typed;

use std::cell::RefCell;
use std::ffi::{c_int, c_void};
use std::fs::File;
use std::path::Path;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use cat_art::still;
use cat_core::library::Settings;
use cat_gpu::Gpu;
use cat_ui::menu::Pick;
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{AnyThread as _, DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_core_foundation::CGSize;
use objc2_foundation::*;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use serde_json::{Map, Value};
use winit::window::Window;

use crate::link::{Child, Say};
use crate::model::{self, Model};
use crate::sounds;
use menu::MenuPanel;
use overlay::Overlay;

pub use bar::{Bar, dress, dressed, emoji_list, prepare};
pub use sound::speak;
pub use surface::Surface;

/// Something for the main thread to do.
#[derive(Debug)]
enum Event {
    /// Open the settings.
    Open,
    /// The icon in the menu bar was clicked.
    Icon,
    CloseMenu,
    Key,
    /// The settings said something, or were closed.
    Heard,
    Quit,
}

/// Does something a moment later, but never in the middle of something else.
fn later(e: Event) {
    DispatchQueue::main().exec_async(move || handle(e));
}
fn handle(e: Event) {
    let Some(mut app) = APP.take() else {
        // A message is open. Nothing is forgotten until it is closed.
        let soon = DispatchTime::try_from(Duration::from_millis(100)).unwrap_or(DispatchTime::NOW);
        _ = DispatchQueue::main().after(soon, move || handle(e));
        return;
    };
    let on = app.handle(e);
    app.save_soon();
    APP.set(Some(app));
    if !on {
        NSApplication::sharedApplication(main_thread()).terminate(None);
    }
}
fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("windows only live on the main thread")
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

struct App {
    main: MainThreadMarker,
    ear: Retained<Ear>,
    model: Model,
    gpu: Option<Rc<Gpu>>,
    cat: Option<Overlay>,
    item: Retained<NSStatusItem>,
    /// What the icon in the menu bar shows.
    icon: String,
    menu: Option<MenuPanel>,
    settings: Option<Child>,
    told: bool,
    /// Whether a look at the files is planned.
    saving: bool,
}

define_class!(
    // SAFETY: NSObject has no rules for those who build on it.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = bool]
    #[name = "CatCursorEar"]
    /// Hears what macOS has to say to the app.
    struct Ear;

    // SAFETY: as above.
    unsafe impl NSObjectProtocol for Ear {}

    // SAFETY: the methods look as they should.
    unsafe impl NSApplicationDelegate for Ear {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn started(&self, _: &NSNotification) {
            // Started by macOS itself after somebody signed in: then no window is wanted.
            const DATA: u32 = u32::from_be_bytes(*b"prdt");
            const LOGIN: u32 = u32::from_be_bytes(*b"lgit");
            let event = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent();
            // SAFETY: a plain question.
            let data = event.and_then(|e| -> Option<Retained<NSAppleEventDescriptor>> {
                unsafe { msg_send![&e, paramDescriptorForKeyword: DATA] }
            });
            let login = data.is_some_and(|d| d.enumCodeValue() == LOGIN);
            if !login && !*self.ivars() {
                later(Event::Open);
            }
        }
        #[unsafe(method(applicationWillTerminate:))]
        fn ending(&self, _: &NSNotification) {
            if let Some(app) = APP.take() {
                app.leave();
            }
        }
        /// Somebody opened the app although it is running.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn again(&self, _: &NSApplication, _: bool) -> bool {
            later(Event::Open);
            false
        }
    }

    impl Ear {
        #[unsafe(method(open:))]
        fn open(&self, _: Option<&AnyObject>) {
            later(Event::Open);
        }
        #[unsafe(method(icon:))]
        fn icon(&self, _: Option<&AnyObject>) {
            later(Event::Icon);
        }
        #[unsafe(method(tick:))]
        fn tick(&self, _: &AnyObject) {
            APP.with(|a| {
                if let Ok(mut a) = a.try_borrow_mut()
                    && let Some(app) = a.as_mut()
                {
                    app.tick();
                }
            });
        }
        #[unsafe(method(menuTick:))]
        fn menu_tick(&self, _: &AnyObject) {
            APP.with(|a| {
                if let Ok(mut a) = a.try_borrow_mut()
                    && let Some(app) = a.as_mut()
                {
                    app.menu_tick();
                }
            });
        }
    }
);

impl App {
    fn handle(&mut self, e: Event) -> bool {
        match e {
            Event::Open => self.open(),
            Event::Icon if self.menu.is_some() => self.menu = None,
            Event::Icon => self.open_menu(),
            Event::CloseMenu => self.menu = None,
            Event::Key => {
                self.model.set.enabled ^= true;
                self.model.touch();
                self.changed();
            }
            Event::Heard => return self.listen(),
            Event::Quit => return false,
        }
        if let Some(b) = self.item.button(self.main) {
            b.highlight(self.menu.is_some());
        }
        true
    }

    fn gpu(&mut self) -> Result<Rc<Gpu>, String> {
        if self.gpu.is_none() {
            self.gpu = Some(Rc::new(Gpu::new()?));
        }
        self.gpu.clone().ok_or_else(|| "there is no graphics card".into())
    }
    fn tick(&mut self) {
        let done = self.cat.as_mut().map_or(Ok(()), Overlay::frame);
        if let Err(why) = done {
            self.cat = None;
            self.oops(&why);
        }
    }
    /// Lets the cat out or takes it away, as the settings say.
    fn run_cat(&mut self) {
        match (self.model.set.enabled, self.cat.is_some()) {
            (true, false) => {
                let made = self.gpu().and_then(|g| Overlay::new(self.main, g, self.model.wish(), &self.ear));
                match made {
                    Ok(c) => self.cat = Some(c),
                    Err(why) => self.oops(&why),
                }
            }
            (false, true) => self.cat = None,
            _ => {}
        }
    }
    /// Takes over a change, and tells everybody about it.
    fn changed(&mut self) {
        self.follow();
        if let Some(c) = &mut self.settings {
            let (settings, styles) = self.model.state();
            c.say(&Say::State { settings, styles });
        }
    }
    fn follow(&mut self) {
        self.run_cat();
        if let Some(cat) = &mut self.cat {
            cat.wish(self.model.wish());
        }
        self.draw_icon();
    }
    /// The icon in the menu bar is the head of the character.
    fn draw_icon(&mut self) {
        let s = self.model.library.current();
        let now = cat_ui::kit::looks(s);
        if now == self.icon {
            return;
        }
        let Some(b) = self.item.button(self.main) else { return };
        // Large enough for sharp screens.
        if let Some(i) = overlay::image(&still::head(s, 66)) {
            let i = NSImage::initWithCGImage_size(NSImage::alloc(), &i, CGSize::new(22.0, 22.0));
            i.setAccessibilityDescription(Some(ns_string!("Cat Cursor")));
            b.setImage(Some(&i));
        }
        self.icon = now;
    }

    fn open_menu(&mut self) {
        let Some(b) = self.item.button(self.main) else { return };
        let made = self.gpu().and_then(|g| {
            let mut m = MenuPanel::new(self.main, &g, &self.model, &b, &self.ear)?;
            // Drawn once before it is seen.
            m.frame(&g, &mut self.model, self.cat.as_ref().is_some_and(Overlay::has_yarn))?;
            m.open();
            Ok(m)
        });
        match made {
            Ok(m) => self.menu = Some(m),
            Err(why) => self.oops(&why),
        }
    }
    fn menu_tick(&mut self) {
        let yarn = self.cat.as_ref().is_some_and(Overlay::has_yarn);
        let (Some(m), Some(gpu)) = (&mut self.menu, &self.gpu) else { return };
        let pick = match m.frame(gpu, &mut self.model, yarn) {
            Ok(p) => p,
            Err(why) => {
                self.menu = None;
                return self.oops(&why);
            }
        };
        if self.model.news() {
            self.changed();
            self.save_soon();
        }
        match pick {
            Some(Pick::Sound(act)) => return sounds::play(act, &self.model.wish()),
            Some(Pick::Yarn) => {
                if let Some(cat) = &mut self.cat {
                    cat.yarn();
                }
            }
            Some(Pick::Customize) => later(Event::Open),
            Some(Pick::Quit) => later(Event::Quit),
            None => return,
        }
        later(Event::CloseMenu);
    }

    fn open(&mut self) {
        if let Some(c) = &mut self.settings
            && c.alive()
        {
            c.say(&Say::Show);
            // Since macOS 14, an app may only come to the front if another one lets it.
            if let Some(a) = NSRunningApplication::runningApplicationWithProcessIdentifier(c.id() as i32) {
                a.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows);
            }
            return;
        }
        // It reads the files itself.
        self.model.save();
        match Child::start(|| later(Event::Heard)) {
            Ok(c) => self.settings = Some(c),
            Err(e) => self.oops(&e.to_string()),
        }
    }
    /// Returns whether to go on.
    fn listen(&mut self) -> bool {
        let Some(c) = &mut self.settings else { return true };
        let (said, alive) = (c.heard(), c.alive());
        for s in said {
            match s {
                Say::State { settings, styles } => {
                    self.model.accept(&settings, &styles);
                    self.model.news();
                    self.follow();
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
        model::note(why);
        if !self.told && std::env::var_os("CATCURSOR_DIR").is_none() {
            self.told = true;
            let file = self.model.folder.join("errors.txt");
            let first = self.model.lang.fill("error.stopped", &[("reason", why)]);
            let second = self.model.lang.fill("error.details", &[("file", &file.to_string_lossy())]);
            // Not here: the message waits for an answer.
            DispatchQueue::main().exec_async(move || message(&format!("{first}\n\n{second}")));
        }
    }

    /// Saves a moment after the last change.
    fn save_soon(&mut self) {
        let Some(wait) = self.model.due().filter(|_| !self.saving) else { return };
        self.saving = true;
        let when = DispatchTime::try_from(wait + Duration::from_millis(5)).unwrap_or(DispatchTime::NOW);
        _ = DispatchQueue::main().after(when, || {
            APP.with(|a| {
                if let Ok(mut a) = a.try_borrow_mut()
                    && let Some(app) = a.as_mut()
                {
                    app.saving = false;
                    if app.model.due() == Some(Duration::ZERO) { app.model.save() } else { app.save_soon() }
                }
            });
        });
    }
    fn leave(mut self) {
        (self.menu, self.cat) = (None, None);
        self.model.save();
        if let Some(c) = self.settings.take() {
            c.end();
        }
    }
}

/// The usual way to run: the cat, its icon and its settings.
pub fn run(background: bool) -> ExitCode {
    let main = main_thread();
    let folder = model::folder();
    _ = std::fs::create_dir_all(&folder);
    // The lock is let go of when the app ends, for whatever reason.
    let lock = File::create(folder.join("running"));
    let (center, who) =
        (NSDistributedNotificationCenter::defaultCenter(), NSString::from_str(&folder.to_string_lossy()));
    if lock.as_ref().is_ok_and(|f| f.try_lock().is_err()) {
        // Already running: just open its window.
        // SAFETY: the object is a text, as it has to be between apps.
        unsafe { center.postNotificationName_object_userInfo_deliverImmediately(SHOW(), Some(&who), None, true) };
        return ExitCode::SUCCESS;
    }
    std::panic::set_hook(Box::new(|what| model::note(&what.to_string())));
    bring_over(&folder, &NSUserDefaults::standardUserDefaults());

    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let ear = life(main, background);
    app.setDelegate(Some(ProtocolObject::from_ref(&*ear)));
    // SAFETY: the ear has this method, and lives until the app ends.
    unsafe {
        let how = NSNotificationSuspensionBehavior::DeliverImmediately;
        center.addObserver_selector_name_object_suspensionBehavior(&ear, sel!(open:), Some(SHOW()), Some(&who), how);
    }
    hot_key();
    app.run();
    ExitCode::SUCCESS
}
#[expect(non_snake_case, reason = "a constant that has to be made")]
fn SHOW() -> &'static NSString {
    ns_string!("local.catcursor.show")
}

/// Makes the app, with its cat and its icon.
fn life(main: MainThreadMarker, background: bool) -> Retained<Ear> {
    let ear = Ear::alloc(main).set_ivars(background);
    // SAFETY: the usual way to make an object.
    let ear: Retained<Ear> = unsafe { msg_send![super(ear), init] };
    let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    if let Some(b) = item.button(main) {
        // SAFETY: the ear has this method, and lives as long as the app.
        unsafe {
            b.setTarget(Some(&ear));
            b.setAction(Some(sel!(icon:)));
        }
        b.sendActionOn(NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown);
    }
    let mut app = App {
        main,
        ear: ear.clone(),
        model: Model::load(&model::folder(), languages()),
        gpu: None,
        cat: None,
        item,
        icon: String::new(),
        menu: None,
        settings: None,
        told: false,
        saving: false,
    };
    app.follow();
    APP.set(Some(app));
    ear
}

/// ⌃⌥⌘C switches the cat on and off, in every app.
fn hot_key() {
    #[repr(C)]
    struct Kind(u32, u32);
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Id(u32, u32);
    type Heard = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int;
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> *mut c_void;
        fn InstallEventHandler(
            to: *mut c_void,
            then: Heard,
            kinds: usize,
            list: *const Kind,
            with: *mut c_void,
            made: *mut *mut c_void,
        ) -> c_int;
        fn RegisterEventHotKey(key: u32, with: u32, id: Id, to: *mut c_void, how: u32, made: *mut *mut c_void)
        -> c_int;
    }
    extern "C" fn heard(_: *mut c_void, _: *mut c_void, _: *mut c_void) -> c_int {
        later(Event::Key);
        0
    }
    const C: u32 = 8;
    const COMMAND: u32 = 0x100;
    const OPTION: u32 = 0x800;
    const CONTROL: u32 = 0x1000;
    let (pressed, none) = (Kind(u32::from_be_bytes(*b"keyb"), 5), std::ptr::null_mut());
    let mut key = none;
    // SAFETY: both stay registered until the app ends. If another app has the keys, the menu still works.
    unsafe {
        let to = GetApplicationEventTarget();
        InstallEventHandler(to, heard, 1, &pressed, none, none.cast());
        let id = Id(u32::from_be_bytes(*b"CATC"), 1);
        RegisterEventHotKey(C, COMMAND | OPTION | CONTROL, id, to, 0, &mut key);
    }
}

/// The Swift app kept its settings where macOS wants them. They are copied once, and stay there as well.
fn bring_over(folder: &Path, from: &NSUserDefaults) {
    let file = folder.join("settings.json");
    if file.exists() || std::env::var_os("CATCURSOR_DIR").is_some() && !cfg!(test) && !test::wants_old_settings() {
        return;
    }
    if let Some(s) = old_settings(from) {
        _ = model::write(&file, &s.to_json());
    }
}
fn old_settings(from: &NSUserDefaults) -> Option<Settings> {
    let mut m = Map::new();
    for key in ["selected", "language", "look", "toy"] {
        if let Some(v) = from.stringForKey(&NSString::from_str(key)) {
            m.insert(key.into(), v.to_string().into());
        }
    }
    for key in ["enabled", "hidePointer", "showDot", "hideTyping", "naps", "sounds"] {
        let name = NSString::from_str(key);
        if from.objectForKey(&name).is_some() {
            m.insert(key.into(), from.boolForKey(&name).into());
        }
    }
    for key in ["size", "opacity", "soundVolume"] {
        let name = NSString::from_str(key);
        if from.objectForKey(&name).is_some() {
            m.insert(key.into(), from.doubleForKey(&name).into());
        }
    }
    (!m.is_empty()).then(|| Settings::from_json(&Value::Object(m).to_string()))
}

/// Nothing is left to put right after us: macOS gives the arrow back by itself.
pub fn guard(_: &str) -> ExitCode {
    ExitCode::SUCCESS
}
pub fn console() {}

/// The languages that people have chosen in macOS, best one first.
pub fn languages() -> Vec<String> {
    NSLocale::preferredLanguages().iter().map(|l| l.to_string()).collect()
}
/// Whether people asked macOS for fewer moving things.
pub fn calm() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}
pub fn message(text: &str) {
    let main = main_thread();
    let alert = NSAlert::new(main);
    alert.setMessageText(ns_string!("Cat Cursor"));
    alert.setInformativeText(&NSString::from_str(text));
    #[expect(deprecated, reason = "the new way only works for apps with a window")]
    NSApplication::sharedApplication(main).activateIgnoringOtherApps(true);
    alert.runModal();
}
/// Shows a file in the Finder.
pub fn reveal(file: &Path) {
    let files = NSArray::from_retained_slice(&[NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()))]);
    NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&files);
}
/// The icon in the Dock.
pub fn window_icon(_: &Window, art: impl Fn(u32) -> cat_art::Pixmap) {
    let Some(i) = overlay::image(&art(512)) else { return };
    let i = NSImage::initWithCGImage_size(NSImage::alloc(), &i, CGSize::new(256.0, 256.0));
    // SAFETY: a plain picture.
    unsafe { NSApplication::sharedApplication(main_thread()).setApplicationIconImage(Some(&i)) };
}

/// Whether macOS starts this app when somebody signs in.
pub fn at_login() -> bool {
    // SAFETY: a plain question.
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}
pub fn set_at_login(on: bool) -> Result<(), String> {
    // SAFETY: plain calls.
    let done = unsafe {
        let me = SMAppService::mainAppService();
        if on { me.registerAndReturnError() } else { me.unregisterAndReturnError() }
    };
    done.map_err(|e| e.localizedDescription().to_string())
}

pub use crate::window::run as settings;
pub use test::run as self_test;
