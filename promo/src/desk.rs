//! A cat that lives on a desktop. Everything is placed in points of a desktop of 1900 x 1117, y down, and `area` turns
//! that around.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use cat_art::Pixmap;
use cat_art::canvas::{Canvas, Ink, Shape};
use cat_core::follower::{Follower, MouseSample};
use cat_core::maths::P2;
use cat_core::style::Style;
use tiny_skia::{BlendMode, IntRect, Shader};

use crate::film::{FPS, Film};
use crate::paint::*;
use crate::words::{Font, line, write};

pub const END: f64 = 25.0;
const W: f64 = 1080.0;
const H: f64 = 1920.0;
const DW: f64 = 1900.0;
const DH: f64 = 1117.0;
/// The parts of desk.html are this much sharper than the desktop.
const SHARP: f64 = 2.5;

type Layers = HashMap<&'static str, Pixmap>;

/// Every part of desk.html as a transparent picture. Chrome draws them.
pub fn layers(folder: &Path) -> Arc<Layers> {
    const PARTS: [(&str, u32, u32); 9] = [
        ("bg", 1900, 1117),
        ("frame", 620, 830),
        ("page", 620, 2300),
        ("sheet", 660, 420),
        ("player", 520, 520),
        ("note", 520, 78),
        ("mail", 520, 420),
        ("file", 520, 130),
        ("trash", 520, 70),
    ];
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("desk/desk.html");
    let folder = folder.join("layers");
    std::fs::create_dir_all(&folder).expect("the folder can be written to");
    let open = |(name, w, h): (&'static str, u32, u32)| {
        let (file, own) = (folder.join(format!("{name}.png")), folder.join(format!("chrome-{name}")));
        if !file.exists() {
            let mut c = Command::new(chrome());
            c.args(["--headless=new", "--hide-scrollbars", "--default-background-color=00000000"]);
            c.args(["--disable-features=MacAppCodeSignClone", "--force-device-scale-factor=2.5"]);
            c.arg(format!("--user-data-dir={}", own.display())).arg(format!("--window-size={w},{}", h + 200));
            c.arg(format!("--screenshot={}", file.display()));
            if cfg!(target_os = "linux") {
                c.arg("--no-sandbox");
            }
            let out = c.arg(format!("file://{}?l={name}", page.display())).output();
            _ = std::fs::remove_dir_all(own);
            assert!(out.is_ok() && file.exists(), "Chrome could not draw {name}: {out:?}");
        }
        // Chrome keeps some of the window for itself, so it was made larger.
        let size = IntRect::from_xywh(0, 0, w * 5 / 2, h * 5 / 2).expect("the size is in range");
        let whole = Pixmap::load_png(file).expect("Chrome writes pictures");
        (name, whole.clone_rect(size).expect("the picture is large enough"))
    };
    Arc::new(PARTS.into_iter().map(open).collect())
}
/// Chrome is where it usually is, or where CHROME says.
fn chrome() -> PathBuf {
    let known = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
    ];
    let own = std::env::var_os("CHROME").map(PathBuf::from);
    let found = own.into_iter().chain(known.map(PathBuf::from)).find(|p| p.exists());
    found.expect("Chrome is needed for the desktop. CHROME can say where it is")
}

/// The pointer's day: time, x, y
const PATH: [(f64, f64, f64); 16] = [
    (0.0, 130.0, 1010.0),
    (0.5, 130.0, 1010.0),
    (1.7, 400.0, 660.0),
    (5.0, 400.0, 660.0),
    (6.0, 1118.0, 384.0),
    (7.7, 1118.0, 384.0),
    (8.7, 1512.0, 124.0),
    (9.5, 1512.0, 124.0),
    (10.5, 1255.0, 800.0),
    (10.9, 1255.0, 800.0),
    (12.1, 1235.0, 1062.0),
    (12.7, 1235.0, 1062.0),
    (13.7, 1640.0, 660.0),
    (17.2, 1640.0, 660.0),
    (17.7, 1600.0, 692.0),
    (30.0, 1600.0, 692.0),
];
/// The camera: time, zoom, how far it looks above and to the right of the pointer
const CAMERA: [(f64, f64, f64, f64); 16] = [
    (0.0, 1.74, 40.0, 0.0),
    (1.6, 2.1, 60.0, -20.0),
    (5.0, 2.1, 60.0, 0.0),
    (5.8, 2.0, 30.0, 70.0),
    (6.3, 2.4, 60.0, 90.0),
    (7.6, 2.4, 60.0, 90.0),
    (8.5, 2.15, 0.0, 140.0),
    (9.6, 2.15, 0.0, 140.0),
    (10.4, 1.9, 60.0, 30.0),
    (12.6, 2.3, 40.0, 30.0),
    (13.6, 2.05, 100.0, 0.0),
    (15.6, 2.05, 100.0, 0.0),
    (16.6, 2.7, 60.0, 0.0),
    (17.8, 2.7, 60.0, 0.0),
    (21.5, 3.1, 30.0, 0.0),
    (30.0, 3.2, 30.0, 0.0),
];
const CAPTIONS: [(f64, f64, &str); 7] = [
    (0.3, 2.3, "There's a cat living on my desktop"),
    (2.6, 4.9, "It reads with me"),
    (6.0, 7.7, "It does the budget"),
    (8.3, 9.8, "It declines meetings"),
    (10.7, 12.6, "It takes out the trash"),
    (13.6, 15.7, "It has opinions about volume"),
    (16.0, 18.0, "And when the day is done…"),
];
const CLICKS: [f64; 5] = [6.2, 6.6, 7.0, 9.0, 10.8];
const VOLUMES: [f64; 2] = [14.0, 14.8];
const GRAB: f64 = 10.8;
const DROP: f64 = 12.15;

