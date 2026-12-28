//! Tries the app on a real Mac. Run it with `--self-test <folder for pictures>`.

use std::cell::Cell;
use std::collections::HashSet;
use std::ffi::{CString, c_char, c_void};
use std::path::Path;
use std::process::{Command, ExitCode};
use std::rc::Rc;
use std::time::Instant;

use cat_core::follower::MouseSample;
use cat_core::library::{Look, Settings};
use cat_core::maths::P2;
use cat_core::pose::Act;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread as _, MainThreadMarker, Message as _};
use objc2_app_kit::*;
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGImage, CGWarpMouseCursorPosition, CGWindowImageOption, CGWindowListOption};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSDictionary, NSString, NSUserDefaults};

use super::desk::{self, Arrow};
use super::{APP, App, Event, handle, later, life};
use crate::checks::Log;
use crate::model;

/// Lets the app live for a while.
fn live(main: MainThreadMarker, seconds: f64, mut each: impl FnMut()) {
    let app = NSApplication::sharedApplication(main);
    let began = Instant::now();
    while began.elapsed().as_secs_f64() < seconds {
        // SAFETY: a constant of Foundation.
        let mode = unsafe { NSDefaultRunLoopMode };
        let until = NSDate::dateWithTimeIntervalSinceNow(0.01);
        if let Some(e) = app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&until), mode, true)
        {
            app.sendEvent(&e);
        }
        each();
    }
}
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.borrow_mut().as_mut().map(f))
}

/// A picture of one of our own windows. That needs no permission.
fn shot(file: &Path, window: isize) {
    type Take = extern "C" fn(CGRect, CGWindowListOption, u32, CGWindowImageOption) -> *mut CGImage;
    unsafe extern "C" {
        fn dlsym(from: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    let null = CGRect::new(CGPoint::new(f64::INFINITY, f64::INFINITY), CGSize::ZERO);
    // SAFETY: Apple took the function out of the headers, but not out of the system.
    let picture = unsafe {
        let name = CString::from(c"CGWindowListCreateImage");
        let f = dlsym(std::ptr::without_provenance_mut(-2isize as usize), name.as_ptr());
        if f.is_null() {
            return;
        }
        let take: Take = std::mem::transmute(f);
        let i = take(
            null,
            CGWindowListOption::OptionIncludingWindow,
            window as u32,
            CGWindowImageOption::BoundsIgnoreFraming,
        );
        std::ptr::NonNull::new(i).map(|i| CFRetained::from_raw(i))
    };
    let Some(picture) = picture else { return };
    let r = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &picture);
    // SAFETY: no properties are needed.
    let png = unsafe { r.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) };
    if let Some(png) = png {
        _ = std::fs::write(file, png.to_vec());
    }
}
/// How much of a picture is filled, from 0 to 1.
fn filled(file: &Path) -> f64 {
    let Ok(p) = cat_art::Pixmap::load_png(file) else { return 0.0 };
    p.pixels().iter().filter(|c| c.alpha() > 200).count() as f64 / p.pixels().len() as f64
}
/// Takes a picture of a window, and looks at how much is on it.
fn seen(log: &mut Log, what: &str, file: &Path, window: Option<isize>) {
    if let Some(w) = window {
        shot(file, w);
    }
    let part = filled(file);
    log.check(what, (0.05..0.95).contains(&part), format!("{:.0} % of its window", part * 100.0));
}
/// The whole screen, if macOS lets us.
fn screen(file: &Path) {
    _ = Command::new("screencapture").args(["-x", "-C"]).arg(file).status();
}

pub fn wants_old_settings() -> bool {
    std::env::var_os("CATCURSOR_BRING").is_some()
}

