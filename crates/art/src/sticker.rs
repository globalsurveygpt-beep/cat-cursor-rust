//! "Picture" characters: an emoji or the user's own image with a sticker edge.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use cat_core::pose::{Act, Animator};
use cat_core::style::{Style, rgb};
use tiny_skia::{Pixmap, PixmapMut, PixmapPaint, PremultipliedColorU8, Transform};

use crate::canvas::{Canvas, Ink, Shape, blank, shrunk};
use crate::native;

/// The side of a finished sticker.
const N: u32 = 360;

static FOLDER: OnceLock<PathBuf> = OnceLock::new();
static MADE: Mutex<Option<HashMap<String, Arc<Pixmap>>>> = Mutex::new(None);

/// Where the user's own pictures are. Call it once, before anything is drawn.
pub fn pictures_in(folder: &Path) {
    let _ = FOLDER.set(folder.to_owned());
}

fn key(s: &Style) -> String {
    format!("{}|{}|{}|{}", s.emoji, s.image_file.as_deref().unwrap_or(""), s.outline, s.outline_width)
}

/// The sticker at about this many pixels, so that small ones stay sharp.
pub fn image(s: &Style, px: u32) -> Arc<Pixmap> {
    let side = [45, 64, 90, 128, 180, 256].into_iter().find(|n| *n >= px).unwrap_or(N);
    let (whole, small) = (key(s), format!("{side} {}", key(s)));
    let mut all = MADE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let all = all.get_or_insert_default();
    if let Some(hit) = all.get(&small) {
        return hit.clone();
    }
    if all.len() > 60 {
        all.clear();
    }
    let big = all.entry(whole).or_insert_with(|| Arc::new(make(s))).clone();
    let made = if side < N { Arc::new(shrunk(big.as_ref().as_ref(), side, side)) } else { big };
    all.insert(small, made.clone());
    made
}

fn make(s: &Style) -> Pixmap {
    let art = own(s).unwrap_or_else(|| native::emoji(if s.emoji.is_empty() { "🐾" } else { &s.emoji }, N, 230.0));
    let (edge, mut mask) = (rgb(&s.outline), art.clone());
    for p in mask.pixels_mut() {
        let a = p.alpha();
        let [r, g, b] = edge.map(|c| ((u16::from(c) * u16::from(a) + 127) / 255) as u8);
        *p = PremultipliedColorU8::from_rgba(r, g, b, a).expect("no colour is stronger than its alpha");
    }
    let (mut out, paint) =
        (blank(N, N), PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..PixmapPaint::default() });
    for i in 0..32u8 {
        let (y, x) = (f32::from(i) / 32.0 * std::f32::consts::TAU).sin_cos();
        let r = 10.0 * s.outline_width;
        out.draw_pixmap(0, 0, mask.as_ref(), &paint, Transform::from_translate(x * r, y * r), None);
    }
    out.draw_pixmap(0, 0, art.as_ref(), &paint, Transform::identity(), None);
    out
}

/// The user's own picture, standing on the ground. `None` if it was removed or is damaged.
fn own(s: &Style) -> Option<Pixmap> {
    // Only the name counts, so that a style from somebody else can't point anywhere else.
    let file = FOLDER.get()?.join(Path::new(s.image_file.as_ref()?).file_name()?);
    let p = native::picture(&file)?;
    let k = (300.0 / p.width() as f32).min(300.0 / p.height() as f32);
    let (w, h) = (p.width() as f32 * k, p.height() as f32 * k);
    let small = shrunk(p.as_ref(), w.ceil() as u32, h.ceil() as u32);
    let mut out = blank(N, N);
    Canvas::new(out.as_mut()).picture(small.as_ref(), 180.0 - w / 2.0, 330.0 - h, w, h);
    Some(out)
}