fn pointer(t: f64) -> P2 {
    let mut p = P2::new(PATH[0].1, PATH[0].2);
    for (i, (a, b)) in PATH.iter().zip(&PATH[1..]).enumerate().filter(|(_, (a, _))| t >= a.0) {
        let k = ease((t - a.0) / (b.0 - a.0));
        // No hand moves in a straight line.
        let bow = (std::f64::consts::PI * k).sin() * if i % 2 == 0 { -26.0 } else { 26.0 };
        let far = (b.1 - a.1).hypot(b.2 - a.2) > 40.0;
        p = P2::new(mix(a.1, b.1, k), mix(a.2, b.2, k) + if far { bow } else { 0.0 });
    }
    if t > 15.9 && t < 17.1 {
        p.x += 34.0 * ((t - 15.9) * std::f64::consts::TAU * 3.0).sin();
    }
    p
}

pub struct Desk {
    layers: Arc<Layers>,
    cat: Style,
    f: Follower,
    zoom: f64,
    cam: P2,
    cam_speed: P2,
    last: f64,
    scrolled: f64,
    speed: f64,
    napped: bool,
    pointer: P2,
    file: P2,
    note: P2,
    note_speed: Option<P2>,
    note_tilt: f64,
}

/// A box on the desktop.
fn on(x: f64, y: f64, w: f64, h: f64, r: f64) -> Shape {
    area(x, DH - y - h, w, h, r)
}

impl Desk {
    pub fn new(layers: Arc<Layers>) -> Self {
        let mut f = Follower::new(1);
        f.size = 1.12;
        f.jump(P2::new(60.0, DH - 1030.0));
        Self {
            layers,
            cat: style("marmalade"),
            f,
            zoom: 1.74,
            cam: P2::new(330.0, 560.0),
            cam_speed: P2::default(),
            last: -1.0,
            scrolled: 0.0,
            speed: 0.0,
            napped: false,
            pointer: P2::default(),
            file: P2::new(1313.0, 770.0),
            note: P2::new(1535.0, 44.0),
            note_speed: None,
            note_tilt: 0.0,
        }
    }

    fn put(&self, c: &mut Canvas<'_>, name: &str, x: f64, y: f64) {
        let p = &self.layers[name];
        let (w, h) = (f64::from(p.width()) / SHARP, f64::from(p.height()) / SHARP);
        c.picture(p.as_ref(), x as f32, (DH - y - h) as f32, w as f32, h as f32);
    }
    /// One of the pictures with a shadow below. `deep` is how high it floats.
    fn window(&self, c: &mut Canvas<'_>, name: &str, [x, y, w, h]: [f64; 4], r: f64, deep: f64, ink: Ink) {
        let below = on(x + 1.0, y + 1.0, w - 2.0, h - 2.0, r);
        let shadow = Ink::BLACK.fade(0.42);
        c.shadowed((44.0 * deep) as f32, (18.0 * deep) as f32, shadow, |c| c.fill(&below, ink));
        self.put(c, name, x, y);
    }

