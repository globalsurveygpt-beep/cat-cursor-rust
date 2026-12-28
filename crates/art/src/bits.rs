//! The small drawings of the settings: sliders, switches, tabs. Pixels, y down.

use cat_core::library::Look;
use cat_core::style::Style;
use tiny_skia::LineCap;

use crate::canvas::{Canvas, Ink, Shape};

/// The handles of the "cat parts" sliders, and the tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bit {
    Coat,
    EyeSize,
    PupilSize,
    Body,
    Head,
    Ears,
    Tail,
    Fluff,
    Extras,
    Edge,
    Size,
    Opacity,
    Volume,
}

const SHADE: Ink = Ink { rgb: [0; 3], a: 0.2 };

fn rimmed(c: &mut Canvas<'_>, s: &Shape, ink: Ink, width: f32) {
    c.fill(s, ink);
    c.line(s, SHADE, width);
}

/// Draws one in a square. `f` is how far its slider is, from 0 to 1.
pub fn bit(c: &mut Canvas<'_>, bit: Bit, side: f32, f: f32, s: &Style) {
    let (fur, two, dark) = (Ink::hex(&s.fur), Ink::hex(&s.fur2), Ink::hex(&s.pupil));
    c.apart(|c| {
        c.scale(side / 52.0, side / 52.0);
        match bit {
            Bit::EyeSize => {
                let r = 8.0 + 13.0 * f;
                rimmed(c, &Shape::circle(26.0, 26.0, r), Ink::hex(&s.eye), 1.5);
                c.fill(&Shape::circle(26.0, 26.0, r * 0.6), dark);
                c.fill(&Shape::circle(28.0 + 3.0 * f, 23.0 - 3.0 * f, 2.0 + 2.0 * f), Ink::WHITE);
            }
            Bit::PupilSize => {
                rimmed(c, &Shape::circle(26.0, 26.0, 20.0), Ink::hex(&s.eye), 1.5);
                c.fill(&Shape::oval(26.0, 26.0, 3.0 + 13.0 * f, 16.0), dark);
                c.fill(&Shape::circle(31.0, 19.0, 3.5), Ink::WHITE);
            }
            Bit::Body => {
                for x in [20.0 - 6.0 * f, 32.0 + 6.0 * f] {
                    rimmed(c, &Shape::circle(x, 39.0, 4.5), two, 1.0);
                }
                rimmed(c, &Shape::rounded(16.0 - 10.0 * f, 13.0, 20.0 + 20.0 * f, 26.0, 13.0), fur, 1.0);
            }
            Bit::Head => face(c, 26.0, 29.0, 0.62 + 0.5 * f, s),
            Bit::Ears => {
                let t = 30.0 - 25.0 * f;
                for x in [14.0, 38.0] {
                    let ear = Shape::poly(&[(x - 9.0, 42.0), (x, t), (x + 9.0, 42.0)]);
                    c.line(&ear, SHADE, 6.0);
                    c.line(&ear, fur, 4.0);
                    c.fill(&ear, fur);
                    c.fill(&Shape::poly(&[(x - 4.0, 40.0), (x, t + 10.0), (x + 4.0, 40.0)]), Ink::hex(&s.inner));
                }
            }
            Bit::Tail => {
                let up = (18.0 + 18.0 * f, 34.0 - 26.0 * f);
                let tail = Shape::curve((10.0, 42.0), (14.0 + 22.0 * f, 46.0), (22.0 + 22.0 * f, 40.0 - 10.0 * f), up);
                c.line(&tail, SHADE, 9.5);
                c.line(&tail, fur, 8.0);
            }
            Bit::Fluff => {
                let tail = Shape::curve((13.0, 40.0), (32.0, 43.0), (39.0, 30.0), (32.0, 15.0));
                c.line(&tail, SHADE, 6.5 + 17.0 * f);
                c.line(&tail, fur, 5.0 + 17.0 * f);
                c.line(&Shape::lines(&[(33.0, 18.0), (32.0, 14.0)]), two, 3.0 + 14.0 * f);
            }
            Bit::Edge => {
                let ring = Shape::circle(26.0, 26.0, 13.0 + 4.0 * f);
                c.line(&ring, Ink::BLACK.fade(0.22), 2.5 + 8.0 * f);
                c.line(&ring, Ink::hex(&s.outline), 1.0 + 8.0 * f);
                c.fill(&Shape::circle(26.0, 26.0, 12.0), fur);
            }
            Bit::Size => paw(c, 0.45 + 0.6 * f, fur),
            Bit::Opacity => {
                c.fade(0.15 + 0.85 * f);
                paw(c, 0.95, fur);
            }
            Bit::Volume => {
                c.fill(&Shape::circle(14.0, 26.0, 4.0 + 3.0 * f), dark);
                for i in 0..3u8 {
                    let (x, h) = (23.0 + f32::from(i) * 7.0, 7.0 + f32::from(i) * 4.0);
                    let wave = Shape::bow((x, 26.0 - h), (x + 7.0, 26.0), (x, 26.0 + h));
                    c.line(&wave, dark.fade(if f > f32::from(i) * 0.33 { 1.0 } else { 0.15 }), 4.0);
                }
            }
            Bit::Coat => {
                let coat = Shape::rounded(8.0, 11.0, 36.0, 30.0, 12.0);
                rimmed(c, &coat, fur, 1.0);
                c.inside(&coat, |c| {
                    for x in [17.0, 26.0, 35.0] {
                        c.line(&Shape::bow((x + 3.0, 9.0), (x - 4.0, 20.0), (x + 1.0, 30.0)), two, 4.5);
                    }
                });
            }
            Bit::Extras => {
                let k = Ink::hex(&s.accessory_color);
                for x in [8.0, 44.0] {
                    let wing = Shape::poly(&[(26.0, 26.0), (x, 15.0), (x, 37.0)]);
                    c.line(&wing, SHADE, 6.0);
                    c.line(&wing, k, 4.0);
                    c.fill(&wing, k);
                }
                let knot = Shape::circle(26.0, 26.0, 6.0);
                c.fill(&knot, k);
                c.line(&knot, Ink::BLACK.fade(0.35), 1.5);
            }
        }
    });
}

