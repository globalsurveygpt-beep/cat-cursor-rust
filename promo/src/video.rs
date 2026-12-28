//! The first video, which shows everything the cat does, and two large pictures.

use std::path::Path;
use std::sync::Arc;

use cat_art::canvas::{Canvas, Ink, shrunk};
use cat_art::{Pixmap, still};
use cat_core::follower::{Follower, MouseSample};
use cat_core::lang::Platform;
use cat_core::library::Look;
use cat_core::maths::P2;
use cat_core::pose::{Act, Animator};
use cat_core::style::builtins;

use crate::film::{FPS, Film};
use crate::paint::*;
use crate::words::{Font, write};

pub const END: f64 = 36.0;
const INK: &str = "141414";
const PAPER: &str = "E8E8E8";
const GOLD: &str = "E5B437";

fn text(c: &mut Canvas<'_>, s: &str, x: f64, y: f64, size: f64, font: Font, ink: Ink) {
    write(c, s, at(x, y), size as f32, font, ink, 0.5);
}
fn whole(c: &mut Canvas<'_>, w: f64, h: f64, ink: Ink) {
    c.fill(&area(0.0, 0.0, w, h, 0.0), ink);
}

/// Every character, or every move.
pub fn poster(moves: bool) -> Pixmap {
    const MOVES: [(Act, f32, &str, f32); 10] = [
        (Act::Walk, 0.3, "Move", -2.3),
        (Act::LeftPaw, 0.13, "Click", -2.3),
        (Act::RightPaw, 0.04, "Right click", -2.3),
        (Act::Drag, 0.2, "Drag", -2.3),
        (Act::Roll, 1.05, "Scroll", -2.2),
        (Act::Purr, 0.35, "Shake gently", -2.5),
        (Act::Meow, 0.4, "Volume", -2.3),
        (Act::Fall, 1.4, "Shake hard", -2.75),
        (Act::Loading, 0.9, "Open an app", -2.2),
        (Act::Sleep, 3.3, "Leave it alone", -2.2),
    ];
    let mut out = cat_art::canvas::blank(2400, 1350);
    let c = &mut Canvas::world(out.as_mut(), 1.0, 0.0, 0.0);
    whole(c, 2400.0, 1350.0, Ink::hex(PAPER));
    let title = if moves { "It reacts to what you do" } else { "Your cursor, but alive" };
    text(c, title, 1200.0, 1230.0, 96.0, Font::RoundHeavy, Ink::hex(INK));
    let (cols, all) = (if moves { 5 } else { 6 }, builtins());
    for i in 0..cols * 2 {
        let mut a = Animator::new(i as u64);
        a.gait = 1.6;
        let (x, y) = (2400.0 / cols as f64 * ((i % cols) as f64 + 0.5), if i < cols { 720.0 } else { 190.0 });
        let (act, t, heading) = if moves {
            (MOVES[i].0, MOVES[i].1, MOVES[i].3)
        } else {
            let heading = if i % 2 == 0 { -2.2 } else { -0.95 };
            ([Act::Idle, Act::Walk, Act::Sit][i % 3], 0.3 + (i % 4) as f32 * 0.1, heading)
        };
        a.heading = heading;
        a.play(act, false);
        a.seek(t);
        let s = if moves { style("midnight") } else { all[i].clone() };
        let place = Place { x: 0.0, y: 0.0, k: 1.0 };
        character(c, place, &a, &s, P2::new(x, y), if moves { 3.0 } else { 3.1 });
        let name = if moves { MOVES[i].2 } else { &s.name };
        text(c, name, x, y - 95.0, 38.0, Font::RoundBold, Ink::hex(INK));
    }
    out
}

