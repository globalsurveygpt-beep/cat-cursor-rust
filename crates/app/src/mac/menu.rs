//! Holds the menu under its icon in the menu bar, and closes it when somebody clicks anywhere else.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use accesskit_macos::SubclassingAdapter;
use block2::RcBlock;
use cat_gpu::{Area, Gpu};
use cat_ui::egui::accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use cat_ui::egui::{self, Event as Input, Key, Modifiers, PointerButton, Pos2, Rect, ViewportId, pos2, vec2};
use cat_ui::menu::{EDGE, Menu, Pick, SIZE};
use cat_ui::{fonts, model::Model};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread as _, DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes};
use objc2_quartz_core::CADisplayLink;

use super::desk;
use super::surface::Surface;
use super::{Event, later};
use crate::painter::Painter;

/// What the mouse and the keyboard did since the last picture.
#[derive(Default)]
pub struct Told {
    events: RefCell<Vec<Input>>,
}

define_class!(
    // SAFETY: nothing about NSPanel is changed that it relies on.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "CatCursorMenu"]
    struct Panel;

    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_be_key(&self) -> bool {
            true
        }
        /// Escape.
        #[unsafe(method(cancelOperation:))]
        fn cancel(&self, _: Option<&AnyObject>) {
            later(Event::CloseMenu);
        }
    }
);

define_class!(
    // SAFETY: nothing about NSView is changed that it relies on.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Told]
    #[name = "CatCursorMenuView"]
    struct Pad;

    impl Pad {
        #[unsafe(method(acceptsFirstResponder))]
        fn first_responder(&self) -> bool {
            true
        }
        #[unsafe(method(acceptsFirstMouse:))]
        fn first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }
        #[unsafe(method(mouseMoved:))]
        fn moved(&self, e: &NSEvent) {
            self.push(Input::PointerMoved(self.place(e)));
        }
        #[unsafe(method(mouseDragged:))]
        fn dragged(&self, e: &NSEvent) {
            self.push(Input::PointerMoved(self.place(e)));
        }
        #[unsafe(method(mouseExited:))]
        fn exited(&self, _: &NSEvent) {
            self.push(Input::PointerGone);
        }
        #[unsafe(method(mouseDown:))]
        fn down(&self, e: &NSEvent) {
            self.button(e, true);
        }
        #[unsafe(method(mouseUp:))]
        fn up(&self, e: &NSEvent) {
            self.button(e, false);
        }
        #[unsafe(method(scrollWheel:))]
        fn scroll(&self, e: &NSEvent) {
            let by = vec2(e.scrollingDeltaX() as f32, e.scrollingDeltaY() as f32);
            let unit =
                if e.hasPreciseScrollingDeltas() { egui::MouseWheelUnit::Point } else { egui::MouseWheelUnit::Line };
            self.push(Input::PointerMoved(self.place(e)));
            let (phase, modifiers) = (egui::TouchPhase::Move, Modifiers::NONE);
            let source = egui::MouseWheelSource::Unknown;
            self.push(Input::MouseWheel { unit, delta: by, phase, source, modifiers });
        }
        #[unsafe(method(keyDown:))]
        fn key_down(&self, e: &NSEvent) {
            self.key(e, true);
        }
        #[unsafe(method(keyUp:))]
        fn key_up(&self, e: &NSEvent) {
            self.key(e, false);
        }
        /// ⌘, and ⌘Q come this way.
        #[unsafe(method(performKeyEquivalent:))]
        fn shortcut(&self, e: &NSEvent) -> bool {
            self.key(e, true)
        }
    }
);