fn paw(c: &mut Canvas<'_>, z: f32, fur: Ink) {
    c.shift(26.0, 27.0);
    c.scale(z, z);
    for (x, y, rx, ry) in [
        (0.0, 7.0, 13.0, 10.5),
        (-15.0, -4.0, 4.8, 6.5),
        (-5.5, -12.0, 4.8, 6.5),
        (5.5, -12.0, 4.8, 6.5),
        (15.0, -4.0, 4.8, 6.5),
    ] {
        rimmed(c, &Shape::oval(x, y, rx, ry), fur, 1.0);
    }
}

/// The face on the switches, about 36 units wide.
pub fn face(c: &mut Canvas<'_>, x: f32, y: f32, z: f32, s: &Style) {
    c.apart(|c| {
        c.shift(x, y);
        c.scale(z, z);
        let points = [(-17.0, -2.0), (-14.0, -23.0), (-3.0, -13.0), (3.0, -13.0), (14.0, -23.0), (17.0, -2.0)];
        let (ears, head, fur) = (Shape::poly(&points), Shape::oval(0.0, 0.0, 18.0, 15.0), Ink::hex(&s.fur));
        c.line(&ears, Ink::BLACK.fade(0.22), 5.0);
        c.line(&head, Ink::BLACK.fade(0.22), 2.4);
        c.line(&ears, fur, 3.0);
        c.fill(&ears, fur);
        c.fill(&head, fur);
        for m in [-7.5, 7.5] {
            c.fill(&Shape::circle(m, 0.0, 4.5), Ink::hex(&s.eye));
            c.fill(&Shape::circle(m, 0.0, 2.8), Ink::hex(&s.pupil));
        }
    });
}

