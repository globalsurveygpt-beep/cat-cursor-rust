//! What the Mac is doing right now, and its own pointer.

use std::cell::Cell;
use std::ffi::{CStr, c_char, c_int, c_void};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSScreen};
use objc2_core_foundation::{CFBoolean, CFRetained, CFString, CFType, CGRect};
use objc2_core_graphics::{
    CGDisplayHideCursor, CGDisplayShowCursor, CGError, CGEventSource, CGEventSourceStateID, CGEventType,
    CGMainDisplayID, CGWindowListCopyWindowInfo, CGWindowListOption,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSPoint, NSString};

/// A function of the system that has no header.
fn hidden(name: &CStr) -> Option<*mut c_void> {
    const ALL: *mut c_void = std::ptr::without_provenance_mut(-2isize as usize);
    unsafe extern "C" {
        fn dlsym(from: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    // SAFETY: the name ends with a zero, and `ALL` asks every library that is loaded.
    let f = unsafe { dlsym(ALL, name.as_ptr()) };
    (!f.is_null()).then_some(f)
}

/// Hides the real arrow, in every app. An app in the background needs a property of the window server for that.
/// If this app ends for any reason, macOS gives the arrow back by itself.
#[derive(Default)]
pub struct Arrow {
    ready: Option<bool>,
    hidden: Cell<bool>,
}
impl Arrow {
    fn prepare() -> bool {
        let (Some(id), Some(set)) = (
            hidden(c"_CGSDefaultConnection").or_else(|| hidden(c"CGSMainConnectionID")),
            hidden(c"CGSSetConnectionProperty"),
        ) else {
            return false;
        };
        // SAFETY: this is how these functions have looked for the last twenty years.
        unsafe {
            let id: extern "C" fn() -> c_int = std::mem::transmute(id);
            let set: extern "C" fn(c_int, c_int, &CFString, &CFType) -> c_int = std::mem::transmute(set);
            let (id, yes) = (id(), CFBoolean::new(true));
            set(id, id, &CFString::from_static_str("SetsCursorInBackground"), yes) == 0
        }
    }
    pub fn visible() -> bool {
        // SAFETY: as above.
        hidden(c"CGCursorIsVisible").is_none_or(|f| unsafe {
            let f: extern "C" fn() -> u32 = std::mem::transmute(f);
            f() != 0
        })
    }
    pub fn hide(&mut self) {
        if !*self.ready.get_or_insert_with(Self::prepare) {
            return;
        }
        if !self.hidden.get() {
            self.hidden.set(CGDisplayHideCursor(CGMainDisplayID()) == CGError::Success);
        } else if Self::visible() {
            // macOS brings the arrow back when apps come to the front: let go and take it again.
            CGDisplayShowCursor(CGMainDisplayID());
            CGDisplayHideCursor(CGMainDisplayID());
        }
    }
    pub fn show(&self) {
        if self.hidden.replace(false) {
            CGDisplayShowCursor(CGMainDisplayID());
        }
    }
}
impl Drop for Arrow {
    fn drop(&mut self) {
        self.show();
    }
}

/// How often something has happened, in any app. No key is ever read.
fn count(what: CGEventType) -> u32 {
    CGEventSource::counter_for_event_type(CGEventSourceStateID::CombinedSessionState, what)
}
pub fn clicks() -> [u32; 3] {
    [CGEventType::LeftMouseDown, CGEventType::RightMouseDown, CGEventType::OtherMouseDown].map(count)
}
pub fn keys() -> u32 {
    count(CGEventType::KeyDown)
}
pub fn pointer() -> NSPoint {
    NSEvent::mouseLocation()
}

/// The volume of the speakers, from 0 to 1.
pub fn volume() -> Option<f32> {
    #[repr(C)]
    struct Address(u32, u32, u32);
    #[link(name = "CoreAudio", kind = "framework")]
    unsafe extern "C" {
        fn AudioObjectGetPropertyData(
            of: u32,
            what: &Address,
            more: u32,
            with: *const c_void,
            size: &mut u32,
            to: *mut c_void,
        ) -> i32;
    }
    fn ask<T: Copy>(of: u32, what: &[u8; 4], scope: &[u8; 4], mut v: T) -> Option<T> {
        let (at, mut size) = (Address(u32::from_be_bytes(*what), u32::from_be_bytes(*scope), 0), 4);
        assert!(size_of::<T>() == 4);
        // SAFETY: all of these answers are 4 bytes long, and that is what is asked for.
        let e = unsafe { AudioObjectGetPropertyData(of, &at, 0, std::ptr::null(), &mut size, (&raw mut v).cast()) };
        (e == 0).then_some(v)
    }
    const SYSTEM: u32 = 1;
    let speakers = ask(SYSTEM, b"dOut", b"glob", 0u32)?;
    let level = ask(speakers, b"vmvc", b"outp", 0f32)?;
    Some(if ask(speakers, b"mute", b"outp", 0u32) == Some(1) { 0.0 } else { level })
}

/// Whether some app shows a menu.
pub fn menu_open() -> bool {
    const MENU: i64 = 101;
    let Some(list) = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0) else { return false };
    // SAFETY: the list holds dictionaries with texts as keys.
    let list: &NSArray<NSDictionary<NSString, AnyObject>> = unsafe { &*CFRetained::as_ptr(&list).as_ptr().cast() };
    let layer = NSString::from_str("kCGWindowLayer");
    list.iter().any(|w| {
        let n = w.objectForKey(&layer).and_then(|n| n.downcast::<NSNumber>().ok());
        n.is_some_and(|n| n.as_i64() == MENU)
    })
}

/// A screen: all of it, the part that windows may use, and its pixels per point. y goes up.
#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    pub frame: CGRect,
    pub room: CGRect,
    pub scale: f64,
}
pub fn screens(main: MainThreadMarker) -> Vec<Sheet> {
    let one = |s: Retained<NSScreen>| Sheet { frame: s.frame(), room: s.visibleFrame(), scale: s.backingScaleFactor() };
    NSScreen::screens(main).iter().map(one).collect()
}
pub fn holds(r: CGRect, x: f64, y: f64) -> bool {
    x >= r.min().x && x < r.max().x && y >= r.min().y && y <= r.max().y
}
/// The screen that a point is on, or else the nearest one.
pub fn screen(all: &[Sheet], x: f64, y: f64) -> Option<Sheet> {
    let far = |s: &Sheet| (s.frame.mid().x - x).hypot(s.frame.mid().y - y);
    let near = || all.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    all.iter().find(|s| holds(s.frame, x, y)).or_else(near).copied()
}
