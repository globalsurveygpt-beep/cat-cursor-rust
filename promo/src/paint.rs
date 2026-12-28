//! What all films share: easing, colours that run into each other, and the characters. y goes up everywhere.

use cat_art::canvas::{Canvas, Ink, Shape};
use cat_art::effects::Extras;
use cat_art::still;
use cat_core::lang::{Languages, Platform};
use cat_core::maths::P2;
use cat_core::pose::Animator;
use cat_core::rig::ORIGIN;
use cat_core::style::{Style, builtins};
use tiny_skia::{BlendMode, Color, GradientStop, LinearGradient, Point, RadialGradient, SpreadMode, Transform};

/// From 0 to 1, starting and ending gently.
pub fn ease(x: f64) -> f64 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Comes at `a` and is gone at `b`.
pub fn span(t: f64, a: f64, b: f64, comes: f64, goes: f64) -> f64 {
    ease((t - a) / comes) * (1.0 - ease((t - b + goes) / goes))
}
pub fn mix(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}
pub fn at(x: f64, y: f64) -> (f32, f32) {
    (x as f32, y as f32)
}
pub fn hex(h: &str, a: f64) -> Ink {
    Ink { a: a as f32, ..Ink::hex(h) }
}
pub fn grey(white: f64, a: f64) -> Ink {
    Ink::grey(white as f32, a as f32)
}
/// Between two colours.
pub fn between(a: Ink, b: Ink, k: f64) -> Ink {
    let c = std::array::from_fn(|i| mix(f64::from(a.rgb[i]), f64::from(b.rgb[i]), k).round() as u8);
    Ink { rgb: c, a: 1.0 }
}
pub fn blend(a: &str, b: &str, k: f64) -> Ink {
    between(Ink::hex(a), Ink::hex(b), k)
}

/// A box from its bottom left corner.
pub fn area(x: f64, y: f64, w: f64, h: f64, r: f64) -> Shape {
    Shape::rounded(x as f32, y as f32, w as f32, h as f32, r as f32)
}
pub fn dot(p: P2, r: f64) -> Shape {
    Shape::circle(p.x as f32, p.y as f32, r as f32)
}
pub fn poly(points: &[(f64, f64)]) -> Shape {
    Shape::poly(&points.iter().map(|p| at(p.0, p.1)).collect::<Vec<_>>())
}

fn stops(colours: &[(f64, Ink)]) -> Vec<GradientStop> {
    let color = |i: &Ink| {
        let [r, g, b] = i.rgb;
        Color::from_rgba8(r, g, b, (i.a.clamp(0.0, 1.0) * 255.0).round() as u8)
    };
    colours.iter().map(|(at, i)| GradientStop::new(*at as f32, color(i))).collect()
}
/// Colours along the way from `a` to `b`.
pub fn along(c: &mut Canvas<'_>, shape: &Shape, a: (f64, f64), b: (f64, f64), colours: &[(f64, Ink)]) {
    let (a, b) = (at(a.0, a.1), at(b.0, b.1));
    let (a, b) = (Point::from_xy(a.0, a.1), Point::from_xy(b.0, b.1));
    if let Some(s) = LinearGradient::new(a, b, stops(colours), SpreadMode::Pad, Transform::identity()) {
        c.fill_with(shape, s, BlendMode::SourceOver);
    }
}
/// Colours around a point, out to `r`.
pub fn around(c: &mut Canvas<'_>, shape: &Shape, p: P2, r: f64, colours: &[(f64, Ink)], blend: BlendMode) {
    let p = Point::from_xy(p.x as f32, p.y as f32);
    if let Some(s) = RadialGradient::new(p, 0.0, p, r as f32, stops(colours), SpreadMode::Pad, Transform::identity()) {
        c.fill_with(shape, s, blend);
    }
}
/// A light. `squash` makes it flat.
pub fn glow(c: &mut Canvas<'_>, p: P2, r: f64, ink: Ink, a: f64, squash: f64) {
    c.apart(|c| {
        c.shift(p.x as f32, p.y as f32);
        c.scale(1.0, squash as f32);
        let colours = [(0.0, Ink { a: a as f32, ..ink }), (1.0, Ink { a: 0.0, ..ink })];
        around(c, &dot(P2::default(), r), P2::default(), r, &colours, BlendMode::SourceOver);
    });
}

pub fn style(id: &str) -> Style {
    builtins().into_iter().find(|s| s.id == id).unwrap_or_else(|| panic!("there is no {id}"))
}
/// Where things are in the pixels below: x = x0 + k * x, and y = y0 + k * y, counted from the bottom.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub k: f64,
}

/// A character with its feet at `p`, `k` units of the film for each of its own.
pub fn character(c: &mut Canvas<'_>, place: Place, a: &Animator, s: &Style, p: P2, k: f64) {
    let scale = k * place.k;
    if scale < 0.02 {
        return;
    }
    let corner = |from: f64, p: f64, origin: f32| (f64::from(origin) - (from + p * place.k) / scale) as f32;
    let words = Languages::new(Platform::Mac);
    let x = Extras { says: s.says(&words), ..Extras::default() };
    let from = (corner(place.x, p.x, ORIGIN.x), corner(place.y, p.y, ORIGIN.y));
    still::live(&mut c.pixels(), a, s, scale as f32, from, &x);
}