/// A ball of yarn, turned by some radians.
pub fn ball(c: &mut Canvas<'_>, x: f32, y: f32, r: f32, ink: Ink, turn: f32) {
    c.apart(|c| {
        c.shift(x, y);
        c.turn(turn);
        c.scale(r / 21.0, r / 21.0);
        let o = Shape::circle(0.0, 0.0, 21.0);
        c.fill(&o, ink);
        c.line(&o, Ink::BLACK.fade(0.18), 1.0);
        c.inside(&o, |c| {
            for (a, b, d) in [((-6.0, 20.0), (-14.0, 2.0), (-2.0, -20.0)), ((5.0, 20.0), (-2.0, 2.0), (9.0, -18.0))] {
                c.line(&Shape::bow(a, b, d), Ink::BLACK.fade(0.22), 2.2);
            }
            for (a, b, d) in [
                ((-18.0, -8.0), (2.0, -18.0), (18.0, -4.0)),
                ((-20.0, 1.0), (2.0, -11.0), (21.0, 4.0)),
                ((-17.0, 10.0), (2.0, -2.0), (18.0, 11.0)),
            ] {
                c.line(&Shape::bow(a, b, d), Ink::WHITE.fade(0.55), 2.2);
            }
        });
    });
}

/// How much room a slider's handle needs on each side.
pub const fn reach(look: Look) -> f32 {
    match look {
        Look::Yarn => 18.0,
        Look::Parts => 20.0,
    }
}

/// A slider: a ball of yarn that rolls along and leaves a strand behind, or a part of the cat on a wedge.
#[derive(Clone, Copy, Debug)]
pub struct Slider<'a> {
    /// How far it is, from 0 to 1.
    pub f: f32,
    /// How far the strand wobbles, from -1 to 1.
    pub wave: f32,
    pub look: Look,
    pub part: Bit,
    pub style: &'a Style,
}

pub fn slider(c: &mut Canvas<'_>, (w, h): (f32, f32), s: &Slider<'_>) {
    let Slider { f, wave, look, part, style } = *s;
    let r = reach(look);
    let (x, mut y) = (r + f * (w - 2.0 * r).max(1.0), h / 2.0);
    match look {
        Look::Yarn => {
            y += 7.0;
            let rest = Shape::lines(&[(x, y), (w - 4.0, y)]);
            // Dashes of no length at all are left out, so these are very short.
            c.dashes(&rest, Ink::hex("D9C6B1"), 3.0, LineCap::Round, (0.1, 9.0));
            let n = (x / 20.0).round().max(1.0);
            let (step, a) = ((x - 4.0) / n, (4.5 + wave * 12.0) * (1.0 + (1.0 - f) * 0.5));
            let strand = Shape::new(|p| {
                p.move_to(4.0, y);
                for i in 0..n as u32 {
                    let (i, side) = (i as f32, if i % 2 == 0 { a } else { -a });
                    p.quad_to(4.0 + step * (i + 0.5), y + side, 4.0 + step * (i + 1.0), y);
                }
            });
            let red = Ink::hex(Look::Yarn.accent());
            c.line(&strand, red, 5.5);
            c.dashes(&strand, Ink::WHITE.fade(0.4), 1.8, LineCap::Butt, (3.0, 6.0));
            c.fill(&Shape::circle(4.5, y, 4.5), Ink::hex("8B6A4A"));
            ball(c, x, h / 2.0, r - 1.0, red, x / r);
        }
        Look::Parts => {
            let wedge = |to: f32| {
                let t = 1.5 + 5.5 * to / w;
                Shape::poly(&[(0.0, y - 1.5), (to, y - t), (to, y + t), (0.0, y + 1.5)])
            };
            c.fill(&wedge(w), Ink::hex("E2E0DB"));
            c.fill(&wedge(x), Ink::hex(look.accent()));
            for i in 1..=3u8 {
                c.fill(&Shape::circle(x, y + 1.0, r - 1.0 + f32::from(i) * 0.8), Ink::BLACK.fade(0.07));
            }
            c.fill(&Shape::circle(x, y, r - 0.5), Ink::WHITE);
            c.apart(|c| {
                c.shift(x - 17.0, y - 17.0);
                bit(c, part, 34.0, f, style);
            });
        }
    }
}