/// time, x, y on a square of 1080, y up
const PATH: [(f64, f64, f64); 14] = [
    (0.0, 330.0, 430.0),
    (0.35, 330.0, 430.0),
    (1.2, 800.0, 470.0),
    (1.7, 800.0, 470.0),
    (2.4, 420.0, 560.0),
    (3.2, 420.0, 560.0),
    (3.8, 285.0, 350.0),
    (4.7, 285.0, 350.0),
    (5.7, 760.0, 430.0),
    (6.1, 760.0, 430.0),
    (6.6, 520.0, 330.0),
    (8.3, 520.0, 330.0),
    (8.7, 500.0, 285.0),
    (17.6, 500.0, 285.0),
];
const LOOKS: [(f64, &str, Act); 12] = [
    (0.0, "midnight", Act::Idle),
    (21.0, "midnight", Act::Walk),
    (21.7, "marmalade", Act::Run),
    (22.2, "tuxedo", Act::Walk),
    (22.7, "calico", Act::Run),
    (23.2, "siamese", Act::Walk),
    (23.7, "bear", Act::Walk),
    (24.2, "puppy", Act::Run),
    (24.7, "bunny", Act::Run),
    (25.35, "bunny", Act::Meow),
    (26.0, "fox", Act::Run),
    (26.65, "fox", Act::Meow),
];
const CAPTIONS: [(f64, f64, &str); 12] = [
    (-1.0, 3.1, "My cursor is a cat now"),
    (3.3, 4.6, "Click. It taps."),
    (4.7, 6.1, "Drag. It pulls."),
    (6.3, 8.2, "Scroll. It rolls."),
    (8.5, 10.2, "Turn up the volume."),
    (10.4, 13.6, "Pet it. It purrs."),
    (13.8, 15.1, "Shake it too hard…"),
    (15.2, 17.4, "…and it gets dizzy."),
    (17.7, 20.9, "Leave it alone. It naps."),
    (21.1, 27.2, "Not a cat person?"),
    (27.4, 29.9, "12 characters inside"),
    (30.1, 33.2, "Or make your own"),
];
const CLICKS: [f64; 2] = [4.1, 4.75];
const VOLUMES: [f64; 2] = [8.9, 9.7];

fn pointer(t: f64) -> P2 {
    let mut p = P2::new(PATH[0].1, PATH[0].2);
    for (a, b) in PATH.iter().zip(&PATH[1..]).filter(|(a, _)| t >= a.0) {
        let k = ease((t - a.0) / (b.0 - a.0));
        p = P2::new(mix(a.1, b.1, k), mix(a.2, b.2, k));
    }
    let turns = |from: f64, a_second: f64| ((t - from) * std::f64::consts::TAU * a_second).sin();
    if t > 10.4 && t < 11.9 {
        p.x += 42.0 * turns(10.4, 3.0);
    }
    if t > 13.9 && t < 15.3 {
        p.x += 200.0 * turns(13.9, 4.0);
    }
    p
}

#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub w: f64,
    pub h: f64,
    /// 2 is twice as sharp.
    pub scale: f64,
    /// Keeps everything clear of the buttons and the title that YouTube Shorts puts on top.
    pub shorts: bool,
}

pub struct Video {
    cut: Cut,
    /// Pictures of the settings.
    shots: Arc<Vec<Pixmap>>,
    icon: Pixmap,
    f: Follower,
    model: Animator,
    look: usize,
    crew: Vec<Animator>,
    mouse: MouseSample,
    file: P2,
    scrolled: f64,
    napped: bool,
    last: f64,
}

/// ui1.png to ui4.png, not larger than they will be seen.
pub fn shots(folder: &Path, cut: Cut) -> Arc<Vec<Pixmap>> {
    let open = |i: u32| {
        let file = folder.join(format!("ui{i}.png"));
        let p = Pixmap::load_png(&file).map_err(|e| {
            format!("{}: {e}. `cargo run --release -p cat-ui --example window -- <folder>` makes them", file.display())
        });
        let p = p.unwrap_or_else(|e| panic!("{e}"));
        let w = (1030.0 * cut.scale) as u32;
        shrunk(p.as_ref(), w, w * p.height() / p.width())
    };
    Arc::new((1..=4).map(open).collect())
}

