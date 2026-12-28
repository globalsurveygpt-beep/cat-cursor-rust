//! Drawings of the toys, and of the ball of yarn that lives on the screen. Units, y up.

use cat_core::library::Look;
use cat_core::maths::{V3, clamp01};
use cat_core::pose::Animator;
use cat_core::rig::CANVAS;
use cat_core::toys::Plaything;
use tiny_skia::Pixmap;

use crate::canvas::{Canvas, Ink, Shape, blank};

/// The toy the cat is playing with, where it is right now.
pub fn draw(c: &mut Canvas<'_>, a: &Animator, look: Look) {
    let (s, (sn, cs), k) = (a.toy.at(a.toy_time), a.heading.sin_cos(), a.toy_show);
    let on = |v: V3| (120.0 + v.x * cs - v.y * sn, 58.0 + (v.x * sn + v.y * cs) * 0.42 + v.z * 0.9075);
    let (p, low) = (on(s.p), on(V3::new(s.p.x, s.p.y, 0.0)));
    let (far, w) = ((1.0 - s.p.z / 90.0).max(0.4), if a.toy == Plaything::Fish { 13.0 } else { 9.5 });
    let ground = Shape::oval(low.0 + 2.0, low.1 - 4.0 + 3.25 * far, w * far, 3.25 * far);
    c.fill(&ground, Ink::BLACK.fade(clamp01(0.15 * k * far)));
    if a.toy == Plaything::Feather {
        // The string goes up and fades.
        let top = (120.0 + (p.0 - 120.0) * 0.45, CANVAS.y - 4.0);
        let at = |q: f32| (p.0 + (top.0 - p.0) * q * q, p.1 + (top.1 - p.1) * q);
        for i in 0..14u8 {
            let (from, to) = (f32::from(i) / 14.0, f32::from(i + 1) / 14.0);
            c.line(&Shape::lines(&[at(from), at(to)]), Ink::hex("8A6A5A").fade((1.0 - from) * 0.9 * k), 1.3);
        }
    }
    c.apart(|c| {
        c.shift(p.0, p.1);
        c.scale(if s.back { -k } else { k }, k);
        c.turn(s.turn * if cs <= 0.0 { -1.0 } else { 1.0 });
        paint(c, a.toy, a.toy_time, look);
    });
}

fn edge(c: &mut Canvas<'_>, shapes: &[&Shape]) {
    shapes.iter().for_each(|s| c.line(s, Ink::PAPER, 3.6));
}
fn fill(c: &mut Canvas<'_>, s: &Shape, hex: &str) {
    c.fill(s, Ink::hex(hex));
    c.line(s, Ink::BLACK.fade(0.22), 0.7);
}

/// One toy around (0, 0), about 26 units wide.
pub fn paint(c: &mut Canvas<'_>, toy: Plaything, t: f32, look: Look) {
    match toy {
        Plaything::Mouse => mouse(c, t),
        Plaything::Feather => feather(c, t),
        Plaything::Fish => fish(c, t),
        _ => ball(c, look),
    }
}

fn mouse(c: &mut Canvas<'_>, t: f32) {
    let (wag, w) = ((t * 14.0).sin() * 3.0, (1.2 + (t * 9.0).cos().abs() * 3.4) / 2.0);
    let tail = Shape::curve((-10.0, -2.0), (-15.0, -5.0), (-18.0, 5.0 - wag), (-23.0, 1.0 + wag));
    let body = Shape::new(|p| {
        p.move_to(13.0, -2.0);
        p.cubic_to(8.0, 11.0, -11.0, 12.0, -11.0, -4.0);
        p.cubic_to(-9.0, -6.0, 10.0, -6.0, 13.0, -2.0);
        p.close();
    });
    let key = Shape::lines(&[(-3.0, 6.0), (-3.0, 10.0)]).and(&Shape::oval(-3.0 - w, 12.2, w, 2.2)).and(&Shape::oval(
        -3.0 + w,
        12.2,
        w,
        2.2,
    ));
    let ear = Shape::oval(3.5, 6.0, 3.6, 3.8);
    edge(c, &[&tail, &body, &ear, &key]);
    c.line(&tail, Ink::hex("E58B98"), 1.8);
    c.line(&key, Ink::hex("D9A02B"), 1.7);
    fill(c, &body, "9AA6B5");
    fill(c, &ear, "B9C3CF");
    fill(c, &Shape::oval(3.7, 5.8, 2.0, 2.2), "F0A9B4");
    fill(c, &Shape::oval(8.0, 1.6, 1.2, 1.4), "1D1D1F");
    fill(c, &Shape::oval(13.0, -1.6, 1.4, 1.3), "E58B98");
}

fn feather(c: &mut Canvas<'_>, t: f32) {
    let f = (t * 11.0).sin() * 0.06;
    let turns = [(-0.62 - f, 15.0, "37A6A0"), (0.62 + f, 15.0, "F0A33A"), (0.0, 19.0f32, "E0567A")];
    let plumes = turns.map(|(turn, n, _)| {
        Shape::new(|p| {
            p.move_to(0.0, 0.0);
            p.cubic_to(-6.5, -n * 0.35, -4.0, -n * 0.9, 0.0, -n);
            p.cubic_to(4.0, -n * 0.9, 6.5, -n * 0.35, 0.0, 0.0);
            p.close();
        })
        .turned(turn)
    });
    let bead = Shape::circle(0.0, 0.0, 2.8);
    edge(c, &[&plumes[0], &plumes[1], &plumes[2], &bead]);
    plumes.iter().zip(turns).for_each(|(p, (.., hex))| fill(c, p, hex));
    for (turn, ..) in turns {
        let quill = Shape::lines(&[(0.0, 0.0), (turn.sin() * 11.0, -turn.cos() * 11.0)]);
        c.line(&quill, Ink::WHITE.fade(0.7), 0.9);
    }
    fill(c, &bead, "7A4B2E");
}

