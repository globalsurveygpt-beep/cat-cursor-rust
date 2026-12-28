//! A small drawing board on top of tiny-skia, with the few things our drawings need.

use cat_core::style::rgb;
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, LineCap, LineJoin, Mask, Paint, PathBuilder, Pixmap, PixmapMut,
    PixmapPaint, PixmapRef, Rect, Shader, Stroke, StrokeDash, Transform,
};

/// A colour with its strength, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub rgb: [u8; 3],
    pub a: f32,
}

impl Ink {
    pub const WHITE: Self = Self { rgb: [255; 3], a: 1.0 };
    pub const BLACK: Self = Self { rgb: [0; 3], a: 1.0 };
    /// The white of edges and halos.
    pub const PAPER: Self = Self { rgb: [0xFA, 0xFA, 0xF7], a: 1.0 };

    pub fn hex(hex: &str) -> Self {
        Self { rgb: rgb(hex), a: 1.0 }
    }
    pub fn grey(white: f32, a: f32) -> Self {
        Self { rgb: [(white * 255.0) as u8; 3], a }
    }
    #[must_use]
    pub fn fade(self, k: f32) -> Self {
        Self { a: self.a * k.clamp(0.0, 1.0), ..self }
    }
    fn color(self, alpha: f32) -> Color {
        let [r, g, b] = self.rgb.map(|c| f32::from(c) / 255.0);
        Color::from_rgba(r, g, b, (self.a * alpha).clamp(0.0, 1.0)).unwrap_or(Color::TRANSPARENT)
    }
}

/// An outline. It may be empty, and drawing nothing is fine.
#[derive(Clone, Debug)]
pub struct Shape(pub Option<tiny_skia::Path>);

impl Shape {
    pub fn new(draw: impl FnOnce(&mut PathBuilder)) -> Self {
        let mut p = PathBuilder::new();
        draw(&mut p);
        Self(p.finish())
    }
    /// An oval around a point.
    pub fn oval(x: f32, y: f32, rx: f32, ry: f32) -> Self {
        Self(Rect::from_ltrb(x - rx, y - ry, x + rx, y + ry).and_then(PathBuilder::from_oval))
    }
    pub fn circle(x: f32, y: f32, r: f32) -> Self {
        Self::oval(x, y, r, r)
    }
    pub fn poly(points: &[(f32, f32)]) -> Self {
        Self::new(|p| {
            lines(p, points);
            p.close();
        })
    }
    pub fn lines(points: &[(f32, f32)]) -> Self {
        Self::new(|p| lines(p, points))
    }
    /// A curve with two handles.
    pub fn curve(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> Self {
        Self::new(|p| {
            p.move_to(a.0, a.1);
            p.cubic_to(b.0, b.1, c.0, c.1, d.0, d.1);
        })
    }
    /// A curve with one handle.
    pub fn bow(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> Self {
        Self::new(|p| {
            p.move_to(a.0, a.1);
            p.quad_to(b.0, b.1, c.0, c.1);
        })
    }
    /// A box with round corners.
    pub fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Self {
        let (r, k) = (r.min(w / 2.0).min(h / 2.0).max(0.0), 0.447_715_f32);
        let (l, t, e, b, q) = (x, y, x + w, y + h, r * k);
        Self::new(|p| {
            p.move_to(l + r, t);
            p.line_to(e - r, t);
            p.cubic_to(e - q, t, e, t + q, e, t + r);
            p.line_to(e, b - r);
            p.cubic_to(e, b - q, e - q, b, e - r, b);
            p.line_to(l + r, b);
            p.cubic_to(l + q, b, l, b - q, l, b - r);
            p.line_to(l, t + r);
            p.cubic_to(l, t + q, l + q, t, l + r, t);
            p.close();
        })
    }
    /// Both shapes as one.
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        Self::new(|p| [&self.0, &other.0].into_iter().flatten().for_each(|x| p.push_path(x)))
    }
    #[must_use]
    pub fn turned(self, radians: f32) -> Self {
        self.changed(Transform::from_rotate(radians.to_degrees()))
    }
    #[must_use]
    pub fn changed(self, t: Transform) -> Self {
        Self(self.0.and_then(|p| p.transform(t)))
    }
    pub fn bounds(&self) -> Option<Rect> {
        self.0.as_ref().and_then(tiny_skia::Path::compute_tight_bounds)
    }
}

fn lines(p: &mut PathBuilder, points: &[(f32, f32)]) {
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 { p.move_to(*x, *y) } else { p.line_to(*x, *y) }
    }
}

