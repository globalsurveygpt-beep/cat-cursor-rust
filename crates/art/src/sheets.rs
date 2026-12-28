//! Sheets of many small pictures, to see at a glance whether everything still looks right.

use std::f32::consts::PI;

use cat_core::follower::{Follower, MouseSample};
use cat_core::library::Look;
use cat_core::maths::P2;
use cat_core::pose::{Act, Animator};
use cat_core::powers::{HeroFrame, Powers};
use cat_core::style::{Power, Style, builtins};
use cat_core::toys::Plaything;
use tiny_skia::Pixmap;

use crate::bits::{self, Bit};
use crate::canvas::{Canvas, Ink, Shape, blank};
use crate::effects::Extras;
use crate::still::{Shot, badge, head, live};
use crate::{spark, toys};

const W: u32 = 200;
const H: u32 = 184;

fn sheet(cols: u32, rows: u32, ground: &str) -> Pixmap {
    let mut out = blank(cols * W, rows * H);
    let all = Shape::rounded(0.0, 0.0, (cols * W) as f32, (rows * H) as f32, 0.0);
    Canvas::new(out.as_mut()).fill(&all, Ink::hex(ground));
    out
}
fn put(to: &mut Pixmap, p: &Pixmap, col: u32, row: u32) {
    let (w, h) = (W as f32, H as f32);
    Canvas::new(to.as_mut()).picture(p.as_ref(), col as f32 * w, row as f32 * h, w, h);
}

/// Every move, every direction, every character.
pub fn moves() -> Pixmap {
    let (b, mut out) = (builtins(), sheet(8, 14, "E8E8E8"));
    let acts: [(Act, [f32; 4]); 16] = [
        (Act::Idle, [0.0, 0.6, 1.2, 1.7]),
        (Act::Walk, [0.0, 0.15, 0.3, 0.45]),
        (Act::Run, [0.0, 0.1, 0.2, 0.3]),
        (Act::Sit, [0.0, 0.8, 1.6, 2.4]),
        (Act::Loading, [0.0, 0.4, 0.9, 1.3]),
        (Act::Sleep, [0.6, 1.5, 2.4, 3.3]),
        (Act::LeftPaw, [0.03, 0.12, 0.2, 0.4]),
        (Act::RightPaw, [0.03, 0.12, 0.2, 0.4]),
        (Act::BothPaws, [0.03, 0.12, 0.2, 0.4]),
        (Act::Fall, [0.2, 0.5, 1.4, 2.4]),
        (Act::Purr, [0.2, 0.7, 1.0, 1.5]),
        (Act::Stretch, [0.1, 0.3, 0.6, 1.0]),
        (Act::Meow, [0.08, 0.3, 0.6, 1.0]),
        (Act::Roll, [0.0, 0.3, 0.7, 1.0]),
        (Act::Drag, [0.0, 0.2, 0.4, 0.6]),
        (Act::Wake, [0.05, 0.3, 0.5, 0.8]),
    ];
    let shot = Shot { scale: W as f32 / 240.0, ..Shot::default() };
    let says = |s: &'static str| Extras { says: s, ..Extras::default() };
    for (n, (act, times)) in (0u32..).zip(acts) {
        for (k, t) in (0u32..).zip(times) {
            let p = Shot { act, t, extras: says("MEOW!"), ..shot }.take(&b[0]);
            put(&mut out, &p, n % 2 * 4 + k, n / 2);
        }
    }
    for k in 0..8u32 {
        for (n, s) in (0..).zip(&b[..2]) {
            let p = Shot { act: Act::Walk, t: 0.2, heading: k as f32 * PI / 4.0, ..shot }.take(s);
            put(&mut out, &p, k, 8 + n);
        }
        let i = k as usize;
        let act = [Act::Sit, Act::Sleep, Act::Meow, Act::Run][i % 4];
        let extras = Extras { bones: k == 7, ..says("ROAR!") };
        let p = Shot { act, t: if act == Act::Meow { 0.3 } else { 1.5 }, extras, ..shot }.take(&b[i + 2]);
        put(&mut out, &p, k, 13);
    }
    for (k, s) in (0u32..).zip(&b) {
        let act = if k < 8 { Act::Idle } else { Act::Sit };
        put(&mut out, &Shot { act, ..shot }.take(s), k % 8, 10 + k / 8);
    }
    out
}

/// Every toy, played with the real springs, a picture every 0.35 s.
pub fn play() -> Pixmap {
    let (b, mut out) = (builtins(), sheet(9, 8, "F4F4F2"));
    for (n, (toy, s)) in (0u32..).zip(Plaything::REAL.into_iter().zip([1, 0, 8, 4])) {
        let mut a = Animator::new(1);
        a.heading = if n % 2 == 0 { -2.35 } else { -0.8 };
        a.toys = toy;
        a.play(Act::Play, false);
        for k in 0..18 {
            (0..21).for_each(|_| a.step(1.0 / 60.0));
            let mut p = blank(W, H);
            live(&mut p.as_mut(), &a, &b[s], W as f32 / 240.0, (0.0, 0.0), &Extras::default());
            put(&mut out, &p, k % 9, n * 2 + k / 9);
        }
    }
    out
}

