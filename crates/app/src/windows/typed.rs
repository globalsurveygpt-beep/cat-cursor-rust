//! Signs that Windows sends in two halves, which is how it sends an emoji. The window library puts them together only
//! when a key sent both, but the emoji list and other programs send each half as a key of its own.

use std::cell::{Cell, OnceCell};
use std::ffi::c_void;

use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_CHAR};
use winit::event_loop::{EventLoopBuilder, EventLoopProxy};
use winit::platform::windows::EventLoopBuilderExtWindows as _;

use crate::window::Wake;

thread_local! {
    static FIRST: Cell<u16> = const { Cell::new(0) };
    static WHO: OnceCell<EventLoopProxy<Wake>> = const { OnceCell::new() };
}

/// Takes one unit of text. Halves are kept here, and the second one gives the whole sign.
fn join(first: &Cell<u16>, unit: u16) -> Option<Option<String>> {
    match unit {
        0xd800..=0xdbff => {
            first.set(unit);
            Some(None)
        }
        0xdc00..=0xdfff => Some(String::from_utf16(&[first.take(), unit]).ok()),
        _ => {
            first.set(0);
            None
        }
    }
}

/// Returns whether the message is dealt with.
fn message(m: *const c_void) -> bool {
    // SAFETY: the window library shows us each message before it is handled.
    let m = unsafe { &*m.cast::<MSG>() };
    if m.message != WM_CHAR {
        return false;
    }
    let Some(sign) = FIRST.with(|f| join(f, m.wParam.0 as u16)) else { return false };
    if let Some(sign) = sign {
        WHO.with(|w| w.get().map(|w| w.send_event(Wake::Typed(sign))));
    }
    true
}

pub fn prepare(b: &mut EventLoopBuilder<Wake>) {
    b.with_msg_hook(message);
}
/// Who gets the signs.
pub fn hear(who: &EventLoopProxy<Wake>) {
    WHO.with(|w| _ = w.set(who.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_halves_are_one_sign() {
        let first = Cell::new(0);
        let all = |text: &[u16]| text.iter().map(|u| join(&first, *u)).collect::<Vec<_>>();
        assert_eq!(all(&[0xd83d, 0xdc38]), [Some(None), Some(Some("🐸".into()))]);
        assert_eq!(all(&[u16::from(b'a'), 0x3042]), [None, None], "whole signs are left to the window library");
        assert_eq!(all(&[0xdc38]), [Some(None)], "half a sign is nothing");
        assert_eq!(all(&[0xd83d, u16::from(b'a'), 0xdc38]), [Some(None), None, Some(None)]);
    }
}