pub struct Canvas<'a> {
    to: PixmapMut<'a>,
    at: Transform,
    clip: Option<Mask>,
    alpha: f32,
}

impl<'a> Canvas<'a> {
    /// Units are pixels, y down.
    pub fn new(to: PixmapMut<'a>) -> Self {
        Self { to, at: Transform::identity(), clip: None, alpha: 1.0 }
    }
    /// Units of the character's canvas, y up. (ox, oy) is the point at the bottom left corner of the picture.
    pub fn world(to: PixmapMut<'a>, scale: f32, ox: f32, oy: f32) -> Self {
        let at = Transform::from_row(scale, 0.0, 0.0, -scale, -ox * scale, to.height() as f32 + oy * scale);
        Self { at, ..Self::new(to) }
    }
    pub fn shift(&mut self, x: f32, y: f32) {
        self.at = self.at.pre_translate(x, y);
    }
    pub fn scale(&mut self, x: f32, y: f32) {
        self.at = self.at.pre_scale(x, y);
    }
    pub fn turn(&mut self, radians: f32) {
        self.at = self.at.pre_concat(Transform::from_rotate(radians.to_degrees()));
    }
    /// Everything from here on is weaker.
    pub fn fade(&mut self, k: f32) {
        self.alpha *= k.clamp(0.0, 1.0);
    }
    /// Pixels per unit.
    pub fn density(&self) -> f32 {
        self.at.sx.hypot(self.at.ky)
    }

    /// Runs some drawing and then puts the place, turn and strength back.
    pub fn apart(&mut self, draw: impl FnOnce(&mut Self)) {
        let (at, alpha) = (self.at, self.alpha);
        draw(self);
        (self.at, self.alpha) = (at, alpha);
    }
    /// The same, and only inside a shape.
    pub fn inside(&mut self, shape: &Shape, draw: impl FnOnce(&mut Self)) {
        let Some(path) = &shape.0 else { return };
        let old = self.clip.clone();
        let mask = match self.clip.take() {
            Some(mut m) => {
                m.intersect_path(path, FillRule::Winding, true, self.at);
                Some(m)
            }
            None => Mask::new(self.to.width(), self.to.height()).map(|mut m| {
                m.fill_path(path, FillRule::Winding, true, self.at);
                m
            }),
        };
        self.clip = mask;
        self.apart(draw);
        self.clip = old;
    }