    /// Every tap adds a zero.
    fn budget(&self, c: &mut Canvas<'_>, t: f64) {
        let taps = CLICKS[..3].iter().filter(|at| t >= *at + 0.07);
        let (since, taps) = (t - taps.clone().next_back().unwrap_or(&-9.0) - 0.07, taps.count());
        let (cell, green) = (on(1140.0, 331.0, 149.0, 41.0, 0.0), Ink::hex("2F9E78"));
        c.fill(&cell, Ink::hex(if taps > 0 { "FFF1C9" } else { "FFFFFF" }));
        c.line(&cell, green, 2.5);
        let (y, size) = (DH - 351.5, 15.0 * (1.0 + 0.45 * (-since * 9.0).exp()));
        let price = ["$12", "$120", "$1,200", "$12,000"][taps];
        write(c, price, at(1275.0, y), size as f32, Font::Bold, Ink::hex("1D1D1F"), 1.0);
        let state = ["", "Hmm", "Essential", "Approved"][taps];
        write(c, state, at(1304.0, y), 15.0, Font::Semi, green, 0.0);
    }

    fn player(&self, c: &mut Canvas<'_>, t: f64) {
        let playing = ease((t - 13.7) / 0.3) * (1.0 - ease((t - 18.2) / 2.5));
        let loud = match t {
            ..14.05 => 0.4,
            ..14.85 => 0.65,
            _ => 1.0,
        };
        self.window(c, "player", [1480.0, 200.0, 380.0, 520.0], 12.0, 1.0, Ink::hex("1F2430"));
        c.fill(&on(1496.0, 600.0, 348.0, 5.0, 2.5), Ink::hex("3A4152"));
        c.fill(&on(1496.0, 600.0, 60.0 + 7.0 * (t.min(19.0) - 13.7).max(0.0), 5.0, 2.5), Ink::hex("F2A65A"));
        for i in 0..24 {
            let q = (t * (5.0 + f64::from(i % 5)) + f64::from(i) * 1.7).sin().abs();
            let v = 4.0 + 52.0 * q * playing * loud;
            let ink = Ink::hex(if i % 3 == 0 { "F2A65A" } else { "C4574F" });
            c.fill(&on(1498.0 + f64::from(i) * 14.6, 690.0 - v, 8.0, v, 4.0), ink);
        }
    }

    fn trash(&self, c: &mut Canvas<'_>, t: f64) {
        let (held, after) = (t > GRAB && t < DROP, t - DROP);
        let gulp = if after >= 0.0 { (-after * 7.0).exp() * (after * 24.0).cos() } else { 0.0 };
        let far = (self.file.x - 1292.0).hypot(self.file.y - 1058.0);
        let near = if held { ease(1.0 - far / 140.0) } else { 0.0 };
        c.apart(|c| {
            let (x, y) = at(1294.0, DH - 1090.0);
            c.shift(x, y);
            c.scale((1.0 + 0.14 * near + 0.2 * gulp) as f32, (1.0 + 0.14 * near - 0.2 * gulp) as f32);
            c.shift(-x, -y);
            self.put(c, "trash", 1262.0, 1022.0);
        });
        let gone = ease(after / 0.22);
        if gone >= 1.0 {
            return;
        }
        let (x, y) = (mix(self.file.x, 1292.0, gone), mix(self.file.y, 1050.0, gone));
        c.apart(|c| {
            c.fade((1.0 - gone * 0.6) as f32);
            let (mx, my, k) = (x as f32, (DH - y) as f32, (1.0 - gone * 0.85) as f32);
            c.shift(mx, my);
            c.scale(k, k);
            c.shift(-mx, -my);
            if t >= GRAB {
                c.fill(&on(x - 52.0, y - 58.0, 104.0, 112.0, 12.0), Ink::BLACK.fade(0.18));
            }
            self.put(c, "file", x - 60.0, y - 68.0);
            if t >= GRAB {
                c.fill(&on(x - 78.0, y + 62.0, 156.0, 24.0, 7.0), Ink::hex("0A64DC"));
            }
            write(c, "final_FINAL_v7.pdf", at(x, DH - y - 74.0), 14.5, Font::Semi, Ink::WHITE, 0.5);
        });
    }

    fn note(&self, c: &mut Canvas<'_>, t: f64) {
        let (x, y) = (self.note.x + 380.0 * (1.0 - ease((t - 7.6) / 0.35)), self.note.y);
        c.apart(|c| {
            let (mx, my) = at(x + 175.0, DH - y - 39.0);
            c.shift(mx, my);
            c.turn(self.note_tilt as f32);
            c.shift(-mx, -my);
            self.window(c, "note", [x, y, 350.0, 78.0], 18.0, 0.6, Ink::WHITE);
        });
    }