/// Draws the sticker as it hops along. Canvas units, y up.
pub fn draw(c: &mut Canvas<'_>, a: &Animator, s: &Style) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let (t, time, w) = (a.t, a.time, a.phase * 2.0 * PI);
    let left = if a.heading.cos() <= 0.0 { 1.0 } else { -1.0 };
    let (mut x, mut y, mut turn) = (0.0, 0.0, 0.0);
    // Width and height. Most moves keep the two in balance.
    let tall = |sy: f32| (2.0 - sy, sy);
    let size = match a.act {
        Act::Walk | Act::Drag => {
            (y, turn) = (w.sin().abs() * 9.0, w.sin() * 0.12);
            tall(1.0 + (w * 2.0).sin() * 0.05)
        }
        Act::Run => {
            (y, turn) = (w.sin().abs() * 16.0, left * 0.2 + w.sin() * 0.08);
            tall(1.0 + w.sin().abs() * 0.1)
        }
        Act::LeftPaw | Act::RightPaw | Act::BothPaws => {
            let k = if t < 0.07 { t / 0.07 } else { (1.0 - (t - 0.07) / 0.3).max(0.0) };
            turn = left * 0.18 * k;
            (1.0 + 0.2 * k, 1.0 - 0.25 * k)
        }
        Act::Fall => {
            let lies = FRAC_PI_2 * left * ((2.6 - t) * 3.0).clamp(0.0, 1.0);
            (turn, y) = if t < 0.8 { (t / 0.8 * 4.0 * PI, 8.0) } else { (lies, 0.0) };
            (1.0, 1.0)
        }
        Act::Purr => {
            (turn, x) = ((time * 12.0).sin() * 0.12, (time * 40.0).sin() * 0.8);
            (1.0, 1.0)
        }
        Act::Roll => {
            turn = a.roll_angle * left;
            (1.0, 1.0)
        }
        Act::Sleep => {
            let k = (t * 2.0).min(1.0);
            (1.0 + 0.14 * k, 1.0 - 0.28 * k + (time * 1.6).sin() * 0.03)
        }
        Act::Meow => tall(1.0 + (t.min(1.0) * PI).sin() * 0.14),
        Act::Stretch | Act::Wake => tall(1.0 - (t.min(1.0) * PI).sin() * 0.22),
        Act::Loading => {
            turn = (time * 3.0).sin() * 0.15;
            (1.0, 1.0)
        }
        Act::Play => {
            (turn, y) = (left * 0.08 + (time * 8.0).sin() * 0.1, (time * 4.0).sin().abs() * 7.0);
            tall(1.0 + (time * 8.0).sin() * 0.05)
        }
        _ => tall(1.0 + (time * 2.4).sin() * 0.025),
    };
    const D: f32 = 78.0;
    let spins = matches!(a.act, Act::Roll | Act::Fall);
    let foot = match (spins, &s.image_file) {
        (true, _) => 0.5,
        (_, None) => 0.2,
        _ => 0.08,
    };
    c.fill(&Shape::oval(122.0 + 2.0 * size.0, 58.0, 30.0 * size.0, 8.0), Ink::BLACK.fade(0.13));
    let img = image(s, (D * c.density()) as u32);
    c.apart(|c| {
        c.shift(120.0 + x, 58.0 + y + if spins { D * 0.42 } else { 0.0 });
        c.turn(turn);
        c.scale(size.0, size.1);
        c.picture(img.as_ref().as_ref(), -D / 2.0, -D * foot, D, D);
    });
}

/// The sticker in a box, for stills.
pub fn put(to: PixmapMut<'_>, s: &Style, x: f32, y: f32, side: f32) {
    let img = image(s, side as u32);
    Canvas::new(to).picture(img.as_ref().as_ref(), x, y, side, side);
}

/// An emoji in colour, in the middle of a square, without an edge.
pub fn emoji(text: &str, px: u32, size: f32) -> Pixmap {
    native::emoji(text, px, size)
}

/// Whether the system can read this picture.
pub fn opens(file: &Path) -> bool {
    native::picture(file).is_some()
}