impl Video {
    pub fn new(cut: Cut, shots: Arc<Vec<Pixmap>>) -> Self {
        let mut f = Follower::new(1);
        f.size = 2.7;
        f.jump(P2::new(420.0, 470.0));
        let crew = (0..12).map(|i| {
            let mut a = Animator::new(i as u64);
            a.heading = [-2.3, -0.85][i % 2];
            a.play([Act::Walk, Act::Idle, Act::Run, Act::Walk][i % 4], false);
            a.gait = [1.6, 1.4, 2.5, 1.5][i % 4];
            a.phase = i as f32 * 0.17;
            a
        });
        Self {
            icon: still::app_icon(&style("midnight"), 512, Look::Yarn, Platform::Mac),
            crew: crew.collect(),
            cut,
            shots,
            f,
            model: Animator::new(2),
            look: 0,
            mouse: MouseSample::default(),
            file: P2::new(285.0, 330.0),
            scrolled: 0.0,
            napped: false,
            last: -1.0,
        }
    }

    /// A page being read.
    fn page(&self, c: &mut Canvas<'_>, k: f64) {
        let (x, y, w, h) = (250.0, 130.0 - 60.0 * (1.0 - k), 580.0, 600.0);
        let page = area(x, y, w, h, 22.0);
        c.shadowed(30.0, 12.0, Ink::BLACK.fade(0.25), |c| c.fill(&page, Ink::WHITE));
        c.inside(&page, |c| {
            for i in 0..30 {
                let y = y + h - 90.0 - f64::from(i) * 52.0 + self.scrolled;
                if i % 6 == 0 {
                    c.fill(&area(300.0, y, 260.0, 24.0, 12.0), grey(0.55, 1.0));
                } else {
                    c.fill(&area(300.0, y, 480.0 - f64::from((i * 37) % 120), 14.0, 7.0), grey(0.86, 1.0));
                }
            }
            c.fill(&area(x, y + h - 52.0, w, 52.0, 0.0), Ink::hex("F3F3F1"));
            for (i, h2) in ["EC6A5E", "F4BF4F", "61C554"].into_iter().enumerate() {
                c.fill(&dot(P2::new(x + 31.5 + i as f64 * 30.0, y + h - 26.5), 9.5), Ink::hex(h2));
            }
        });
    }