    fn paint(&self, ink: Ink) -> Paint<'static> {
        Paint { shader: Shader::SolidColor(ink.color(self.alpha)), anti_alias: true, ..Paint::default() }
    }
    pub fn fill(&mut self, shape: &Shape, ink: Ink) {
        if let (Some(p), true) = (&shape.0, ink.a * self.alpha > 0.0) {
            self.to.fill_path(p, &self.paint(ink), FillRule::Winding, self.at, self.clip.as_ref());
        }
    }
    /// From one colour at the first point to another at the second.
    pub fn blend(&mut self, shape: &Shape, from: ((f32, f32), Ink), to: ((f32, f32), Ink)) {
        use tiny_skia::{GradientStop, LinearGradient, Point, SpreadMode};
        let stops =
            vec![GradientStop::new(0.0, from.1.color(self.alpha)), GradientStop::new(1.0, to.1.color(self.alpha))];
        let (a, b) = (Point::from_xy(from.0.0, from.0.1), Point::from_xy(to.0.0, to.0.1));
        let shader = LinearGradient::new(a, b, stops, SpreadMode::Pad, Transform::identity());
        if let (Some(p), Some(shader)) = (&shape.0, shader) {
            let paint = Paint { shader, anti_alias: true, ..Paint::default() };
            self.to.fill_path(p, &paint, FillRule::Winding, self.at, self.clip.as_ref());
        }
    }
    /// With any paint: many colours, or another way to mix with what is below. It knows nothing of `fade`.
    pub fn fill_with(&mut self, shape: &Shape, shader: Shader<'_>, blend_mode: BlendMode) {
        if let Some(p) = &shape.0 {
            let paint = Paint { shader, blend_mode, anti_alias: true, ..Paint::default() };
            self.to.fill_path(p, &paint, FillRule::Winding, self.at, self.clip.as_ref());
        }
    }
    /// Draws on a sheet of its own, and then puts that down as one picture.
    pub fn layer(&mut self, k: f32, draw: impl FnOnce(&mut Canvas<'_>)) {
        let mut sheet = blank(self.to.width(), self.to.height());
        draw(&mut Canvas { to: sheet.as_mut(), at: self.at, clip: self.clip.clone(), alpha: 1.0 });
        self.sheet(sheet.as_ref(), k);
    }
    /// The same with a soft shadow below: how far it reaches, how far it falls, and its colour.
    pub fn shadowed(&mut self, reach: f32, fall: f32, ink: Ink, draw: impl FnOnce(&mut Canvas<'_>)) {
        let (mut sheet, k) = (blank(self.to.width(), self.to.height()), self.density());
        // The clip only counts for what comes out in the end.
        draw(&mut Canvas { to: sheet.as_mut(), at: self.at, clip: None, alpha: 1.0 });
        let shadow = shadow(sheet.as_ref(), reach * k / 2.0, (fall * k).round() as usize, ink);
        self.sheet(shadow.as_ref(), 1.0);
        self.sheet(sheet.as_ref(), 1.0);
    }
    fn sheet(&mut self, p: PixmapRef<'_>, k: f32) {
        let paint = PixmapPaint { opacity: self.alpha * k.clamp(0.0, 1.0), ..PixmapPaint::default() };
        self.to.draw_pixmap(0, 0, p, &paint, Transform::identity(), self.clip.as_ref());
    }
    /// A line with round ends and corners.
    pub fn line(&mut self, shape: &Shape, ink: Ink, width: f32) {
        self.stroke(shape, ink, width, LineCap::Round, None);
    }
    /// A line of dashes: how long they are, and the space between them.
    pub fn dashes(&mut self, shape: &Shape, ink: Ink, width: f32, cap: LineCap, dash: (f32, f32)) {
        self.stroke(shape, ink, width, cap, StrokeDash::new(vec![dash.0, dash.1], 0.0));
    }
    fn stroke(&mut self, shape: &Shape, ink: Ink, width: f32, line_cap: LineCap, dash: Option<StrokeDash>) {
        if let (Some(p), true) = (&shape.0, ink.a * self.alpha > 0.0 && width > 0.0) {
            let stroke = Stroke { width, line_cap, line_join: LineJoin::Round, dash, ..Stroke::default() };
            self.to.stroke_path(p, &self.paint(ink), &stroke, self.at, self.clip.as_ref());
        }
    }
    /// A picture with its bottom left corner at (x, y) when y goes up, or its top left one when it goes down.
    pub fn picture(&mut self, p: PixmapRef<'_>, x: f32, y: f32, w: f32, h: f32) {
        let (kx, ky) = (w / p.width() as f32, h / p.height() as f32);
        let up = self.at.sx * self.at.sy - self.at.kx * self.at.ky < 0.0;
        let at = if up {
            self.at.pre_translate(x, y + h).pre_scale(kx, -ky)
        } else {
            self.at.pre_translate(x, y).pre_scale(kx, ky)
        };
        let paint = PixmapPaint { opacity: self.alpha, quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
        self.to.draw_pixmap(0, 0, p, &paint, at, self.clip.as_ref());
    }
    /// The pixels underneath, for those who draw them on their own.
    pub fn pixels(&mut self) -> PixmapMut<'_> {
        let (w, h) = (self.to.width(), self.to.height());
        PixmapMut::from_bytes(self.to.data_mut(), w, h).expect("the same size as before")
    }
}

/// Fills a picture with this to empty it.
pub const NOTHING: tiny_skia::Color = tiny_skia::Color::TRANSPARENT;

/// An empty picture, never smaller than one pixel.
pub fn blank(w: u32, h: u32) -> Pixmap {
    Pixmap::new(w.clamp(1, 16_384), h.clamp(1, 16_384)).expect("the size is in range")
}

/// Everything in the picture in one colour, blurred, and `fall` pixels lower.
fn shadow(p: PixmapRef<'_>, sigma: f32, fall: usize, ink: Ink) -> Pixmap {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let mut strong: Vec<f32> = p.pixels().iter().map(|c| f32::from(c.alpha())).collect();
    // Three means in a row are almost a bell curve.
    let r = (((sigma * sigma * 4.0 + 1.0).sqrt() - 1.0) / 2.0).round() as usize;
    if r > 0 {
        let mut turned = vec![0.0; w * h];
        for (w, h) in [(w, h), (h, w)] {
            for (y, line) in strong.chunks_exact_mut(w).enumerate() {
                (0..3).for_each(|_| blur(line, r));
                line.iter().enumerate().for_each(|(x, v)| turned[x * h + y] = *v);
            }
            std::mem::swap(&mut strong, &mut turned);
        }
    }
    let (mut out, start) = (blank(p.width(), p.height()), fall.min(h) * w);
    for (to, a) in out.pixels_mut()[start..].iter_mut().zip(strong) {
        let a = (a / 255.0 * ink.a).clamp(0.0, 1.0);
        let c = ink.color(a / ink.a.max(1e-6));
        *to = c.premultiply().to_color_u8();
    }
    out
}
/// Every value becomes the mean of those up to `r` places away.
fn blur(line: &mut [f32], r: usize) {
    let old = line.to_vec();
    let mut sum: f32 = old.iter().take(r).sum();
    for (i, to) in line.iter_mut().enumerate() {
        sum += old.get(i + r).copied().unwrap_or(0.0);
        if i > r {
            sum -= old[i - r - 1];
        }
        *to = sum / (2 * r + 1) as f32;
    }
}

/// Makes a picture smaller without losing detail: every new pixel is the mean of the old ones it covers.
pub fn shrunk(p: PixmapRef<'_>, w: u32, h: u32) -> Pixmap {
    let (w, h) = (w.max(1), h.max(1));
    if w >= p.width() && h >= p.height() {
        return p.to_owned();
    }
    let rows = means(p.data(), p.width() as usize, p.height() as usize, w as usize, 4, p.width() as usize * 4);
    // The second pass does the same with rows and columns swapped.
    let cols = means(&rows, p.height() as usize, w as usize, h as usize, w as usize * 4, 4);
    let mut out = blank(w, h);
    for (y, line) in out.data_mut().chunks_exact_mut(w as usize * 4).enumerate() {
        for x in 0..w as usize {
            let from = (x * h as usize + y) * 4;
            line[x * 4..x * 4 + 4].copy_from_slice(&cols[from..from + 4]);
        }
    }
    out
}
/// Shortens every line of `n` pixels to `to`. `step` and `line` are how many bytes apart pixels and lines are.
fn means(data: &[u8], n: usize, lines: usize, to: usize, step: usize, line: usize) -> Vec<u8> {
    let (k, mut out) = (n as f32 / to as f32, Vec::with_capacity(lines * to * 4));
    for y in 0..lines {
        for x in 0..to {
            let (a, b) = (x as f32 * k, (x + 1) as f32 * k);
            let (mut sum, mut all) = ([0f32; 4], 0f32);
            for i in a as usize..(b.ceil() as usize).min(n) {
                let part = (b.min(i as f32 + 1.0) - a.max(i as f32)).max(0.0);
                let px = &data[y * line + i * step..][..4];
                sum.iter_mut().zip(px).for_each(|(s, c)| *s += f32::from(*c) * part);
                all += part;
            }
            out.extend(sum.map(|s| (s / all.max(1e-6)).round() as u8));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_is_up() {
        let mut p = blank(20, 10);
        Canvas::world(p.as_mut(), 2.0, 1.0, 0.0).fill(&Shape::rounded(1.0, 0.0, 2.0, 1.0, 0.0), Ink::BLACK);
        let filled: Vec<_> = (0..200).filter(|i| p.pixels()[*i].alpha() > 0).collect();
        assert_eq!(filled, [160, 161, 162, 163, 180, 181, 182, 183], "two units from the bottom left corner");
    }

    #[test]
    fn shadows_are_soft_and_lower() {
        let mut p = blank(60, 60);
        let square = Shape::rounded(20.0, 20.0, 20.0, 20.0, 0.0);
        Canvas::new(p.as_mut()).shadowed(4.0, 10.0, Ink::BLACK, |c| c.fill(&square, Ink::WHITE));
        let at = |x: u32, y: u32| p.pixel(x, y).map_or(0, |c| c.alpha());
        assert_eq!((at(30, 30), at(30, 43), at(30, 5), at(30, 57)), (255, 255, 0, 0));
        assert!((90..128).contains(&at(30, 50)), "almost half as strong at its edge, but {}", at(30, 50));
        assert_eq!(at(20, 45), at(39, 45), "the same on both sides");
    }

    #[test]
    fn shrinking_keeps_the_mean() {
        let mut p = blank(9, 6);
        p.data_mut().iter_mut().enumerate().for_each(|(i, c)| *c = if i / 4 % 9 < 3 { 90 } else { 0 });
        let s = shrunk(p.as_ref(), 3, 2);
        assert_eq!((s.width(), s.height()), (3, 2));
        assert_eq!(s.pixels().iter().map(|c| c.alpha()).collect::<Vec<_>>(), [90, 0, 0, 90, 0, 0]);
    }
}
