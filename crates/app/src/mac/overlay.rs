//! The cat on the screen: see-through windows above everything else.

use std::cell::Cell;
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::{Duration, Instant};

use block2::RcBlock;
use cat_art::Pixmap;
use cat_core::follower::{Follower, MouseSample};
use cat_core::library::Look;
use cat_core::maths::{P2, V2};
use cat_core::rng::Rng;
use cat_core::yarn::{Area as Room, Yarn};
use cat_gpu::{Area, Gpu, Image, Job, View, sheet};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass as _, MainThreadMarker, MainThreadOnly, Message as _, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_core_foundation::{CFData, CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapInfo, CGColor, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo,
    kCGColorSpaceSRGB,
};
use objc2_foundation::{NSNotification, NSNotificationName, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes};
use objc2_quartz_core::{CACurrentMediaTime, CADisplayLink, CAFrameRateRange, CALayer};

use super::desk::{self, Arrow, Sheet};
use super::surface::{Surface, still};
use crate::cat::{Around, Cat, Pace};
use crate::model::{Wish, seed};
use crate::sounds;

/// Replaces the real mouse, for the tests: what it does at a time.
pub type Script = Box<dyn FnMut(f64) -> MouseSample>;

/// The levels of our windows. All of them are above menus and the Dock.
const BEHIND: isize = 2000;
const CAT: isize = 2001;
const DOT: isize = 2002;

/// A window without a frame that lets every click through.
pub fn clear_window(main: MainThreadMarker, size: CGSize, level: isize) -> Retained<NSPanel> {
    let frame = CGRect::new(CGPoint::ZERO, size);
    let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    let how = NSBackingStoreType::Buffered;
    let w = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(main), frame, style, how, false);
    w.setOpaque(false);
    w.setBackgroundColor(Some(&NSColor::clearColor()));
    w.setHasShadow(false);
    w.setIgnoresMouseEvents(true);
    w.setHidesOnDeactivate(false);
    // SAFETY: it is kept by whoever asked for it.
    unsafe { w.setReleasedWhenClosed(false) };
    w.setLevel(level);
    w.setAnimationBehavior(NSWindowAnimationBehavior::None);
    w.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    w
}

/// One of our own pictures for CoreGraphics.
pub fn image(p: &Pixmap) -> Option<CFRetained<CGImage>> {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let data = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(p.data())))?;
    // SAFETY: the data is as large as the picture, and stays with it.
    unsafe {
        let (space, how) = (CGColorSpace::with_name(Some(kCGColorSpaceSRGB)), CGImageAlphaInfo::PremultipliedLast.0);
        let (how, intent) = (CGBitmapInfo(how), CGColorRenderingIntent::RenderingIntentDefault);
        CGImage::new(w, h, 8, 32, w * 4, space.as_deref(), how, Some(&data), std::ptr::null(), true, intent)
    }
}
/// Lets a layer show a picture.
pub fn show(layer: &CALayer, what: Option<&CGImage>) {
    let what: Option<&AnyObject> = what.map(|i| {
        // SAFETY: a CGImage is what a layer takes, and every CoreFoundation object is one of Objective-C too.
        unsafe { &*std::ptr::from_ref(i).cast() }
    });
    // SAFETY: see above.
    unsafe { layer.setContents(what) };
}

pub struct Overlay {
    main: MainThreadMarker,
    pub cat: Cat,
    gpu: Rc<Gpu>,
    window: Retained<NSPanel>,
    surface: Surface,
    extras: Option<Image>,
    trail: Option<Trail>,
    dot: Dot,
    ball: Option<Ball>,
    rng: Rng,
    link: Retained<CADisplayLink>,
    pace: Pace,
    arrow: Arrow,
    screens: Vec<Sheet>,
    before: f64,
    slow: f64,
    tick: u32,
    clicks: [u32; 3],
    keys: u32,
    level: Option<f32>,
    said: Option<f32>,
    menu: bool,
    heard: Rc<Heard>,
    ears: Vec<Retained<AnyObject>>,
    news: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    pub script: Option<Script>,
    script_time: f64,
    /// How many pictures were drawn, and how long that took, for the tests.
    pub drawn: u32,
    pub busy: Duration,
}

