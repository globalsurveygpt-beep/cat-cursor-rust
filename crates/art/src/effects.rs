//! Hand-drawn extras around the character: speech bubble, Zzz, hearts, stars, tap marks. Canvas units, y up.

use cat_core::library::Look;
use cat_core::pose::{Act, Animator};
use cat_core::rig::{CANVAS, RigFrame};
use cat_core::style::Style;

use crate::canvas::{Canvas, Ink, Shape};
use crate::{text, toys};

/// What the extras need to know besides the cat itself.
#[derive(Clone, Copy, Debug)]
pub struct Extras<'a> {
    /// What it shouts, and in which language: Chinese and Japanese share characters but not shapes.
    pub says: &'a str,
    pub code: &'a str,
    pub look: Look,
    pub bones: bool,
}

impl Default for Extras<'_> {
    fn default() -> Self {
        Self { says: "", code: "en", look: Look::Yarn, bones: false }
    }
}

/// Whether there is anything to draw.
pub fn active(a: &Animator) -> bool {
    a.toy_show > 0.02 || a.act.is_tap() || matches!(a.act, Act::Sleep | Act::Meow | Act::Purr | Act::Fall)
}
/// A toy on the far side goes behind the cat.
pub fn behind(a: &Animator) -> bool {
    a.act == Act::Play && a.heading.sin() > 0.1
}

pub fn draw(c: &mut Canvas<'_>, a: &Animator, f: &RigFrame, s: &Style, x: &Extras<'_>) {
    let (t, head, top, accent) = (a.t, f.head, f.ear_top.y, Ink::hex(&s.accent));
    if a.toy_show > 0.02 {
        toys::draw(c, a, x.look);
    }
    match a.act {
        Act::LeftPaw | Act::RightPaw | Act::BothPaws => tap_marks(c, a, f),
        Act::Sleep if t > 1.2 => {
            for i in 0..3 {
                let k = ((t - 1.2) / 2.7 + i as f32 / 3.0) % 1.0;
                let at = (head.x + 12.0 + 17.0 * k + (k * 7.0).sin() * 2.0, top + 2.0 + 36.0 * k);
                let ink = Ink::grey(0.15, (k * 6.0).min(1.0) * (1.0 - k));
                text::draw(c, "Z", "en", at, 9.0 + 9.0 * k, ink, true, 0.15);
            }
        }
        Act::Meow => bubble(c, a, f, x),
        Act::Purr => {
            for i in 0..4u8 {
                let k = t / 1.5 - f32::from(i) * 0.16;
                if k <= 0.0 || k >= 1.0 {
                    continue;
                }
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let x = head.x + side * (17.0 + f32::from(i) * 4.0) + (k * 8.0).sin() * 2.0;
                let heart = heart(x, top - 8.0 + 34.0 * k, 5.5 + f32::from(i % 3) * 1.6);
                edged(c, &heart, accent.fade(1.0 - k * k), Ink::PAPER.fade(1.0 - k * k));
            }
            let v = (t * 45.0).sin();
            for side in [-1.0, 1.0] {
                for (far, al) in [(46.0, 0.75), (51.0, 0.35)] {
                    let x = 120.0 + side * (far + v);
                    let hum = Shape::bow((x, 82.0), (x + side * 5.0, 93.0), (x, 104.0));
                    c.line(&hum, Ink::grey(0.45, al), 1.6);
                }
            }
        }
        Act::Fall if t > 0.8 => {
            let fade = ((t - 0.8) * 5.0).min(1.0) * ((2.6 - t) * 4.0).clamp(0.0, 1.0);
            for i in 0..5u8 {
                let q = f32::from(i) / 5.0 * std::f32::consts::TAU + t * 4.0;
                let star = star(head.x + q.cos() * 23.0, head.y + 27.0 + q.sin() * 7.0, 4.2 - q.sin());
                edged(c, &star, accent.fade(fade), Ink::PAPER.fade(fade));
            }
        }
        _ => {}
    }
    if x.bones {
        bones(c, f);
    }
}