    /// The cat and everything it meets, until 27.4.
    fn play(&self, c: &mut Canvas<'_>, place: Place, t: f64) {
        let closer = |a: f64, long: f64, b: f64| 0.35 * ease((t - a) / long) * (1.0 - ease((t - b) / 0.5));
        let zoom = 1.0 + closer(8.4, 0.8, 13.3) + closer(17.6, 1.5, 20.8);
        let near = |p: P2| P2::new(540.0 + (p.x - 540.0) * zoom, 270.0 + (p.y - 270.0) * zoom);
        let shown = ease((t - 2.9) / 0.3) * (1.0 - ease((t - 6.05) / 0.25));
        if shown > 0.01 {
            c.layer(shown as f32, |c| treats(c, self.file, t > 4.1));
        }
        let page = ease((t - 6.1) / 0.3) * (1.0 - ease((t - 8.15) / 0.25));
        if page > 0.01 {
            c.layer(page as f32, |c| self.page(c, page));
        }
        if t > 8.7 && t < 10.6 {
            // How loud it is.
            let v = 0.25 + 0.2 * ease((t - 8.85) / 0.25) + 0.55 * ease((t - 9.65) / 0.25);
            c.layer((ease((t - 8.7) / 0.15) * (1.0 - ease((t - 10.4) / 0.2))) as f32, |c| {
                let bar = area(90.0, 220.0, 54.0, 380.0, 27.0);
                c.shadowed(14.0, 5.6, Ink::BLACK.fade(0.25), |c| c.fill(&bar, Ink::WHITE));
                c.inside(&bar, |c| c.fill(&area(90.0, 220.0, 54.0, 380.0 * v, 0.0), Ink::hex(GOLD)));
            });
        }
        let look = LOOKS.iter().rfind(|l| t >= l.0).unwrap_or(&LOOKS[0]);
        let (age, s, new) = (t - look.0, style(look.1), t > 21.6 && look.2 != Act::Meow);
        if new && age < 0.35 {
            for i in 0..10 {
                let (g, far) = (f64::from(i) / 10.0 * std::f64::consts::TAU, 170.0 + 380.0 * age);
                let p = P2::new(540.0 + g.cos() * far, 395.0 + g.sin() * far * 0.8);
                c.fill(&dot(p, 13.0 * (1.0 - age / 0.35)), Ink::hex(&s.fur));
            }
        }
        if t >= 21.0 {
            let pop = if new { 1.0 + 0.16 * (-age * 9.0).exp() * (age * 22.0).cos() } else { 1.0 };
            character(c, place, &self.model, &s, P2::new(540.0, 255.0), 3.7 * pop);
        } else {
            character(c, place, &self.f.anim, &s, near(self.f.pos), self.f.size * zoom);
            let d = near(self.mouse.p);
            c.fill(&dot(d, 10.0), Ink::WHITE);
            c.fill(&dot(d, 7.0), grey(0.25, 1.0));
        }
        if t > 21.7 {
            text(c, &s.name, 540.0, 105.0, 60.0, Font::RoundBold, grey(0.35, 1.0));
        }
    }
    fn end(&self, c: &mut Canvas<'_>, t: f64) {
        let grown = 1.0 + 0.12 * (-(t - 33.4) * 6.0).exp() * ((t - 33.4) * 14.0).cos();
        let z = 380.0 * ease((t - 33.3) / 0.35) * grown;
        if z > 1.0 {
            c.picture(self.icon.as_ref(), (540.0 - z / 2.0) as f32, (690.0 - z / 2.0) as f32, z as f32, z as f32);
        }
        c.apart(|c| {
            c.fade(ease((t - 33.6) / 0.3) as f32);
            text(c, "Cat Cursor", 540.0, 400.0, 120.0, Font::RoundHeavy, Ink::hex(INK));
            text(c, "Free for Mac", 540.0, 300.0, 54.0, Font::RoundBold, grey(0.35, 1.0));
        });
        c.apart(|c| {
            c.fade(ease((t - 33.9) / 0.3) as f32);
            c.fill(&area(135.0, 145.0, 810.0, 84.0, 42.0), Ink::hex(GOLD));
            text(c, "github.com/brocketdesign/cat-cursor", 540.0, 187.0, 39.0, Font::RoundBold, Ink::hex(INK));
        });
    }
}

/// A file that can be dragged.
fn treats(c: &mut Canvas<'_>, p: P2, on: bool) {
    if on {
        c.fill(&area(p.x - 66.0, p.y - 66.0, 132.0, 142.0, 16.0), Ink::BLACK.fade(0.1));
    }
    let sheet = area(p.x - 44.0, p.y - 56.0, 88.0, 114.0, 9.0);
    c.shadowed(10.0, 4.0, Ink::BLACK.fade(0.25), |c| c.fill(&sheet, Ink::WHITE));
    for i in 0..5 {
        let (y, w) = (p.y + 30.0 - f64::from(i) * 14.0, if i == 4 { 34.0 } else { 56.0 });
        c.fill(&area(p.x - 28.0, y, w, 5.0, 2.5), grey(0.78, 1.0));
    }
    if on {
        c.fill(&area(p.x - 78.0, p.y - 112.0, 156.0, 36.0, 9.0), Ink::hex("0A64DC"));
    }
    text(c, "treats.txt", p.x, p.y - 94.0, 25.0, Font::RoundSemi, if on { Ink::WHITE } else { Ink::hex(INK) });
}

impl Film for Video {
    fn size(&self) -> (u32, u32) {
        ((self.cut.w * self.cut.scale) as u32, (self.cut.h * self.cut.scale) as u32)
    }