/// Every hero running, tapping and resting, on light and dark.
pub fn heroes() -> Pixmap {
    let list: Vec<Style> = builtins().into_iter().filter(|s| s.hero != Power::None).collect();
    let (k, h) = (0.9, 260.0f32);
    let mut out = blank(1560, 260 * list.len() as u32);
    for (n, s) in list.iter().enumerate() {
        for col in 0..3u8 {
            let (mut f, mut p) = (Follower::new(7), Powers::new(7));
            f.size = k;
            f.jump(if col == 1 { P2::new(230.0, 90.0) } else { P2::new(60.0, 90.0) });
            for i in 0..if col == 1 { 70u32 } else { 34 } {
                let t = f64::from(i);
                let mut m = MouseSample::at(60.0 + t * 12.5, 95.0 + 45.0 * (t * 0.12).sin());
                if col == 1 {
                    (m.p, m.left_clicks) = (P2::new(260.0, 90.0), u32::from(i == 60));
                }
                f.step(1.0 / 60.0, &m);
                p.step(1.0 / 60.0, s, &hero_frame(&f, s, k, false));
            }
            let mut cell = blank(520, 260);
            let ground = Ink::hex(if col < 2 { "F4F4F2" } else { "23252B" });
            Canvas::new(cell.as_mut()).fill(&Shape::rounded(0.0, 0.0, 520.0, h, 0.0), ground);
            spark::draw(&mut cell.as_mut(), &p.sparks(s, k), 1.0, 0.0, 0.0);
            let at = (120.0 - f.pos.x as f32 / k as f32, 58.0 - f.pos.y as f32 / k as f32);
            live(&mut cell.as_mut(), &f.anim, s, k as f32, at, &Extras::default());
            let mut c = Canvas::new(out.as_mut());
            c.picture(cell.as_ref(), f32::from(col) * 520.0, n as f32 * h, 520.0, h);
        }
    }
    out
}
/// What the powers need to know about a hero that follows the mouse.
pub fn hero_frame(f: &Follower, s: &Style, k: f64, quiet: bool) -> HeroFrame {
    let (sn, cs) = f64::from(f.anim.heading).sin_cos();
    let power = if s.animal == cat_core::style::Animal::Picture { Power::None } else { s.hero };
    let paw = P2::new(f.pos.x + cs * 33.0 * k, f.pos.y + sn * 33.0 * 0.42 * k);
    HeroFrame { power, feet: f.pos, k, act: f.anim.act, cue: f.cue, paw, drift: P2::default(), quiet }
}

/// The small drawings of the settings, in both designs.
pub fn drawings() -> Pixmap {
    use Bit::*;
    const K: f32 = 2.0;
    let (b, mut out) = (builtins(), sheet(6, 5, "FBF1E6"));
    let mut c = Canvas::new(out.as_mut());
    c.scale(K, K);
    let all = [Coat, EyeSize, PupilSize, Body, Head, Ears, Tail, Fluff, Bit::Extras, Edge, Size, Opacity, Volume];
    for (i, part) in all.into_iter().enumerate() {
        for (n, f) in [0.0, 0.5, 1.0].into_iter().enumerate() {
            c.apart(|c| {
                c.shift(8.0 + i as f32 * 44.0, 8.0 + n as f32 * 44.0);
                bits::bit(c, part, 40.0, f, &b[i % 12]);
            });
        }
    }
    for (n, look) in [Look::Yarn, Look::Parts].into_iter().enumerate() {
        for (i, f) in [0.0, 0.35, 1.0].into_iter().enumerate() {
            c.apart(|c| {
                c.shift(8.0 + n as f32 * 300.0, 145.0 + i as f32 * 42.0);
                let s = bits::Slider { f, wave: i as f32 * 0.4, look, part: Bit::Ears, style: &b[1] };
                bits::slider(c, (220.0, 40.0), &s);
                c.shift(226.0, 5.0);
                bits::switch(c, i > 0, i as f32 / 2.0, look, &b[1]);
            });
        }
        for (i, hex) in ["F08A2C", "FFFFFF", "050505"].into_iter().enumerate() {
            c.apart(|c| {
                c.shift(8.0 + n as f32 * 300.0 + i as f32 * 30.0, 280.0);
                bits::paint(c, hex, i == 1, look);
            });
        }
        c.apart(|c| {
            c.shift(110.0 + n as f32 * 300.0, 280.0);
            bits::wheel(c, "3E86D0");
            c.shift(34.0, -4.0);
            bits::bubble(c, 90.0, 46.0, Ink::WHITE);
        });
        for (i, s) in [0, 7, 11].into_iter().enumerate() {
            let (b72, h32) = (badge(&b[s], 72, look), head(&b[s], 32));
            c.picture(b72.as_ref(), 8.0 + n as f32 * 300.0 + i as f32 * 70.0, 330.0, 36.0, 36.0);
            c.picture(h32.as_ref(), 48.0 + n as f32 * 300.0 + i as f32 * 70.0, 334.0, 16.0, 16.0);
        }
        for (i, toy) in Plaything::ALL.iter().enumerate() {
            let p = toys::picture(*toy, 92, look);
            c.picture(p.as_ref(), 8.0 + n as f32 * 300.0 + i as f32 * 48.0, 380.0, 46.0, 46.0);
        }
        let y = toys::yarn(128, 0.6, look);
        c.picture(y.as_ref(), 220.0 + n as f32 * 300.0, 318.0, 64.0, 64.0);
    }
    out
}
