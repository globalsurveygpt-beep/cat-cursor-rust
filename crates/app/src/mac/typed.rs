//! Text that doesn't come from the keyboard: the emoji list of macOS, and dictation. They hand it to the view of the
//! window, and the window library only listens there while a word is being composed.

use std::cell::OnceCell;

use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{NSApplication, NSEventType, NSView};
use objc2_foundation::{NSAttributedString, NSNotFound, NSRange, NSString};
use winit::event_loop::EventLoopProxy;

use super::bar::Bar;
use crate::window::Wake;

type Insert = extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject, NSRange);

thread_local! {
    /// How the view took text before, and who gets the text that it did not take.
    static KNOWN: OnceCell<(Insert, EventLoopProxy<Wake>)> = const { OnceCell::new() };
}

/// Whether text comes from somewhere else than the keys. The window hears those by itself.
fn from_elsewhere(text: &str, key: Option<&str>, composing: bool, replaces: bool) -> bool {
    !composing && !replaces && key != Some(text) && !text.is_empty() && !text.chars().any(char::is_control)
}

extern "C-unwind" fn insert(view: &AnyObject, name: Sel, text: *mut AnyObject, range: NSRange) {
    // SAFETY: macOS promises one of two kinds of text.
    let words = unsafe { text.as_ref() }.and_then(|t| {
        let plain = t.downcast_ref::<NSString>().map(ToString::to_string);
        plain.or_else(|| t.downcast_ref::<NSAttributedString>().map(|a| a.string().to_string()))
    });
    // SAFETY: every view that takes text answers this.
    let composing: Bool = unsafe { msg_send![view, hasMarkedText] };
    let now = MainThreadMarker::new().and_then(|m| NSApplication::sharedApplication(m).currentEvent());
    let key = now.filter(|e| e.r#type() == NSEventType::KeyDown).and_then(|e| e.characters()).map(|c| c.to_string());
    let replaces = range.location != NSNotFound as usize && range.length > 0;
    KNOWN.with(|k| {
        let Some((before, proxy)) = k.get() else { return };
        match words.filter(|w| from_elsewhere(w, key.as_deref(), composing.as_bool(), replaces)) {
            Some(w) => _ = proxy.send_event(Wake::Bar(Bar::Typed(w))),
            None => before(view, name, text, range),
        }
    });
}

/// From now on all text that reaches the window is heard.
pub fn hear(view: &NSView, proxy: &EventLoopProxy<Wake>) {
    let view: &AnyObject = view;
    let class: &AnyClass = view.class();
    KNOWN.with(|k| {
        if let (Some(m), None) = (class.instance_method(sel!(insertText:replacementRange:)), k.get()) {
            // SAFETY: both functions take exactly what `NSTextInputClient` says, and only the main thread calls them.
            let before = unsafe {
                let ours = std::mem::transmute::<Insert, Imp>(insert);
                std::mem::transmute::<Imp, Insert>(m.set_implementation(ours))
            };
            _ = k.set((before, proxy.clone()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::from_elsewhere;

    #[test]
    fn keys_are_heard_once() {
        assert!(from_elsewhere("🐸", None, false, false), "picked with the mouse");
        assert!(from_elsewhere("🐸", Some("\u{0}"), false, false), "the last key opened the list");
        assert!(!from_elsewhere("a", Some("a"), false, false), "just a key");
        assert!(!from_elsewhere("にゃ", Some("\r"), true, false), "a word is being composed");
        assert!(!from_elsewhere("\u{8}", None, false, false));
        assert!(!from_elsewhere("é", None, false, true), "nothing here can be replaced");
    }
}