fn tap_marks(c: &mut Canvas<'_>, a: &Animator, f: &RigFrame) {
    let k = (a.t - 0.09) / 0.3;
    if k <= 0.0 || k >= 1.0 {
        return;
    }
    let way = (a.heading.sin() * 0.42).atan2(a.heading.cos());
    for i in -2i8..=2 {
        let (sn, cs) = (way + f32::from(i) * 0.5).sin_cos();
        let from = 9.0 + 7.0 * k;
        let to = from + 7.0 * (1.0 - k * 0.6);
        let mark = Shape::lines(&[from, to].map(|r| (f.paw.x + cs * r, f.paw.y + sn * 0.75 * r)));
        c.line(&mark, Ink::PAPER.fade(0.8 * (1.0 - k)), 4.1);
        c.line(&mark, Ink::grey(0.1, 1.0 - k), 1.7);
    }
}

fn bubble(c: &mut Canvas<'_>, a: &Animator, f: &RigFrame, x: &Extras<'_>) {
    let (t, pop, out) = (a.t, (a.t / 0.13).min(1.0), ((a.t - 0.88) / 0.22).max(0.0));
    let size = (0.62 + 0.5 * a.loudness) * if pop < 1.0 { pop * 1.12 } else { 1.0 } * (1.0 - out * 0.35);
    if size <= 0.05 || out >= 1.0 {
        return;
    }
    let left = if a.heading.cos() > 0.2 { 1.0 } else { -1.0 };
    let w = (text::width(x.says, x.code, 23.0) + 28.0).max(60.0);
    let half = w / 2.0 * size;
    let at = (
        (f.head.x + left * 26.0).max(half + 4.0).min(CANVAS.x - half - 4.0),
        (f.ear_top.y + 24.0).min(CANVAS.y - 21.0),
    );
    c.apart(|c| {
        c.fade(1.0 - out);
        c.shift(at.0, at.1);
        c.scale(size, size);
        for (dx, dy, r) in [(-left * 14.0, -24.0, 4.2), (-left * 18.0, -32.0, 2.6)] {
            oval(c, dx, dy, r, r * 0.85, 2.0);
        }
        c.turn((t * 18.0).sin() * 0.02 + 0.02);
        oval(c, 0.0, 0.0, w / 2.0, 17.0, 3.0);
        c.line(&Shape::oval(1.1, -0.8, w / 2.0 + 0.6, 16.0), Ink::grey(0.04, 1.0), 1.65);
        text::draw(c, x.says, x.code, (0.0, 0.0), 23.0, Ink::grey(0.04, 1.0), false, 0.03);
    });
}
fn oval(c: &mut Canvas<'_>, x: f32, y: f32, rx: f32, ry: f32, w: f32) {
    let o = Shape::oval(x, y, rx, ry);
    c.fill(&o, Ink::WHITE);
    c.line(&o, Ink::grey(0.04, 1.0), w);
}

fn bones(c: &mut Canvas<'_>, f: &RigFrame) {
    let colours = ["E8536B", "4FB3E0", "E8536B", "4FB3E0", "9A6BE8", "E5B437", "62D08C", "62D08C"];
    for (bone, colour) in f.bones.iter().zip(colours.iter().cycle()) {
        let (ink, points) = (Ink::hex(colour), bone.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>());
        c.line(&Shape::lines(&points), ink, 1.3);
        for (x, y) in points {
            c.fill(&Shape::circle(x, y, 1.5), Ink::WHITE);
            c.line(&Shape::circle(x, y, 1.5), ink, 0.7);
        }
    }
}

fn edged(c: &mut Canvas<'_>, s: &Shape, ink: Ink, halo: Ink) {
    c.line(s, halo, 2.4);
    c.fill(s, ink);
}
fn heart(x: f32, y: f32, r: f32) -> Shape {
    let q = |a: f32, b: f32| (x + a * r, y + b * r);
    let (low, dip) = (q(0.0, -0.9), q(0.0, 0.5));
    Shape::new(|p| {
        p.move_to(low.0, low.1);
        for (a, b, c) in [(q(-1.5, 0.1), q(-0.8, 1.25), dip), (q(0.8, 1.25), q(1.5, 0.1), low)] {
            p.cubic_to(a.0, a.1, b.0, b.1, c.0, c.1);
        }
        p.close();
    })
}
fn star(x: f32, y: f32, r: f32) -> Shape {
    let points: Vec<_> = (0..10u8)
        .map(|i| {
            let (s, c) = (f32::from(i) / 10.0 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2).sin_cos();
            let k = if i % 2 == 0 { r } else { r * 0.48 };
            (x + c * k, y + s * k)
        })
        .collect();
    Shape::poly(&points)
}