impl Pad {
    fn push(&self, e: Input) {
        self.ivars().events.borrow_mut().push(e);
    }
    fn place(&self, e: &NSEvent) -> Pos2 {
        let p = self.convertPoint_fromView(e.locationInWindow(), None);
        pos2(p.x as f32, (self.bounds().size.height - p.y) as f32)
    }
    fn button(&self, e: &NSEvent, pressed: bool) {
        let (pos, button, modifiers) = (self.place(e), PointerButton::Primary, Modifiers::NONE);
        self.push(Input::PointerMoved(pos));
        self.push(Input::PointerButton { pos, button, pressed, modifiers });
    }
    /// Only the keys that mean something in the menu. Returns whether this is one of them.
    fn key(&self, e: &NSEvent, pressed: bool) -> bool {
        let flags = e.modifierFlags();
        let on = |f| flags.contains(f);
        let command = on(NSEventModifierFlags::Command);
        let key = match e.keyCode() {
            48 => Key::Tab,
            36 | 76 => Key::Enter,
            49 => Key::Space,
            123 => Key::ArrowLeft,
            124 => Key::ArrowRight,
            125 => Key::ArrowDown,
            126 => Key::ArrowUp,
            115 => Key::Home,
            119 => Key::End,
            116 => Key::PageUp,
            121 => Key::PageDown,
            53 => {
                if pressed {
                    later(Event::CloseMenu);
                }
                return true;
            }
            _ => match e.charactersIgnoringModifiers().map(|s| s.to_string()).as_deref() {
                Some(",") if command => Key::Comma,
                Some("q") if command => Key::Q,
                _ => return false,
            },
        };
        let modifiers = Modifiers {
            alt: on(NSEventModifierFlags::Option),
            ctrl: on(NSEventModifierFlags::Control),
            shift: on(NSEventModifierFlags::Shift),
            mac_cmd: command,
            command,
        };
        let repeat = pressed && e.r#type() == NSEventType::KeyDown && e.isARepeat();
        self.push(Input::Key { key, physical_key: None, pressed, repeat, modifiers });
        true
    }
}

/// VoiceOver talks to the menu through this.
struct Reader(egui::Context, Retained<Pad>);
impl ActivationHandler for Reader {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.enable_accesskit();
        self.0.request_repaint();
        None
    }
}
impl ActionHandler for Reader {
    fn do_action(&mut self, what: ActionRequest) {
        self.1.push(Input::AccessKitActionRequest(what));
    }
}

pub struct MenuPanel {
    window: Retained<Panel>,
    pad: Retained<Pad>,
    surface: Surface,
    painter: Painter,
    ctx: egui::Context,
    menu: Menu,
    reader: SubclassingAdapter,
    link: Retained<CADisplayLink>,
    eyes: Vec<Retained<AnyObject>>,
    began: Instant,
    /// When something moves by itself next.
    due: Option<Instant>,
}

/// Where the icon is. macOS sometimes says that it is off the screen; then it is where the mouse just clicked.
fn icon(b: &NSStatusBarButton, screens: &[desk::Sheet]) -> CGRect {
    if let Some(w) = b.window() {
        let r = w.convertRectToScreen(b.convertRect_toView(b.bounds(), None));
        if screens.iter().any(|s| desk::holds(s.frame, r.mid().x, r.mid().y)) {
            return r;
        }
    }
    let m = desk::pointer();
    let top = desk::screen(screens, m.x, m.y).map_or(m.y, |s| s.room.max().y);
    CGRect::new(CGPoint::new(m.x - 14.0, top), CGSize::new(28.0, 24.0))
}

impl MenuPanel {
    /// `target` gets `menuTick:` for every picture.
    pub fn new(
        main: MainThreadMarker,
        gpu: &Gpu,
        model: &Model,
        button: &NSStatusBarButton,
        target: &AnyObject,
    ) -> Result<Self, String> {
        let screens = desk::screens(main);
        let at = icon(button, &screens);
        let room = desk::screen(&screens, at.mid().x, at.mid().y).ok_or("there is no screen")?.room;
        let (w, h, edge) = (f64::from(SIZE.x), f64::from(SIZE.y), f64::from(EDGE));
        let x = (at.mid().x - w / 2.0).min(room.max().x - w + 8.0).max(room.min().x - 8.0);
        let y = at.min().y.min(room.max().y) - h + edge - 3.0;
        let frame = CGRect::new(CGPoint::new(x.round(), y.round()), CGSize::new(w, h));

        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let how = NSBackingStoreType::Buffered;
        // SAFETY: the usual ways to make a window and a view.
        let (window, pad): (Retained<Panel>, Retained<Pad>) = unsafe {
            let w = Panel::alloc(main).set_ivars(());
            let v = Pad::alloc(main).set_ivars(Told::default());
            (
                msg_send![super(w), initWithContentRect: frame, styleMask: style, backing: how, defer: false],
                msg_send![super(v), initWithFrame: CGRect::new(CGPoint::ZERO, frame.size)],
            )
        };
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(false);
        window.setLevel(NSPopUpMenuWindowLevel);
        window.setHidesOnDeactivate(false);
        window.setAcceptsMouseMovedEvents(true);
        // SAFETY: we keep it ourselves.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        window.setContentView(Some(&pad));
        let how = NSTrackingAreaOptions::MouseMoved
            | NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::ActiveAlways
            | NSTrackingAreaOptions::InVisibleRect;
        // SAFETY: the view is the owner, and lives longer than its areas.
        unsafe {
            let area = NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                pad.bounds(),
                how,
                Some(&pad),
                None,
            );
            pad.addTrackingArea(&area);
        }

