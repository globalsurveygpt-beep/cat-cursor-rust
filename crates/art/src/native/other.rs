//! There is no app for other systems. This is just enough to test the drawings there.

use std::path::Path;

use tiny_skia::{PathBuilder, Pixmap};
use ttf_parser::{Face, OutlineBuilder};

use crate::canvas::{Canvas, Ink, Shape, blank};
use crate::text::SIZE;

const FONTS: [&str; 2] =
    ["/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf"];

struct Pen {
    to: PathBuilder,
    x: f32,
    k: f32,
}
impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.to.move_to(self.x + x * self.k, -y * self.k);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.to.line_to(self.x + x * self.k, -y * self.k);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.to.quad_to(self.x + a * self.k, -b * self.k, self.x + x * self.k, -y * self.k);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        let k = self.k;
        self.to.cubic_to(self.x + a * k, -b * k, self.x + c * k, -d * k, self.x + x * k, -y * k);
    }
    fn close(&mut self) {
        self.to.close();
    }
}

pub(crate) fn outline(s: &str, _code: &str) -> Shape {
    let Some(data) = FONTS.iter().find_map(|f| std::fs::read(f).ok()) else {
        // No font at all: a box for every letter.
        return Shape::rounded(0.0, 0.0, s.chars().count() as f32 * SIZE * 0.6, SIZE * 0.7, 0.0);
    };
    let Ok(face) = Face::parse(&data, 0) else { return Shape(None) };
    let mut pen = Pen { to: PathBuilder::new(), x: 0.0, k: SIZE / f32::from(face.units_per_em()) };
    for glyph in s.chars().filter_map(|c| face.glyph_index(c)) {
        face.outline_glyph(glyph, &mut pen);
        pen.x += f32::from(face.glyph_hor_advance(glyph).unwrap_or(0)) * pen.k;
    }
    Shape(pen.to.finish())
}

/// A yellow face stands in for every emoji.
pub(crate) fn emoji(_s: &str, n: u32, size: f32) -> Pixmap {
    let (mut out, m) = (blank(n, n), n as f32 / 2.0);
    let mut c = Canvas::new(out.as_mut());
    c.fill(&Shape::circle(m, m, size * 0.55), Ink::hex("F3CB57"));
    for x in [-0.2, 0.2] {
        c.fill(&Shape::oval(m + x * size, m - 0.1 * size, 0.06 * size, 0.1 * size), Ink::BLACK);
    }
    out
}

pub(crate) fn picture(file: &Path) -> Option<Pixmap> {
    Pixmap::load_png(file).ok()
}