/// What macOS told us between two pictures.
#[derive(Default)]
struct Heard {
    scroll: Cell<f64>,
    /// An app is starting, until then at the latest.
    busy: Cell<f64>,
}

impl Overlay {
    /// `target` gets `tick:` for every picture.
    pub fn new(main: MainThreadMarker, gpu: Rc<Gpu>, wish: Wish, target: &AnyObject) -> Result<Self, String> {
        let window = clear_window(main, CGSize::new(100.0, 100.0), CAT);
        let view = window.contentView().ok_or("a window without a view")?;
        let surface = Surface::on(&gpu, &view, false)?;
        let mut cat = Cat::new(wish);
        let at = desk::pointer();
        cat.follower.jump(P2::new(at.x + 60.0, at.y + 30.0));
        // SAFETY: the target has this method, and outlives the link: it is the app itself.
        let link = unsafe {
            let link = window.displayLinkWithTarget_selector(target, sel!(tick:));
            // The common modes keep the cat alive while a menu is open.
            link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
            link
        };
        let mut o = Self {
            main,
            cat,
            gpu,
            window,
            surface,
            extras: None,
            trail: None,
            dot: Dot::new(main)?,
            ball: None,
            rng: Rng::new(seed()),
            link,
            pace: Pace::Lively,
            arrow: Arrow::default(),
            screens: desk::screens(main),
            before: 0.0,
            slow: 0.0,
            tick: 0,
            clicks: desk::clicks(),
            keys: desk::keys(),
            level: desk::volume(),
            said: None,
            menu: false,
            heard: Rc::default(),
            ears: Vec::new(),
            news: Vec::new(),
            script: None,
            script_time: 0.0,
            drawn: 0,
            busy: Duration::ZERO,
        };
        o.listen();
        o.window.orderFrontRegardless();
        o.dot.window.orderFrontRegardless();
        Ok(o)
    }

    /// Asks macOS to tell us about the wheel and about apps that start.
    fn listen(&mut self) {
        let heard = self.heard.clone();
        let roll = move |e: NonNull<NSEvent>| {
            // SAFETY: the event is alive while we are told of it.
            let (x, y) = unsafe { (e.as_ref().scrollingDeltaX(), e.as_ref().scrollingDeltaY()) };
            heard.scroll.set(heard.scroll.get() + if y == 0.0 { x } else { y });
        };
        let ours = roll.clone();
        let elsewhere = RcBlock::new(roll);
        let here = RcBlock::new(move |e: NonNull<NSEvent>| {
            ours(e);
            e.as_ptr()
        });
        let wheel = NSEventMask::ScrollWheel;
        self.ears.extend(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(wheel, &elsewhere));
        // SAFETY: the event is handed back as it came.
        self.ears.extend(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(wheel, &here) });

