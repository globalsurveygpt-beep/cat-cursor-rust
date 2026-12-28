//! Text as outlines, in the computer's own font: the one that the films were made for is the Mac's.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use cat_art::canvas::{Canvas, Ink, Shape};
use tiny_skia::{PathBuilder, Transform};
use ttf_parser::{Face, OutlineBuilder, Tag};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Font {
    Medium,
    Semi,
    Bold,
    Heavy,
    Black,
    /// With round corners, where the computer has such a font.
    RoundSemi,
    RoundBold,
    RoundHeavy,
}

impl Font {
    const fn round(self) -> bool {
        matches!(self, Self::RoundSemi | Self::RoundBold | Self::RoundHeavy)
    }
    const fn weight(self) -> f32 {
        match self {
            Self::Medium => 510.0,
            Self::Semi | Self::RoundSemi => 590.0,
            Self::Bold | Self::RoundBold => 700.0,
            Self::Heavy | Self::RoundHeavy => 860.0,
            Self::Black => 1000.0,
        }
    }
    fn files(self) -> Vec<String> {
        let mac = if self.round() { "SFNSRounded.ttf" } else { "SFNS.ttf" };
        let (windows, linux) = match self.weight() {
            ..550.0 => ("segoeui.ttf", "Inter-Medium.otf"),
            ..650.0 => ("seguisb.ttf", "Inter-SemiBold.otf"),
            ..750.0 => ("segoeuib.ttf", "Inter-Bold.otf"),
            ..900.0 => ("seguibl.ttf", "Inter-ExtraBold.otf"),
            _ => ("seguibl.ttf", "Inter-Black.otf"),
        };
        let folder = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
        vec![
            format!("/System/Library/Fonts/{mac}"),
            format!("{folder}\\Fonts\\{windows}"),
            format!("/usr/share/fonts/opentype/inter/{linux}"),
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf".into(),
        ]
    }
}

struct Open {
    face: Face<'static>,
    shaper: harfrust::Font,
}

impl Open {
    fn new(font: Font) -> Self {
        let data =
            font.files().iter().find_map(|f| std::fs::read(f).ok()).expect("this computer has none of the fonts");
        // They are needed until the end anyway.
        let data: &'static [u8] = data.leak();
        let mut face = Face::parse(data, 0).expect("the font can be read");
        let shaper = harfrust::Font::new(harfrust::font::Blob::from(data), 0).expect("the font can be read");
        if !face.is_variable() {
            return Self { face, shaper };
        }
        // The Mac has every weight in one file. Large letters stand closer together.
        for (name, value) in [(b"wght", font.weight()), (b"opsz", 28.0)] {
            face.set_variation(Tag::from_bytes(name), value);
        }
        let weight = [("wght", font.weight()), ("opsz", 28.0)];
        Self { face, shaper: shaper.instance_builder().variations(weight).build() }
    }
}

struct Pen {
    to: PathBuilder,
    x: f32,
    y: f32,
}
impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.to.move_to(self.x + x, self.y + y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.to.line_to(self.x + x, self.y + y);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.to.quad_to(self.x + a, self.y + b, self.x + x, self.y + y);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.to.cubic_to(self.x + a, self.y + b, self.x + c, self.y + d, self.x + x, self.y + y);
    }
    fn close(&mut self) {
        self.to.close();
    }
}

/// A line of text that is one unit high, with y up. It starts at (0, 0).
#[derive(Clone, Debug)]
pub struct Line {
    pub shape: Shape,
    pub width: f32,
    /// How high a capital letter is.
    pub capital: f32,
}

type Lines = HashMap<(Font, String), Line>;
static MADE: LazyLock<Mutex<(HashMap<Font, Open>, Lines)>> = LazyLock::new(Mutex::default);

pub fn line(s: &str, font: Font) -> Line {
    let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
    let (fonts, lines) = &mut *made;
    if let Some(l) = lines.get(&(font, s.to_owned())) {
        return l.clone();
    }
    let f = fonts.entry(font).or_insert_with(|| Open::new(font));
    let mut b = harfrust::Buffer::new();
    b.push_str(s);
    b.guess_segment_properties();
    harfrust::shape(&harfrust::ShaperFont::new(&f.shaper), &mut b, harfrust::ShapeOptions::new())
        .expect("simple text can be set");
    // The round letters stand a little closer together.
    let units = f32::from(f.face.units_per_em());
    let closer = if font.round() { (units * 0.015) as i32 } else { 0 };
    let (mut pen, mut at) = (Pen { to: PathBuilder::new(), x: 0.0, y: 0.0 }, 0);
    for (glyph, p) in b.glyph_infos().iter().zip(b.glyph_positions()) {
        (pen.x, pen.y) = ((at + p.x_offset) as f32, p.y_offset as f32);
        f.face.outline_glyph(ttf_parser::GlyphId(glyph.glyph_id as u16), &mut pen);
        at += p.x_advance - closer;
    }
    let k = 1.0 / units;
    let l = Line {
        shape: Shape(pen.to.finish()).changed(Transform::from_scale(k, k)),
        width: at as f32 * k,
        capital: f.face.capital_height().map_or(0.7, |h| f32::from(h) * k),
    };
    lines.insert((font, s.to_owned()), l.clone());
    l
}

/// Writes text with the middle of its capitals at `at.1`. `align` is 0 for text that begins at `at.0`, 1 for text that
/// ends there.
pub fn write(c: &mut Canvas<'_>, s: &str, at: (f32, f32), size: f32, font: Font, ink: Ink, align: f32) {
    let l = line(s, font);
    let to = Transform::from_row(size, 0.0, 0.0, size, at.0 - l.width * size * align, at.1 - l.capital * size / 2.0);
    c.fill(&l.shape.changed(to), ink);
}