/// What the Swift app has left behind is taken over.
fn old_settings(log: &mut Log) {
    let name = NSString::from_str("local.catcursor.test");
    let Some(d) = NSUserDefaults::initWithSuiteName(NSUserDefaults::alloc(), Some(&name)) else { return };
    let texts = [("selected", "fox"), ("look", "parts"), ("toy", "fish"), ("language", "fr")];
    // SAFETY: texts and numbers can be kept in there.
    unsafe {
        for (k, v) in texts {
            d.setObject_forKey(Some(&NSString::from_str(v)), &NSString::from_str(k));
        }
        d.setBool_forKey(false, &NSString::from_str("naps"));
        d.setDouble_forKey(0.25, &NSString::from_str("soundVolume"));
    }
    let got = super::old_settings(&d);
    let want = Settings {
        selected: "fox".into(),
        look: Look::Parts,
        toy: cat_core::toys::Plaything::Fish,
        language: "fr".into(),
        naps: false,
        sound_volume: 0.25,
        ..Settings::default()
    };
    log.check("takes over the settings of the Swift app", got.as_ref() == Some(&want), format!("{got:?}"));
    d.removePersistentDomainForName(&name);
}

/// The made-up mouse runs, clicks, scrolls, changes the volume and shakes.
fn moves(main: MainThreadMarker, log: &mut Log, folder: &Path) {
    let s = desk::screens(main)[0].frame;
    let c = P2::new(s.mid().x, s.mid().y);
    // On a slow computer the time of the cat goes slower than the clock.
    let played = Rc::new(Cell::new(0.0));
    let clock = played.clone();
    with(|a| {
        a.model.select("voltpaw");
        a.follow();
        let Some(cat) = &mut a.cat else { return };
        // These happen once, however slow the pictures are.
        let (mut click, mut volume) = (Some(1), Some(0.8));
        cat.script = Some(Box::new(move |t| {
            clock.set(t);
            let mut m = MouseSample::at(c.x, c.y);
            match t {
                ..1.5 => m.p = P2::new(c.x + 300.0 * (t * 3.0).cos(), c.y + 160.0 * (t * 3.0).sin()),
                2.2..2.8 => m.left_clicks = click.take().unwrap_or(0),
                3.0..4.0 => m.scroll = 5.0,
                4.4..5.0 => m.volume = volume.take(),
                5.5..7.0 => m.p.x += 160.0 * (t * 25.0).sin(),
                _ => {}
            }
            m
        }));
    });
    let (mut seen, mut shots, began) = (HashSet::new(), 0, Instant::now());
    let count = || with(|a| a.cat.as_ref().map(|c| (c.drawn, c.busy.as_secs_f64()))).flatten().unwrap_or_default();
    let first = count();
    let mut look = || {
        let t = began.elapsed().as_secs_f64();
        let now = with(|a| a.cat.as_ref().map(|c| (c.follower().anim.act, c.number(), c.trail_number()))).flatten();
        let Some((act, number, trail)) = now else { return };
        let new = seen.insert(act);
        // One for each move, a moment after it has begun.
        if new && t > 0.3 || shots == 0 && t > 0.8 {
            shots += 1;
            shot(&folder.join(format!("screen-{}.png", act.name())), number);
            if let Some(n) = trail {
                shot(&folder.join(format!("screen-trail-{}.png", act.name())), n);
            }
        }
    };
    while played.get() < 8.0 && began.elapsed().as_secs() < 40 {
        live(main, 0.1, &mut look);
    }
    let took = began.elapsed().as_secs_f64();
    log.check("the moves were played to their end", played.get() >= 8.0, format!("{:.1} s", played.get()));
    let (n, busy) = (count().0 - first.0, count().1 - first.1);
    log.check("the cat runs on screen", n > 120, format!("{n} frames in {took:.1} s"));
    let most = NSScreen::screens(main).iter().map(|s| s.maximumFramesPerSecond()).max();
    log.say("the screen can show", format!("{most:?} a second, one takes {:.1} ms", 1e3 * busy / f64::from(n.max(1))));
    for act in [Act::Run, Act::LeftPaw, Act::Roll, Act::Meow, Act::Fall] {
        log.check(&format!("shows {}", act.name()), seen.contains(&act), "");
    }
}