        let mut on = |name: &NSNotificationName, then: fn(f64, f64) -> f64| {
            let heard = self.heard.clone();
            let told = RcBlock::new(move |_: NonNull<NSNotification>| {
                heard.busy.set(then(heard.busy.get(), CACurrentMediaTime()));
            });
            let center = NSWorkspace::sharedWorkspace().notificationCenter();
            // SAFETY: the block only touches what it owns, and is called on this thread: launches are told there.
            self.news.push(unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &told) });
        };
        // SAFETY: constants of AppKit.
        let (will, did) =
            unsafe { (NSWorkspaceWillLaunchApplicationNotification, NSWorkspaceDidLaunchApplicationNotification) };
        on(will, |_, now| now + 12.0);
        on(did, |until, now| until.min(now + 0.8));
    }

    pub fn wish(&mut self, w: Wish) {
        let look = w.set.look;
        self.cat.wish(w);
        if let Some(b) = &mut self.ball {
            b.paint(look);
        }
    }
    pub fn has_yarn(&self) -> bool {
        self.ball.is_some()
    }
    /// Throws a ball of yarn, or puts it away.
    pub fn yarn(&mut self) {
        self.ball = match self.ball.take() {
            Some(_) => None,
            None => Ball::toss(self.main, &mut self.rng, self.cat.wish.set.look),
        };
    }
    pub fn follower(&self) -> &Follower {
        &self.cat.follower
    }
    pub fn number(&self) -> isize {
        self.window.windowNumber()
    }
    pub fn trail_number(&self) -> Option<isize> {
        self.trail.as_ref().filter(|t| t.shown).map(|t| t.window.windowNumber())
    }

    pub fn yarn_number(&self) -> Option<isize> {
        self.ball.as_ref().map(|b| b.window.windowNumber())
    }

    fn mouse(&mut self, dt: f64) -> MouseSample {
        if let Some(script) = &mut self.script {
            self.script_time += dt;
            return script(self.script_time);
        }
        let (at, held, now, keys) = (desk::pointer(), NSEvent::pressedMouseButtons(), desk::clicks(), desk::keys());
        let new = |i: usize| now[i].wrapping_sub(self.clicks[i]);
        let mouse = MouseSample {
            p: P2::new(at.x, at.y),
            left: held & 1 != 0,
            right: held & 2 != 0,
            other: held & 4 != 0,
            left_clicks: new(0),
            right_clicks: new(1),
            other_clicks: new(2),
            scroll: self.heard.scroll.take(),
            volume: self.said.take(),
            busy: CACurrentMediaTime() < self.heard.busy.get(),
            small: self.menu,
            typed: keys != self.keys,
        };
        (self.clicks, self.keys) = (now, keys);
        mouse
    }
    /// Things that only need a look a few times a second.
    fn look_around(&mut self) {
        self.screens = desk::screens(self.main);
        if self.script.is_some() {
            return;
        }
        let level = desk::volume();
        if let (Some(a), Some(b)) = (level, self.level)
            && (a - b).abs() > 0.004
        {
            self.said = level;
        }
        (self.level, self.menu) = (level, desk::menu_open());
        if self.cat.wish.set.show_dot {
            self.dot.look();
        }
    }

    /// One picture.
    pub fn frame(&mut self) -> Result<(), String> {
        let began = Instant::now();
        let done = self.next();
        self.busy += began.elapsed();
        done
    }
    fn next(&mut self) -> Result<(), String> {
        let now = self.link.timestamp();
        let dt = if self.before == 0.0 { 1.0 / 60.0 } else { (now - self.before).clamp(0.001, 0.05) };
        (self.before, self.tick, self.drawn) = (now, self.tick.wrapping_add(1), self.drawn + 1);
        self.slow += dt;
        if self.slow > 0.2 {
            self.slow = 0.0;
            self.look_around();
        }
        let (mouse, real) = (self.mouse(dt), self.script.is_none());
        if !real || !self.cat.wish.set.hide_pointer {
            self.arrow.show();
        } else if self.tick.is_multiple_of(6) {
            self.arrow.hide();
        }
        let cue = self.cat.step(dt, &mouse, Around::default());
        if let Some(cue) = cue.filter(|_| real) {
            sounds::play(cue, &self.cat.wish);
        }
        self.show()?;

        let set = &self.cat.wish.set;
        let dot = real && set.show_dot && set.hide_pointer && !self.cat.typing;
        self.dot.put(dot.then_some(mouse.p));
        if let Some(b) = &mut self.ball
            && !b.step(dt, mouse.p, mouse.left, set.look, &self.screens)
        {
            self.ball = None;
        }
        let rolling = self.ball.as_ref().is_some_and(|b| b.yarn.moving());
        self.keep_pace(if rolling || !real { Pace::Lively } else { self.cat.pace() });
        Ok(())
    }
    fn keep_pace(&mut self, pace: Pace) {
        if pace != self.pace {
            self.pace = pace;
            let (minimum, maximum, preferred) = match pace {
                Pace::Asleep => (15.0, 15.0, 15.0),
                Pace::Quiet => (15.0, 30.0, 30.0),
                Pace::Lively => (15.0, 120.0, 60.0),
            };
            self.link.setPreferredFrameRateRange(CAFrameRateRange { minimum, maximum, preferred });
        }
    }

    fn show(&mut self) -> Result<(), String> {
        let (p, cat) = (self.cat.follower.pos, &mut self.cat);
        let alpha = cat.fade * cat.wish.set.opacity;
        self.window.setAlphaValue(alpha);
        if cat.fade < 0.01 {
            return self.trail.as_mut().map_or(Ok(()), |t| t.draw(&self.gpu, &[], None, 0.0));
        }
        let on = desk::screen(&self.screens, p.x, p.y);
        let s = on.map_or(2.0, |s| s.scale);
        let (at, rig) = (cat.place(s), cat.rig());
        let (w, h) = (at.view.area.w, at.view.area.h);
        let size = CGSize::new(f64::from(w) / s, f64::from(h) / s);
        let corner = CGPoint::new(f64::from(at.left) / s, -f64::from(at.top + h) / s);
        let now = self.window.frame();
        if now.size != size {
            self.window.setFrame_display(CGRect::new(corner, size), false);
        } else if now.origin != corner {
            self.window.setFrameOrigin(corner);
        }

        let picture = cat.picture(&rig, &at.view);
        let mut mesh = None;
        if let Some(p) = picture.extras {
            let size = (p.width(), p.height());
            if self.extras.as_ref().is_none_or(|i| i.size != size) {
                self.extras = Some(self.gpu.image(size.0, size.1)?);
            }
            let image = self.extras.as_ref().ok_or("no room for a picture")?;
            self.gpu.write(image, Area::new(0, 0, w, h), p.data());
            mesh = Some((image, sheet(0.0, 0.0, w as f32, h as f32, 1.0)));
        }
        let mut jobs = Vec::with_capacity(2);
        if let Some(rig) = picture.rig {
            jobs.push(Job::Cat { rig, view: at.view });
        }
        if let Some((image, (vertices, indices))) = &mesh {
            let job = Job::Mesh { image, vertices, indices, clip: at.view.area };
            jobs.insert(if picture.extras_behind { 0 } else { jobs.len() }, job);
        }
        self.surface.paint(&self.gpu, (w as u32, h as u32), [0.0; 4], &jobs)?;

        let sparks = cat.trail();
        if self.trail.is_none() && !sparks.is_empty() {
            self.trail = Some(Trail::new(self.main, &self.gpu)?);
        }
        self.trail.as_mut().map_or(Ok(()), |t| t.draw(&self.gpu, &sparks, on, alpha))
    }
}
impl Drop for Overlay {
    fn drop(&mut self) {
        self.link.invalidate();
        for e in &self.ears {
            // SAFETY: this is what macOS gave us for them.
            unsafe { NSEvent::removeMonitor(e) };
        }
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        for n in &self.news {
            // SAFETY: as above.
            unsafe { center.removeObserver((**n).as_ref()) };
        }
        self.window.orderOut(None);
        self.dot.window.orderOut(None);
    }
}

