//! Words as outlines. The system finds the font, also for letters that the hand-written one doesn't have.

use std::cell::RefCell;
use std::collections::HashMap;

use tiny_skia::Transform;

use crate::canvas::{Canvas, Ink, Shape};
use crate::native;

/// Outlines are made at this size and then scaled.
pub(crate) const SIZE: f32 = 100.0;

thread_local! {
    static MADE: RefCell<HashMap<(String, String), Shape>> = RefCell::default();
}

/// The outline of a short text, y down.
fn outline(s: &str, code: &str) -> Shape {
    let key = (s.to_owned(), code.to_owned());
    if let Some(hit) = MADE.with_borrow(|m| m.get(&key).cloned()) {
        return hit;
    }
    let made = if s.trim().is_empty() { Shape(None) } else { native::outline(s, code) };
    MADE.with_borrow_mut(|m| {
        if m.len() > 60 {
            m.clear();
        }
        m.insert(key, made.clone());
    });
    made
}

pub fn width(s: &str, code: &str, size: f32) -> f32 {
    outline(s, code).bounds().map_or(0.0, |b| b.width() * size / SIZE)
}

/// Draws a text around a point, y up, turned a little.
#[expect(clippy::too_many_arguments, reason = "they are all short, and always used together")]
pub fn draw(c: &mut Canvas<'_>, s: &str, code: &str, at: (f32, f32), size: f32, ink: Ink, halo: bool, tilt: f32) {
    let shape = outline(s, code);
    let (Some(b), k) = (shape.bounds(), size / SIZE) else { return };
    let middle =
        Transform::from_scale(k, -k).pre_translate(-(b.left() + b.right()) / 2.0, -(b.top() + b.bottom()) / 2.0);
    let shape = shape.changed(middle);
    c.apart(|c| {
        c.shift(at.0, at.1);
        c.turn(tilt);
        if halo {
            c.line(&shape, Ink::PAPER.fade(ink.a * 0.9), size * 0.2);
        }
        c.fill(&shape, ink);
    });
}