    fn step(&mut self, n: usize) {
        let t = n as f64 / FPS;
        let now = |times: &[f64]| times.iter().any(|at| self.last < *at && t >= *at);
        let mut m = MouseSample { p: pointer(t), left_clicks: u32::from(now(&CLICKS)), ..MouseSample::default() };
        m.left = (4.1..4.22).contains(&t) || (4.75..5.8).contains(&t);
        if t > 6.7 && t < 7.9 {
            m.scroll = 5.0;
            self.scrolled += 7.0;
        }
        if now(&VOLUMES) {
            m.volume = Some(if t < 9.5 { 0.45 } else { 1.0 });
        }
        if t >= 17.6 && !self.napped {
            // Nobody wants to wait until it is tired.
            self.napped = true;
            let still = MouseSample { p: m.p, ..MouseSample::default() };
            (0..(38.6 * 60.0) as u32).for_each(|_| self.f.step(1.0 / 60.0, &still));
        }
        self.last = t;
        self.f.step(1.0 / FPS, &m);
        if (4.75..5.8).contains(&t) {
            self.file = P2::new(m.p.x, m.p.y - 20.0);
        }
        if t > 27.0 {
            self.crew.iter_mut().for_each(|a| a.step(1.0 / 60.0));
        }
        if t >= 21.0 {
            let i = LOOKS.iter().rposition(|l| t >= l.0).unwrap_or(0);
            if i != self.look {
                self.look = i;
                let (_, id, act) = LOOKS[i];
                self.model.heading = if id == "fox" || i % 2 == 0 { -0.95 } else { -2.2 };
                self.model.gait = if act == Act::Run { 2.5 } else { 1.7 };
                self.model.play(act, true);
            }
            self.model.step(1.0 / 60.0);
        }
        self.mouse = m;
    }

    fn draw(&mut self, n: usize, to: &mut Pixmap) {
        let (t, cut) = (n as f64 / FPS, self.cut);
        let stage = (cut.h - 1080.0) / 2.0 + if cut.shorts { 110.0 } else { 0.0 };
        let c = &mut Canvas::world(to.as_mut(), cut.scale as f32, 0.0, 0.0);
        whole(c, cut.w, cut.h, Ink::hex(PAPER));
        c.shift(0.0, stage as f32);
        let place = Place { x: 0.0, y: stage * cut.scale, k: cut.scale };
        if t < 27.4 {
            self.play(c, place, t);
        } else if t < 30.0 {
            for (i, (a, s)) in self.crew.iter().zip(builtins()).enumerate() {
                let (k, x, y) = (ease((t - 27.4 - i as f64 * 0.05) / 0.3), i as f64, i as f64);
                let spot = if cut.shorts {
                    P2::new(175.0 + x % 3.0 * 290.0, 745.0 - (y / 3.0).floor() * 240.0)
                } else {
                    P2::new(135.0 + x % 4.0 * 270.0, 620.0 - (y / 4.0).floor() * 255.0)
                };
                if k > 0.02 {
                    character(c, place, a, &s, spot, if cut.shorts { 1.85 } else { 1.75 } * k);
                }
            }
        } else if t < 33.3 {
            let shot = &self.shots[(((t - 30.0) / 0.82) as usize).min(self.shots.len() - 1)];
            let (w, more, x, y) = if cut.shorts { (850.0, 30.0, 485.0, 560.0) } else { (980.0, 50.0, 540.0, 445.0) };
            let w = w + more * (t - 30.0) / 3.3;
            let h = w * f64::from(shot.height()) / f64::from(shot.width());
            let y = y - h / 2.0 - 700.0 * (1.0 - ease((t - 30.0) / 0.4));
            c.shadowed(50.0, 16.0, Ink::BLACK.fade(0.3), |c| {
                c.picture(shot.as_ref(), (x - w / 2.0) as f32, y as f32, w as f32, h as f32);
            });
        } else {
            self.end(c, t);
        }
        for (a, b, s) in CAPTIONS.into_iter().filter(|(a, b, _)| t >= *a && t < b + 0.2) {
            let k = ease((t - a) / 0.22) * (1.0 - ease((t - b) / 0.2));
            let y = if cut.h > cut.w { 1080.0 } else { 950.0 } - 24.0 * (1.0 - k);
            c.apart(|c| {
                c.fade(k as f32);
                text(c, s, 540.0, y, 84.0, Font::RoundHeavy, Ink::hex(INK));
            });
        }
    }
}