    /// The screens stay a little warm, and the cat stays readable.
    fn evening(&self, c: &mut Canvas<'_>, night: f64) {
        let [r, g, b] = [0.72, 0.66, 0.42].map(|k| ((1.0 - k * night) * 255.0).round() as u8);
        let whole = area(0.0, 0.0, DW, DH, 0.0);
        c.fill_with(&whole, Shader::SolidColor(tiny_skia::Color::from_rgba8(r, g, b, 255)), BlendMode::Multiply);
        let lamp = P2::new(self.f.pos.x + 10.0, self.f.pos.y + 25.0);
        let light = [(0.0, hex("FFB861", 0.5 * night)), (1.0, hex("FF994D", 0.0))];
        around(c, &dot(lamp, 230.0), lamp, 230.0, &light, BlendMode::Screen);
    }

    fn desktop(&self, c: &mut Canvas<'_>, t: f64) {
        self.put(c, "bg", 0.0, 0.0);
        let clock = if t < 17.0 {
            format!("Sun 9:{:02}", 2 + (t * 2.4) as u32)
        } else {
            format!("Sun 22:{:02}", 10 + ((t - 17.0) * 3.0) as u32)
        };
        write(c, &clock, at(1880.0, DH - 14.0), 13.5, Font::Medium, grey(0.1, 1.0), 1.0);

        self.window(c, "frame", [70.0, 90.0, 620.0, 830.0], 12.0, 1.0, Ink::WHITE);
        c.inside(&on(70.0, 130.0, 620.0, 790.0, 12.0), |c| {
            c.inside(&on(70.0, 142.0, 620.0, 778.0, 0.0), |c| self.put(c, "page", 70.0, 142.0 - self.scrolled));
        });
        let bar = on(680.0, 152.0 + self.scrolled / 2300.0 * 766.0, 6.0, 240.0, 3.0);
        c.fill(&bar, grey(0.2, 0.35 + 0.4 * (self.speed / 6.0).min(1.0)));
        self.window(c, "mail", [740.0, 590.0, 470.0, 386.0], 12.0, 1.0, Ink::WHITE);
        self.window(c, "sheet", [780.0, 110.0, 660.0, 388.0], 12.0, 1.0, Ink::WHITE);
        self.budget(c, t);
        self.player(c, t);
        self.trash(c, t);
        if t > 7.5 && self.note.y < 1300.0 {
            self.note(c, t);
        }
        if t > 13.8 && t < 15.8 {
            // How loud it is.
            let v = 0.3 + 0.25 * ease((t - 13.98) / 0.2) + 0.42 * ease((t - 14.78) / 0.2);
            c.apart(|c| {
                c.fade(span(t, 13.8, 15.8, 0.25, 0.25) as f32);
                let bar = on(1800.0, 300.0, 30.0, 200.0, 15.0);
                c.fill(&bar, Ink::WHITE.fade(0.35));
                let full = on(1800.0, 300.0 + 200.0 * (1.0 - v), 30.0, 200.0 * v, 0.0);
                c.inside(&bar, |c| c.fill(&full, Ink::WHITE));
            });
        }
        let night = ease((t - 17.6) / 2.6);
        if night > 0.0 {
            self.evening(c, night);
        }
    }

    fn titles(c: &mut Canvas<'_>, t: f64) {
        for (a, b, s) in CAPTIONS.into_iter().filter(|(a, b, _)| t >= *a && t < *b) {
            let (k, w) = (span(t, a, b, 0.22, 0.2), f64::from(line(s, Font::Bold).width) * 50.0 + 68.0);
            let y = if a < 1.0 || a == 10.7 { 1500.0 } else { 430.0 } - 14.0 * (1.0 - k);
            c.apart(|c| {
                c.fade(k as f32);
                c.fill(&area(540.0 - w / 2.0, y, w, 98.0, 30.0), grey(0.07, 0.82));
                write(c, s, at(540.0, y + 49.0), 50.0, Font::Bold, Ink::WHITE, 0.5);
            });
        }
        let out = ease((t - 20.8) / 0.6);
        if out > 0.0 {
            c.apart(|c| {
                c.fade(out as f32);
                let low = 20.0 * (1.0 - out);
                c.shadowed(30.0, 0.0, Ink::BLACK.fade(0.7), |c| {
                    write(c, "Cat Cursor", at(540.0, 1520.0 - low), 118.0, Font::Heavy, Ink::WHITE, 0.5);
                    write(c, "Free for Mac", at(540.0, 1420.0 - low), 50.0, Font::Semi, Ink::WHITE.fade(0.9), 0.5);
                });
            });
        }
        if t < 0.3 || t > END - 0.5 {
            let dark = (1.0 - ease(t / 0.3)).max(ease((t - END + 0.5) / 0.45));
            c.fill(&area(0.0, 0.0, W, H, 0.0), Ink::BLACK.fade(dark as f32));
        }
    }
}