/// The size of a switch.
pub const SWITCH: (f32, f32) = (54.0, 30.0);

/// A switch: the ball rolls along its strand, or the cat's head slides across. `at` goes from 0 to 1, and a bit over.
pub fn switch(c: &mut Canvas<'_>, on: bool, at: f32, look: Look, s: &Style) {
    let pick = |yes: &'static str, no: &'static str| Ink::hex(if on { yes } else { no });
    match look {
        Look::Yarn => {
            c.fill(&Shape::rounded(3.0, 13.0, 48.0, 4.0, 2.0), pick("C23A54", "D9C6B1"));
            ball(c, 13.5 + 27.0 * at, 15.0, 12.5, pick("C23A54", "B9A58F"), 250f32.to_radians() * at);
        }
        Look::Parts => {
            c.fill(&Shape::rounded(2.0, 2.0, 50.0, 26.0, 13.0), pick("E5B437", "D2CFC8"));
            face(c, 14.0 + 26.0 * at, 16.4, 0.68, s);
        }
    }
}

/// A speech bubble with a tail.
pub fn bubble(c: &mut Canvas<'_>, w: f32, h: f32, ink: Ink) {
    let (w, h) = (w - 1.0, h - 7.0);
    if w < 4.0 || h < 4.0 {
        return;
    }
    let r = (h / 2.0).min(13.0);
    let shape = Shape::new(|p| {
        // One outline all the way around, so that the edge doesn't cross where the tail begins.
        let (l, t, e, b, q) = (0.5, 0.5, 0.5 + w, 0.5 + h, r * 0.447_715);
        p.move_to(l + r, t);
        p.line_to(e - r, t);
        p.cubic_to(e - q, t, e, t + q, e, t + r);
        p.line_to(e, b - r);
        p.cubic_to(e, b - q, e - q, b, e - r, b);
        p.line_to((l + w * 0.42 - 6.0).max(l + r), b);
        p.line_to(l + w * 0.2, b + 6.0);
        p.line_to((l + w * 0.23).min(l + w * 0.42 - 6.0).max(l + r * 0.8), b);
        p.line_to(l + r, b);
        p.cubic_to(l + q, b, l, b - q, l, b - r);
        p.line_to(l, t + r);
        p.cubic_to(l, t + q, l + q, t, l + r, t);
        p.close();
    });
    c.fill(&shape, ink);
    c.line(&shape, Ink::BLACK.fade(0.16), 1.0);
}

/// A dot in the row of colours: the ready-made ones, or the wheel for any other one.
pub fn paint(c: &mut Canvas<'_>, hex: &str, on: bool, look: Look) {
    match look {
        Look::Yarn => ball(c, 13.5, 13.5, 11.0, Ink::hex(hex), 0.0),
        Look::Parts => {
            c.fill(&Shape::circle(13.5, 13.5, 11.0), Ink::hex(hex));
            c.line(&Shape::circle(13.5, 13.5, 11.0), Ink::BLACK.fade(0.18), 1.0);
        }
    }
    if on {
        c.line(&Shape::circle(13.5, 13.5, 12.5), Ink::hex("111111"), 2.0);
    }
}
pub fn wheel(c: &mut Canvas<'_>, hex: &str) {
    for i in 0..48u8 {
        let a = f32::from(i) * std::f32::consts::TAU / 48.0;
        let spoke = [a, a + 0.15].map(|a| (13.5 + 13.5 * a.sin(), 13.5 - 13.5 * a.cos()));
        let hue = cat_core::style::hsb(f64::from(i) / 48.0, 1.0, 1.0);
        c.fill(&Shape::poly(&[(13.5, 13.5), spoke[0], spoke[1]]), Ink::hex(&hue));
    }
    c.fill(&Shape::circle(13.5, 13.5, 8.5), Ink::hex(hex));
    c.line(&Shape::circle(13.5, 13.5, 8.5), Ink::WHITE, 1.5);
}
