//! The city behind the superheroes: sky, clouds and three rows of houses.

use cat_art::Pixmap;
use cat_art::canvas::{Canvas, Ink, blank};
use cat_core::maths::P2;
use tiny_skia::BlendMode;

use crate::paint::*;

/// Simple dice, so that the city looks the same every time.
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, a: f64, b: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        a + (b - a) * (self.0 >> 40) as f64 / f64::from(1 << 24)
    }
}

/// The colours of a scene, the sky's from the top down.
#[derive(Clone, Copy, Debug)]
pub struct Colours {
    pub sky: [&'static str; 3],
    pub glow: &'static str,
}

pub struct City {
    pub sky: Pixmap,
    pub cloud: Pixmap,
    /// Far away, in the middle, and near.
    pub rows: [Pixmap; 3],
}

struct Row {
    seed: u64,
    high: (f64, f64),
    wide: (f64, f64),
    body: Ink,
    top: Ink,
    lit: f64,
    /// The size of a window.
    cell: f64,
}

fn houses(r: &Row, glow: &'static str) -> Pixmap {
    const W: f64 = 2160.0;
    let (mut out, mut d, mut x) = (blank(2160, 1300), Dice(r.seed), 0.0);
    let c = &mut Canvas::world(out.as_mut(), 1.0, 0.0, 0.0);
    while x < W {
        let mut w = d.roll(r.wide.0, r.wide.1);
        if W - x - w < r.wide.0 {
            w = W - x;
        }
        let h = d.roll(r.high.0, r.high.1);
        along(c, &area(x, 0.0, w, h, 0.0), (0.0, 0.0), (0.0, h), &[(0.0, r.body), (1.0, r.top)]);
        c.fill(&area(x, 0.0, 5.0, h, 0.0), Ink::WHITE.fade(0.07));
        c.fill(&area(x + w * 0.72, 0.0, w * 0.28, h, 0.0), Ink::BLACK.fade(0.18));
        let block = |c: &mut Canvas<'_>, x: f64, y: f64, w: f64, h: f64| c.fill(&area(x, y, w, h, 0.0), r.top);
        match d.roll(0.0, 5.0) as u32 {
            0 => block(c, x + w * 0.45, h, 5.0, d.roll(40.0, 120.0)),
            1 => {
                block(c, x + w * 0.2, h, w * 0.6, 34.0);
                block(c, x + w * 0.34, h + 34.0, w * 0.32, 30.0);
            }
            2 => c.fill(&poly(&[(x + w * 0.2, h), (x + w * 0.5, h + 90.0), (x + w * 0.8, h)]), r.top),
            3 => {
                // A water tank.
                let q = x + w * 0.55;
                block(c, q - 26.0, h + 24.0, 52.0, 50.0);
                block(c, q - 22.0, h, 5.0, 26.0);
                block(c, q + 17.0, h, 5.0, 26.0);
                c.fill(&poly(&[(q - 32.0, h + 74.0), (q, h + 100.0), (q + 32.0, h + 74.0)]), r.top);
            }
            _ => {}
        }
        let n = (((w - r.cell) / (r.cell * 1.9)) as i32).max(1);
        let (gap, mut y) = ((w - f64::from(n) * r.cell) / f64::from(n + 1), h - r.cell * 2.6);
        while y > 0.0 {
            for i in 0..n {
                if d.roll(0.0, 1.0) < r.lit {
                    let ink = ["FFE08A", "FFC766", "FFF2C4", glow][d.roll(0.0, 3.99) as usize];
                    let at = x + gap + f64::from(i) * (r.cell + gap);
                    c.fill(&area(at, y, r.cell, r.cell * 1.35, 0.0), hex(ink, d.roll(0.45, 1.0)));
                }
            }
            y -= r.cell * 2.5;
        }
        x += w;
    }
    out
}

fn sky(l: Colours, moon: P2) -> Pixmap {
    let (mut out, mut d) = (blank(1080, 1920), Dice(3));
    let c = &mut Canvas::world(out.as_mut(), 1.0, 0.0, 0.0);
    let (whole, [top, middle, low]) = (area(0.0, 0.0, 1080.0, 1920.0, 0.0), l.sky.map(Ink::hex));
    along(c, &whole, (0.0, 0.0), (0.0, 1920.0), &[(0.3, low), (0.62, middle), (1.0, top)]);
    for _ in 0..150 {
        let (r, a) = (d.roll(0.8, 2.8), d.roll(0.2, 0.9));
        let (x, y) = (d.roll(0.0, 1080.0), d.roll(1150.0, 1920.0));
        c.fill(&dot(P2::new(x + r, y + r), r), Ink::WHITE.fade(a as f32));
    }
    // The shine begins at the edge of the moon.
    let far = |k: f64| (230.0 + k * 530.0) / 760.0;
    let shine = [(far(0.0), hex(l.glow, 0.75)), (far(0.4), hex(l.glow, 0.22)), (far(1.0), hex(l.glow, 0.0))];
    around(c, &whole, moon, 760.0, &shine, BlendMode::SourceOver);
    c.fill(&dot(moon, 250.0), blend("FFFDF3", l.glow, 0.22));
    let craters = [(-90, 80, 52), (70, 120, 30), (110, -40, 64), (-50, -110, 38), (-150, -30, 26), (20, 10, 22)];
    for (x, y, r) in craters.map(|(x, y, r)| (f64::from(x), f64::from(y), f64::from(r))) {
        c.fill(&dot(P2::new(moon.x + x, moon.y + y), r), hex(l.glow, 0.28));
    }
    // Dots, like in a printed comic.
    for j in 0..40 {
        let (y, r) = (f64::from(j) * 26.0 + 620.0, 9.0 * (1.0 - f64::from(j) / 40.0));
        for i in 0..60 {
            let x = f64::from(i) * 26.0 + if j % 2 == 0 { 0.0 } else { 13.0 };
            c.fill(&dot(P2::new(x, y), r), Ink::WHITE.fade(0.085));
        }
    }
    out
}

fn clouds(l: Colours) -> Pixmap {
    let (mut out, mut d) = (blank(2160, 420), Dice(91));
    let c = &mut Canvas::world(out.as_mut(), 1.0, 0.0, 0.0);
    let ink = Ink { a: 0.22, ..blend(l.sky[1], l.sky[2], 0.5) };
    for _ in 0..9 {
        let (x, y) = (d.roll(150.0, 2010.0), d.roll(120.0, 280.0));
        for _ in 0..9 {
            let r = d.roll(26.0, 74.0);
            let (px, py) = at(x + d.roll(-130.0, 130.0), y + d.roll(-16.0, 20.0));
            c.fill(&cat_art::canvas::Shape::oval(px, py, r as f32, r as f32 * 0.55), ink);
        }
    }
    out
}

impl City {
    pub fn new(l: Colours, moon: P2) -> Self {
        let [a, b, c] = l.sky;
        let far = Row {
            seed: 11,
            high: (420.0, 900.0),
            wide: (90.0, 190.0),
            body: blend(b, c, 0.55),
            top: blend(b, c, 0.2),
            lit: 0.12,
            cell: 8.0,
        };
        let middle = Row {
            seed: 29,
            high: (260.0, 720.0),
            wide: (130.0, 260.0),
            body: blend(b, c, 0.12),
            top: blend(a, b, 0.75),
            lit: 0.3,
            cell: 13.0,
        };
        let near = Row {
            seed: 53,
            high: (100.0, 430.0),
            wide: (210.0, 400.0),
            body: blend(a, b, 0.45),
            top: blend(a, b, 0.22),
            lit: 0.34,
            cell: 21.0,
        };
        Self { sky: sky(l, moon), cloud: clouds(l), rows: [far, middle, near].map(|r| houses(&r, l.glow)) }
    }
}