/// The real pointer, and the arrow of macOS.
fn pointer(main: MainThreadMarker, log: &mut Log, folder: &Path) {
    with(|a| a.cat.as_mut().map(|c| c.script = None));
    let s = desk::screens(main)[0].frame;
    let to = CGPoint::new((s.size.width / 3.0).round(), (s.size.height / 3.0).round());
    // Counted from the top here.
    let moved = CGWarpMouseCursorPosition(to);
    live(main, 2.5, || {});
    let (at, cat) = (desk::pointer(), with(|a| a.cat.as_ref().map(|c| c.follower().pos)).flatten().unwrap_or_default());
    log.say("the pointer was moved", format!("{moved:?} to {:.0} {:.0}", at.x, at.y));
    let gap = (at.x - cat.x).hypot(at.y - cat.y);
    log.check("stands at the real pointer", gap < 60.0, format!("{gap:.0} points away"));
    log.check("the arrow is hidden", !Arrow::visible(), "");
    let number = with(|a| a.cat.as_ref().map(|c| c.number())).flatten();
    seen(log, "the cat can be seen", &folder.join("cat.png"), number);
    screen(&folder.join("desktop-cat.png"));

    with(|a| a.cat.as_mut().map(|c| c.yarn()));
    live(main, 1.0, || {});
    log.check("throws the yarn", with(|a| a.cat.as_ref().is_some_and(|c| c.has_yarn())) == Some(true), "");
    let yarn = with(|a| a.cat.as_ref().and_then(|c| c.yarn_number())).flatten();
    seen(log, "the yarn can be seen", &folder.join("yarn.png"), yarn);
    screen(&folder.join("desktop-yarn.png"));
    with(|a| a.cat.as_mut().map(|c| c.yarn()));
    log.check("puts the yarn away", with(|a| a.cat.as_ref().is_some_and(|c| c.has_yarn())) == Some(false), "");

    handle(Event::Key);
    live(main, 0.5, || {});
    log.check("the shortcut takes the cat away", with(|a| a.cat.is_none()) == Some(true), "");
    log.check("gives the arrow back", Arrow::visible(), "");
    handle(Event::Key);
    live(main, 0.5, || {});
    log.check("and it returns", with(|a| a.cat.is_some()) == Some(true), "");
    log.say("the volume", format!("{:?}", desk::volume()));
    log.say("a menu is open", desk::menu_open());
}

fn menu(main: MainThreadMarker, log: &mut Log, folder: &Path) {
    let Some(button) = with(|a| a.item.button(main)).flatten() else { return log.check("has an icon", false, "") };
    log.check("has an icon", button.image().is_some(), "");
    // SAFETY: it is a button, and nobody asked.
    let click = || unsafe { button.performClick(None) };
    let open = || {
        with(|a| a.menu.as_ref().map(|m| (m.window().isVisible(), m.window().isKeyWindow(), m.window().frame())))
            .flatten()
    };
    click();
    live(main, 1.0, || {});
    let now = open();
    log.check("a click opens the menu", now.is_some_and(|(seen, key, _)| seen && key), format!("{now:?}"));
    if let Some((_, _, f)) = now {
        let all = desk::screens(main);
        let room = desk::screen(&all, f.mid().x, f.mid().y).map(|s| s.room).unwrap_or_default();
        let (a, b, c, d) = (f.min(), f.max(), room.min(), room.max());
        let good = a.x >= c.x - 18.0 && b.x <= d.x + 18.0 && a.y >= c.y && b.y <= d.y + 18.0;
        log.check("it is on the screen, under the menu bar", good, format!("{f:?} in {room:?}"));
    }
    let number = with(|a| a.menu.as_ref().map(|m| m.window().windowNumber())).flatten();
    seen(log, "the menu can be seen", &folder.join("menu.png"), number);
    screen(&folder.join("desktop-menu.png"));
    click();
    live(main, 0.3, || {});
    log.check("a second click closes it", open().is_none(), "");
    click();
    live(main, 0.5, || {});
    let there = open().is_some();
    let window: Option<Retained<NSPanel>> = with(|a| a.menu.as_ref().map(|m| m.window().retain())).flatten();
    if let Some(w) = window {
        // SAFETY: the same as pressing Escape.
        let () = unsafe { objc2::msg_send![&*w, cancelOperation: None::<&objc2::runtime::AnyObject>] };
    }
    live(main, 0.3, || {});
    log.check("Escape closes it", there && open().is_none(), "");
}

