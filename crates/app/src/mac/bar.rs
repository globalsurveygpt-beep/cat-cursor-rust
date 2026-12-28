//! How the settings look on a Mac around our own drawing: the title bar and the menu bar.

use std::cell::RefCell;

use cat_ui::egui::{Event, Key, Modifiers};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, Sel};
use objc2::{DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::{NSString, ns_string};
use winit::event_loop::{EventLoopBuilder, EventLoopProxy};
use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS as _, WindowAttributesExtMacOS as _};
use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

use crate::model::Model;
use crate::window::Wake;

/// What was picked in the menu bar, or in the emoji list.
#[derive(Clone, Debug)]
pub enum Bar {
    Quit,
    Edit(Edit),
    Typed(String),
}
#[derive(Clone, Copy, Debug)]
pub enum Edit {
    Undo,
    Cut,
    Copy,
    Paste,
    SelectAll,
}
impl Edit {
    /// The same as if the keys had been pressed.
    pub fn events(self, clipboard: impl FnOnce() -> Option<String>) -> Vec<Event> {
        let key = |key| {
            let press = |pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers { mac_cmd: true, command: true, ..Modifiers::NONE },
            };
            vec![press(true), press(false)]
        };
        match self {
            Self::Undo => key(Key::Z),
            Self::SelectAll => key(Key::A),
            Self::Cut => vec![Event::Cut],
            Self::Copy => vec![Event::Copy],
            Self::Paste => clipboard().map(Event::Paste).into_iter().collect(),
        }
    }
}

define_class!(
    // SAFETY: NSObject has no rules for those who build on it.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = EventLoopProxy<Wake>]
    #[name = "CatCursorBar"]
    struct Hand;

    impl Hand {
        #[unsafe(method(quitAll:))]
        fn quit(&self, _: Option<&AnyObject>) {
            self.tell(Bar::Quit);
        }
        #[unsafe(method(undoLast:))]
        fn undo(&self, _: Option<&AnyObject>) {
            self.tell(Bar::Edit(Edit::Undo));
        }
        #[unsafe(method(cutText:))]
        fn cut(&self, _: Option<&AnyObject>) {
            self.tell(Bar::Edit(Edit::Cut));
        }
        #[unsafe(method(copyText:))]
        fn copy(&self, _: Option<&AnyObject>) {
            self.tell(Bar::Edit(Edit::Copy));
        }
        #[unsafe(method(pasteText:))]
        fn paste(&self, _: Option<&AnyObject>) {
            self.tell(Bar::Edit(Edit::Paste));
        }
        #[unsafe(method(selectWhole:))]
        fn select_all(&self, _: Option<&AnyObject>) {
            self.tell(Bar::Edit(Edit::SelectAll));
        }
    }
);
impl Hand {
    fn tell(&self, what: Bar) {
        _ = self.ivars().send_event(Wake::Bar(what));
    }
}

/// The emoji list of macOS. What is picked there arrives like typed text.
pub fn emoji_list() {
    if let Some(main) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main).orderFrontCharacterPalette(None);
    }
}

/// Before the window exists.
pub fn prepare(b: &mut EventLoopBuilder<Wake>) {
    // Our own menu bar speaks the language of the app.
    b.with_activation_policy(ActivationPolicy::Regular).with_default_menu(false);
}
pub fn dressed(w: WindowAttributes) -> WindowAttributes {
    w.with_titlebar_transparent(true).with_title_hidden(true)
}

thread_local! {
    /// The menu bar that is shown: its language, and who gets what is picked.
    static SHOWN: RefCell<Option<(String, Retained<Hand>)>> = const { RefCell::new(None) };
}

/// Gives the title bar the colour of the page, and the menu bar the language of the app.
pub fn dress(window: &Window, m: &Model, proxy: &EventLoopProxy<Wake>) {
    let Some(main) = MainThreadMarker::new() else { return };
    if let Ok(h) = window.window_handle()
        && let RawWindowHandle::AppKit(h) = h.as_raw()
    {
        // SAFETY: the view of a window that is alive, and this is its thread.
        let view = unsafe { h.ns_view.cast::<NSView>().as_ref() };
        let page = cat_ui::skin::Skin { look: m.set.look, code: String::new() }.page().to_array();
        let [r, g, b, _] = page.map(|c| f64::from(c) / 255.0);
        super::typed::hear(view, proxy);
        if let Some(w) = view.window() {
            w.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0)));
        }
    }

    let known = SHOWN.with_borrow(|s| s.as_ref().is_some_and(|(id, _)| *id == m.lang.now().id));
    if known {
        return;
    }
    let hand = Hand::alloc(main).set_ivars(proxy.clone());
    // SAFETY: the usual way to make an object.
    let hand: Retained<Hand> = unsafe { msg_send![super(hand), init] };
    let bar = NSMenu::new(main);
    // Our own answers go to the hand, the others to whoever knows them.
    let add = |title: &str, items: &[(&str, Sel, &str, bool)]| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(main), &NSString::from_str(m.lang.text(title)));
        for (key, does, letter, ours) in items {
            // SAFETY: these methods exist, on the hand or in AppKit.
            unsafe {
                let text = NSString::from_str(m.lang.text(key));
                let i = menu.addItemWithTitle_action_keyEquivalent(&text, Some(*does), &NSString::from_str(letter));
                if *ours {
                    i.setTarget(Some(&hand));
                }
            }
        }
        let holder = NSMenuItem::new(main);
        holder.setSubmenu(Some(&menu));
        bar.addItem(&holder);
    };
    add("menu.quit", &[("menu.hide", sel!(hide:), "h", false), ("menu.quit", sel!(quitAll:), "q", true)]);
    add(
        "menu.edit",
        &[
            ("menu.undo", sel!(undoLast:), "z", true),
            ("menu.cut", sel!(cutText:), "x", true),
            ("menu.copy", sel!(copyText:), "c", true),
            ("menu.paste", sel!(pasteText:), "v", true),
            ("menu.selectAll", sel!(selectWhole:), "a", true),
        ],
    );
    add(
        "menu.window",
        &[("menu.close", sel!(performClose:), "w", false), ("menu.minimize", sel!(performMiniaturize:), "m", false)],
    );
    let app = NSApplication::sharedApplication(main);
    app.setMainMenu(Some(&bar));
    if let Some(w) = app.mainWindow() {
        w.setTitle(ns_string!("Cat Cursor"));
    }
    SHOWN.set(Some((m.lang.now().id.clone(), hand)));
}