fn fish(c: &mut Canvas<'_>, t: f32) {
    let w = (t * 13.0).sin() * 2.0;
    let fin = Shape::new(|p| {
        p.move_to(-8.0, 0.0);
        p.line_to(-16.5, 6.5 + w);
        p.quad_to(-12.5, w, -16.5, -6.5 + w);
        p.close();
    });
    let body = Shape::new(|p| {
        p.move_to(14.0, 0.0);
        p.cubic_to(8.0, 10.5, -4.0, 9.0, -10.0, 0.0);
        p.cubic_to(-4.0, -9.0, 8.0, -10.5, 14.0, 0.0);
        p.close();
    });
    edge(c, &[&fin, &body]);
    fill(c, &fin, "F08A4B");
    fill(c, &body, "4FA9D8");
    for x in [-4.5, -0.5, 3.5] {
        c.line(&Shape::bow((x, 4.6), (x + 2.6, 0.0), (x, -4.6)), Ink::WHITE.fade(0.75), 1.2);
    }
    let eye = Shape::lines(&[(7.6, 3.0), (10.0, 0.6)]).and(&Shape::lines(&[(10.0, 3.0), (7.6, 0.6)]));
    c.line(&eye, Ink::hex("1D1D1F"), 1.1);
}

fn ball(c: &mut Canvas<'_>, look: Look) {
    let (o, end) = (Shape::circle(0.0, 0.0, 8.5), Shape::curve((6.0, -6.0), (10.0, -11.0), (12.0, -1.0), (17.0, -5.0)));
    edge(c, &[&o, &end]);
    c.line(&end, Ink::hex(look.accent()), 1.5);
    fill(c, &o, look.accent());
    c.inside(&o, |c| {
        for (a, b, d) in [((-2.0, -8.0), (-6.0, -1.0), (-1.0, 8.0)), ((2.0, -8.0), (-1.0, -1.0), (4.0, 7.0))] {
            c.line(&Shape::bow(a, b, d), Ink::BLACK.fade(0.25), 1.0);
        }
        for (a, b, d) in [
            ((-8.0, 3.0), (1.0, 8.0), (8.0, 1.0)),
            ((-8.0, -1.0), (1.0, 4.0), (8.0, -2.0)),
            ((-7.0, -5.0), (1.0, 0.0), (7.0, -5.0)),
        ] {
            c.line(&Shape::bow(a, b, d), Ink::WHITE.fade(0.6), 1.0);
        }
    });
}

/// For the tiles in the settings.
pub fn picture(toy: Plaything, px: u32, look: Look) -> Pixmap {
    let mut out = blank(px, px);
    let mut c = Canvas::world(out.as_mut(), px as f32 / 38.0, 0.0, 0.0);
    match toy {
        Plaything::Any => {
            for (real, (x, y)) in
                Plaything::REAL.into_iter().zip([(10.3, 28.0), (27.7, 28.0), (10.3, 9.5), (27.7, 9.5)])
            {
                c.apart(|c| {
                    c.shift(x, y);
                    c.scale(0.52, 0.52);
                    c.shift(0.0, if real == Plaything::Feather { 9.0 } else { 0.0 });
                    paint(c, real, 0.1, look);
                });
            }
        }
        Plaything::None => {
            c.line(&Shape::circle(19.0, 19.0, 9.1), Ink::BLACK.fade(0.35), 1.7);
            c.line(&Shape::lines(&[(12.6, 12.6), (25.4, 25.4)]), Ink::BLACK.fade(0.35), 1.7);
        }
        _ => {
            let (x, y) = match toy {
                Plaything::Mouse => (3.0, -3.0),
                Plaything::Feather => (0.0, 9.0),
                _ => (0.0, 0.0),
            };
            c.shift(19.0 + x, 19.0 + y);
            c.scale(1.05, 1.05);
            paint(&mut c, toy, 0.1, look);
        }
    }
    out
}

/// The side of the picture of the ball on the screen, in points. The ball is in its middle.
pub const YARN: f32 = 64.0;

/// The ball of yarn that can be thrown around the screen.
pub fn yarn(px: u32, spin: f32, look: Look) -> Pixmap {
    let mut out = blank(px, px);
    let mut c = Canvas::world(out.as_mut(), px as f32 / YARN, 0.0, 0.0);
    let (r, gold) = (16.0, Ink::hex(look.accent()));
    let dark = Ink::hex(if look == Look::Yarn { "8E2239" } else { "B98A1E" });
    c.fill(&Shape::oval(37.0, 16.5, 17.0, 5.5), Ink::BLACK.fade(0.14));
    let end = Shape::curve((38.0, 18.0), (48.0, 8.0), (52.0, 22.0), (61.0, 15.0));
    c.line(&end, Ink::WHITE, 4.6);
    c.fill(&Shape::circle(32.0, 32.0, r + 1.8), Ink::WHITE);
    c.line(&end, gold, 2.0);
    c.fill(&Shape::circle(32.0, 32.0, r), gold);
    c.inside(&Shape::circle(32.0, 32.0, r - 0.4), |c| {
        c.shift(32.0, 32.0);
        c.turn(spin);
        for (turn, lines) in [(0.5, 5u8), (-1.0, 4), (2.2, 4)] {
            c.apart(|c| {
                c.turn(turn);
                for i in 0..lines {
                    let y = 3.0 + f32::from(i) * 3.2;
                    c.line(&Shape::bow((-r, y - 5.0), (0.0, y + 7.0), (r * 0.7, y - 3.0)), dark, 1.1);
                }
            });
        }
    });
    out
}