        let ctx = egui::Context::default();
        fonts::install(&ctx);
        // SAFETY: the view is alive, and stays so for as long as the adapter: it holds on to it.
        let reader = unsafe {
            let of = Retained::as_ptr(&pad).cast_mut().cast();
            SubclassingAdapter::new(of, Reader(ctx.clone(), pad.clone()), Reader(ctx.clone(), pad.clone()))
        };
        // SAFETY: the target has this method, and is the app itself.
        let link = unsafe {
            let link = window.displayLinkWithTarget_selector(target, sel!(menuTick:));
            link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
            link
        };
        let surface = Surface::on(gpu, &pad, false)?;
        let mut menu = Menu::new(model);
        menu.kit.calm = super::calm();
        let (painter, began) = (Painter::default(), Instant::now());
        let eyes = Self::watch(&window, button, at);
        Ok(Self { window, pad, surface, painter, ctx, menu, reader, link, eyes, began, due: Some(began) })
    }

    /// Clicks outside of the menu close it.
    fn watch(window: &Panel, button: &NSStatusBarButton, icon: CGRect) -> Vec<Retained<AnyObject>> {
        let clicks = NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown;
        let mut eyes = Vec::new();
        let elsewhere = RcBlock::new(move |_: NonNull<NSEvent>| {
            let m = desk::pointer();
            // A click on the icon closes it anyway.
            if !desk::holds(icon, m.x, m.y) {
                later(Event::CloseMenu);
            }
        });
        eyes.extend(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(clicks, &elsewhere));
        let ours = [window.windowNumber(), button.window().map_or(-1, |w| w.windowNumber())];
        let here = RcBlock::new(move |e: NonNull<NSEvent>| {
            // SAFETY: the event is alive while we are told of it, and is handed back as it came.
            if !ours.contains(&unsafe { e.as_ref() }.windowNumber()) {
                later(Event::CloseMenu);
            }
            e.as_ptr()
        });
        // SAFETY: see above.
        eyes.extend(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(clicks, &here) });
        eyes
    }

    pub fn open(&self) {
        self.window.makeKeyAndOrderFront(None);
        self.window.makeFirstResponder(Some(&self.pad));
    }
    pub fn window(&self) -> &NSPanel {
        &self.window
    }
    /// Draws the menu if anything has changed. Returns what was picked.
    pub fn frame(&mut self, gpu: &Gpu, model: &mut Model, yarn: bool) -> Result<Option<Pick>, String> {
        let events = self.pad.ivars().events.take();
        let now = Instant::now();
        if events.is_empty() && !self.ctx.has_requested_repaint() && self.due.is_none_or(|t| t > now) {
            return Ok(None);
        }
        let k = self.window.backingScaleFactor() as f32;
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            time: Some(self.began.elapsed().as_secs_f64()),
            focused: true,
            max_texture_side: Some(8192),
            events,
            ..egui::RawInput::default()
        };
        input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(k);
        let mut pick = None;
        let (menu, ctx) = (&mut self.menu, &self.ctx);
        let mut out = ctx.run_ui(input, |ui| pick = menu.show(ui, model, yarn).or(pick));
        if let Some(tree) = out.platform_output.accesskit_update.take()
            && let Some(news) = self.reader.update_if_active(|| tree)
        {
            news.raise();
        }
        let textures = std::mem::take(&mut out.textures_delta);
        for (id, d) in textures.set.iter().flat_map(|(id, all)| all.iter().map(move |d| (*id, d))) {
            self.painter.learn(gpu, id, d)?;
        }
        let (w, h) = ((SIZE.x * k) as u32, (SIZE.y * k) as u32);
        let parts = Painter::parts(ctx.tessellate(out.shapes, k), k, Area::new(0, 0, w as i32, h as i32));
        self.surface.paint(gpu, (w, h), [0.0; 4], &self.painter.jobs(&parts))?;
        textures.free.iter().for_each(|id| self.painter.forget(*id));
        let wait = out.viewport_output.get(&ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay);
        self.due = now.checked_add(wait);
        Ok(pick)
    }
}
impl Drop for MenuPanel {
    fn drop(&mut self) {
        self.link.invalidate();
        for e in &self.eyes {
            // SAFETY: this is what macOS gave us for them.
            unsafe { NSEvent::removeMonitor(e) };
        }
        self.window.orderOut(None);
        self.window.setContentView(None);
    }
}