/// What a hero leaves behind. The window covers one screen, and is only there while something can be seen.
struct Trail {
    window: Retained<NSPanel>,
    surface: Surface,
    shown: bool,
}
impl Trail {
    fn new(main: MainThreadMarker, gpu: &Gpu) -> Result<Self, String> {
        let window = clear_window(main, CGSize::new(100.0, 100.0), BEHIND);
        let surface = Surface::on(gpu, &*window.contentView().ok_or("a window without a view")?, false)?;
        Ok(Self { window, surface, shown: false })
    }
    fn draw(
        &mut self,
        gpu: &Gpu,
        sparks: &[cat_core::powers::Spark],
        on: Option<Sheet>,
        alpha: f64,
    ) -> Result<(), String> {
        let Some(on) = on.filter(|_| !sparks.is_empty()) else {
            if self.shown {
                self.shown = false;
                self.window.orderOut(None);
            }
            return Ok(());
        };
        let f = on.frame;
        if self.window.frame() != f {
            self.window.setFrame_display(f, false);
        }
        self.window.setAlphaValue(alpha);
        let (w, h) = ((f.size.width * on.scale) as i32, (f.size.height * on.scale) as i32);
        let at = V2::new(f.origin.x as f32, f.origin.y as f32);
        let view = View { area: Area::new(0, 0, w, h), scale: on.scale as f32, at };
        self.surface.paint(gpu, (w as u32, h as u32), [0.0; 4], &[Job::Sparks { list: sparks, view }])?;
        if !self.shown {
            self.shown = true;
            self.window.orderFrontRegardless();
        }
        Ok(())
    }
}
impl Drop for Trail {
    fn drop(&mut self) {
        self.window.orderOut(None);
    }
}