impl Film for Desk {
    fn size(&self) -> (u32, u32) {
        (W as u32, H as u32)
    }

    fn step(&mut self, n: usize) {
        let t = n as f64 / FPS;
        let p = pointer(t);
        let now = |times: &[f64]| times.iter().any(|at| self.last < *at && t >= *at);
        let mut m = MouseSample::at(p.x, DH - p.y);
        m.left_clicks = u32::from(now(&CLICKS));
        m.left = CLICKS.iter().any(|at| (*at..at + 0.1).contains(&t)) || (GRAB..DROP).contains(&t);
        let rolling = t > 2.5 && t < 4.7;
        self.speed += (if rolling { 7.6 } else { 0.0 } - self.speed) * 0.09;
        self.scrolled += self.speed;
        if self.speed > 0.9 {
            m.scroll = if rolling { 6.0 } else { 0.0 };
        }
        if now(&VOLUMES) {
            m.volume = Some(if t < 14.5 { 0.45 } else { 1.0 });
        }
        if t >= 18.0 && !self.napped {
            self.napped = true;
            let still = MouseSample { p: m.p, ..MouseSample::default() };
            (0..(38.4 * 60.0) as u32).for_each(|_| self.f.step(1.0 / 60.0, &still));
        }
        self.last = t;
        self.f.step(1.0 / FPS, &m);
        self.pointer = m.p;
        if (GRAB..DROP).contains(&t) {
            self.file.x += (p.x + 58.0 - self.file.x) * 0.35;
            self.file.y += (p.y - 30.0 - self.file.y) * 0.35;
        }
        if t >= 9.08 {
            // Off it goes.
            let v = self.note_speed.get_or_insert(P2::new(260.0, -330.0));
            v.y += 2300.0 / 60.0;
            self.note = P2::new(self.note.x + v.x / 60.0, self.note.y + v.y / 60.0);
            self.note_tilt -= 0.05;
        }

        // The camera hangs on a soft spring, with the slight drift of a hand.
        let (mut z, mut up, mut side) = (CAMERA[0].1, CAMERA[0].2, 0.0);
        for (a, b) in CAMERA.iter().zip(&CAMERA[1..]).filter(|(a, _)| t >= a.0) {
            let k = ease((t - a.0) / (b.0 - a.0));
            (z, up, side) = (mix(a.1, b.1, k), mix(a.2, b.2, k), mix(a.3, b.3, k));
        }
        self.zoom = z;
        let (hw, hh, w, dt) = (W / 2.0 / z, H / 2.0 / z, 6.5, 1.0 / FPS);
        let aim = P2::new(p.x + side + 6.0 * (t * 0.9).sin(), p.y - up + 5.0 * (t * 0.7 + 1.0).sin());
        self.cam_speed.x += (w * w * (aim.x - self.cam.x) - 2.0 * w * self.cam_speed.x) * dt;
        self.cam_speed.y += (w * w * (aim.y - self.cam.y) - 2.0 * w * self.cam_speed.y) * dt;
        self.cam.x = (self.cam.x + self.cam_speed.x * dt).max(hw).min(DW - hw);
        self.cam.y = (self.cam.y + self.cam_speed.y * dt).max(hh).min(DH - hh);
    }

    fn draw(&mut self, n: usize, to: &mut Pixmap) {
        let (t, z) = (n as f64 / FPS, self.zoom);
        let (x, y) = (W / 2.0 / z - self.cam.x, H / 2.0 / z - (DH - self.cam.y));
        let c = &mut Canvas::world(to.as_mut(), 1.0, 0.0, 0.0);
        c.apart(|c| {
            c.scale(z as f32, z as f32);
            c.shift(x as f32, y as f32);
            self.desktop(c, t);
            character(c, Place { x: x * z, y: y * z, k: z }, &self.f.anim, &self.cat, self.f.pos, self.f.size);
            if t < 17.6 {
                c.fill(&dot(self.pointer, 4.0), Ink::WHITE);
                c.fill(&dot(self.pointer, 2.8), grey(0.2, 1.0));
            }
        });
        Self::titles(c, t);
    }
}