fn settings(main: MainThreadMarker, log: &mut Log, folder: &Path) {
    later(Event::Open);
    let (began, mut size) = (Instant::now(), None);
    while size.is_none() && began.elapsed().as_secs() < 20 {
        live(main, 0.1, || {});
        let id = with(|a| a.settings.as_ref().map(|c| c.id())).flatten();
        size = id.and_then(window_of);
    }
    let took = began.elapsed().as_secs_f64();
    live(main, 2.0, || {});
    let id = with(|a| a.settings.as_mut().and_then(|c| c.alive().then(|| c.id()))).flatten();
    log.check("the settings open", id.is_some(), "");
    let Some(id) = id else { return };
    let large = size.is_some_and(|(w, h)| w >= 870.0 && h > 600.0);
    log.check("and have a window", large, format!("{size:?} after {took:.1} s"));
    screen(&folder.join("desktop-settings.png"));
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(id as i32);
    log.say("in front", app.as_ref().is_some_and(|a| a.isActive()));
    log.check(
        "with a place in the Dock",
        app.is_some_and(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular),
        "",
    );
    // A change made here is heard over there, and does not come back as an echo.
    with(|a| {
        a.model.select("marmalade");
        a.changed();
    });
    live(main, 1.0, || {});
    screen(&folder.join("desktop-settings-2.png"));
    log.check("the settings stay open", with(|a| a.settings.as_mut().is_some_and(|c| c.alive())) == Some(true), "");
}
/// The size of the largest window of another process.
fn window_of(process: u32) -> Option<(f64, f64)> {
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSArray, NSNumber};
    let list = objc2_core_graphics::CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0)?;
    // SAFETY: the list holds dictionaries with texts as keys.
    let list: &NSArray<NSDictionary<NSString, AnyObject>> = unsafe { &*CFRetained::as_ptr(&list).as_ptr().cast() };
    let number = |o: Retained<AnyObject>| o.downcast::<NSNumber>().ok().map(|n| n.as_f64());
    let sizes = list.iter().filter_map(|w| {
        let owner = number(w.objectForKey(&NSString::from_str("kCGWindowOwnerPID"))?)?;
        let bounds = w.objectForKey(&NSString::from_str("kCGWindowBounds"))?;
        // SAFETY: the bounds are a dictionary with numbers.
        let bounds: Retained<NSDictionary<NSString, AnyObject>> = unsafe { Retained::cast_unchecked(bounds) };
        let get = |k: &str| number(bounds.objectForKey(&NSString::from_str(k))?);
        (owner == f64::from(process)).then_some((get("Width")?, get("Height")?))
    });
    sizes.max_by(|a, b| (a.0 * a.1).total_cmp(&(b.0 * b.1)))
}

pub fn run(folder: &Path) -> ExitCode {
    let main = super::main_thread();
    _ = std::fs::create_dir_all(folder);
    let mut log = Log::new();
    old_settings(&mut log);
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let ear = life(main, true);
    app.setDelegate(Some(ProtocolObject::from_ref(&*ear)));
    app.finishLaunching();
    live(main, 0.5, || {});
    log.check("the cat starts", with(|a| a.cat.is_some()) == Some(true), "");
    moves(main, &mut log, folder);
    pointer(main, &mut log, folder);
    menu(main, &mut log, folder);
    settings(main, &mut log, folder);

    let began = Instant::now();
    if let Some(a) = APP.take() {
        a.leave();
    }
    log.check("everything closes", Arrow::visible(), format!("in {} ms", began.elapsed().as_millis()));
    log.say("starts with the Mac", super::at_login());
    let errors = std::fs::read_to_string(model::folder().join("errors.txt")).unwrap_or_default();
    log.check("no errors", errors.is_empty(), errors);
    log.end(folder)
}