/// The arrow becomes a dot. Text, hand and resize pointers carry meaning, so those are shown as they are.
struct Dot {
    window: Retained<NSPanel>,
    dot: Retained<CALayer>,
    other: Retained<CALayer>,
    arrow: String,
    now: String,
}
fn signature(c: &NSCursor) -> String {
    format!("{:?} {:?}", c.image().size(), c.hotSpot())
}
impl Dot {
    const HALF: f64 = 48.0;

    fn new(main: MainThreadMarker) -> Result<Self, String> {
        let window = clear_window(main, CGSize::new(2.0 * Self::HALF, 2.0 * Self::HALF), DOT);
        let view = window.contentView().ok_or("a window without a view")?;
        view.setWantsLayer(true);
        let host = view.layer().ok_or("a window without a layer")?;
        let (dot, other) = (CALayer::new(), CALayer::new());
        dot.setBounds(CGRect::new(CGPoint::ZERO, CGSize::new(9.0, 9.0)));
        dot.setCornerRadius(4.5);
        dot.setPosition(CGPoint::new(Self::HALF, Self::HALF));
        dot.setBorderWidth(1.5);
        dot.setBorderColor(Some(&CGColor::new_generic_gray(1.0, 1.0)));
        dot.setBackgroundColor(Some(&CGColor::new_generic_gray(0.25, 0.95)));
        dot.setShadowOpacity(0.3);
        dot.setShadowRadius(1.5);
        dot.setShadowOffset(CGSize::ZERO);
        host.addSublayer(&dot);
        host.addSublayer(&other);
        Ok(Self { window, dot, other, arrow: signature(&NSCursor::arrowCursor()), now: String::new() })
    }
    /// Which pointer would the current app like to have?
    fn look(&mut self) {
        #[expect(deprecated, reason = "what is offered instead has to record the screen")]
        let Some(c) = NSCursor::currentSystemCursor() else { return };
        let now = signature(&c);
        if now == self.now {
            return;
        }
        let plain = now == self.arrow;
        self.now = now;
        still(|| {
            if !plain {
                let (picture, spot) = (c.image(), c.hotSpot());
                let size = picture.size();
                // Twice as large, for sharp screens.
                let mut room = CGRect::new(CGPoint::ZERO, CGSize::new(size.width * 2.0, size.height * 2.0));
                // SAFETY: the rectangle lives until the call returns.
                let i = unsafe { picture.CGImageForProposedRect_context_hints(&mut room, None, None) };
                show(&self.other, i.as_deref());
                let corner = CGPoint::new(Self::HALF - spot.x, Self::HALF - (size.height - spot.y));
                self.other.setFrame(CGRect::new(corner, size));
            }
            self.other.setHidden(plain);
            self.dot.setHidden(!plain);
        });
    }
    fn put(&self, at: Option<P2>) {
        self.window.setAlphaValue(if at.is_some() { 1.0 } else { 0.0 });
        if let Some(p) = at {
            self.window.setFrameOrigin(CGPoint::new(p.x - Self::HALF, p.y - Self::HALF));
        }
    }
}

/// What was done to the ball of yarn.
#[derive(Default)]
pub struct Touched {
    grab: Cell<bool>,
    away: Cell<bool>,
}
define_class!(
    // SAFETY: nothing about NSView is changed that it relies on.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Touched]
    #[name = "CatCursorYarn"]
    struct YarnView;

    impl YarnView {
        #[unsafe(method(acceptsFirstMouse:))]
        fn first(&self, _: Option<&NSEvent>) -> bool {
            true
        }
        #[unsafe(method_id(hitTest:))]
        fn hit(&self, p: CGPoint) -> Option<Retained<NSView>> {
            let half = f64::from(cat_art::toys::YARN) / 2.0;
            let inside = (p.x - half).hypot(p.y - half) < 20.0;
            inside.then(|| self.retain().into_super())
        }
        #[unsafe(method(mouseDown:))]
        fn down(&self, _: &NSEvent) {
            self.ivars().grab.set(true);
        }
        #[unsafe(method(rightMouseDown:))]
        fn right(&self, _: &NSEvent) {
            self.ivars().away.set(true);
        }
    }
);

/// The ball of yarn has its own small window, because it can be grabbed.
struct Ball {
    window: Retained<NSPanel>,
    view: Retained<YarnView>,
    /// Its own one, because macOS empties the one that belongs to the view.
    layer: Retained<CALayer>,
    yarn: Yarn,
    /// The turn, the design and the scale of the picture that is shown.
    drawn: Option<(i32, Look, u32)>,
    scale: f64,
}
impl Ball {
    const SIDE: f64 = cat_art::toys::YARN as f64;

    fn toss(main: MainThreadMarker, rng: &mut Rng, look: Look) -> Option<Self> {
        let size = CGSize::new(Self::SIDE, Self::SIDE);
        let window = clear_window(main, size, BEHIND);
        window.setIgnoresMouseEvents(false);
        let view = YarnView::alloc(main).set_ivars(Touched::default());
        // SAFETY: the usual way to make a view.
        let view: Retained<YarnView> =
            unsafe { msg_send![super(view), initWithFrame: CGRect::new(CGPoint::ZERO, size)] };
        view.setWantsLayer(true);
        window.setContentView(Some(&view));
        let layer = CALayer::new();
        layer.setFrame(CGRect::new(CGPoint::ZERO, size));
        view.layer()?.addSublayer(&layer);
        let at = desk::pointer();
        let yarn = Yarn::toss(P2::new(at.x, at.y), 1.0, rng);
        let mut b = Self { window, view, layer, yarn, drawn: None, scale: 2.0 };
        b.paint(look);
        b.window.orderFrontRegardless();
        Some(b)
    }
    /// Returns whether it is still there.
    fn step(&mut self, dt: f64, at: P2, held: bool, look: Look, screens: &[Sheet]) -> bool {
        if self.view.ivars().away.take() {
            return false;
        }
        let grab = self.view.ivars().grab.take();
        if grab {
            self.yarn.grab();
        }
        let was = self.yarn.moving();
        if let Some(s) = desk::screen(screens, self.yarn.p.x, self.yarn.p.y) {
            let (a, b) = (s.room.min(), s.room.max());
            self.scale = s.scale;
            // The button may only be noticed a moment after the click.
            self.yarn.step(dt, at, held || grab, &Room { left: a.x, bottom: a.y, right: b.x, top: b.y });
        }
        if was || self.yarn.moving() {
            self.paint(look);
        }
        true
    }
    fn paint(&mut self, look: Look) {
        let corner = CGPoint::new(self.yarn.p.x - Self::SIDE / 2.0, self.yarn.p.y - Self::SIDE / 2.0);
        self.window.setFrameOrigin(corner);
        // It looks the same after a small turn, so most of the time only the window moves.
        let px = (Self::SIDE * self.scale) as u32;
        let now = Some(((self.yarn.spin * 24.0).round() as i32, look, px));
        if self.drawn != now {
            self.drawn = now;
            still(|| show(&self.layer, image(&cat_art::toys::yarn(px, self.yarn.spin as f32, look)).as_deref()));
        }
    }
}
impl Drop for Ball {
    fn drop(&mut self) {
        self.window.orderOut(None);
    }
}
