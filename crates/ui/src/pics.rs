//! Our own small drawings. Each one is painted once by `cat_art`, and again only when it has to look different.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

use cat_art::Pixmap;
use cat_art::canvas::{Canvas, blank};
use egui::{Color32, ColorImage, Id, Pos2, Rect, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2};

struct Made {
    what: u64,
    texture: TextureHandle,
    used: u64,
}

/// Drawings by the place they are shown in.
pub struct Pics {
    made: HashMap<Id, Made>,
    frame: u64,
    /// How long larger pictures may take in one frame. The rest follow in the next ones.
    pub patience: Duration,
    spent: Duration,
}

impl Default for Pics {
    fn default() -> Self {
        Self { made: HashMap::new(), frame: 0, patience: Duration::from_millis(12), spent: Duration::ZERO }
    }
}

pub fn texture(p: &Pixmap) -> ColorImage {
    ColorImage::from_rgba_premultiplied([p.width() as usize, p.height() as usize], p.data())
}

const LINEAR: TextureOptions = TextureOptions::LINEAR;

impl Pics {
    /// Call it once for every frame. Whatever wasn't shown for a while is forgotten.
    pub fn next(&mut self) {
        (self.frame, self.spent) = (self.frame + 1, Duration::ZERO);
        let old = self.frame.saturating_sub(300);
        if self.frame.is_multiple_of(100) {
            self.made.retain(|_, m| m.used >= old);
        }
    }

    /// Shows a drawing. `what` is everything that it depends on. It is drawn in points, y down.
    pub fn draw(&mut self, ui: &Ui, slot: Id, rect: Rect, what: impl Hash, draw: impl FnOnce(&mut Canvas<'_>)) {
        self.show(ui, slot, rect, what, true, |w, h, k| {
            let mut p = blank(w, h);
            let mut c = Canvas::new(p.as_mut());
            c.scale(k, k);
            draw(&mut c);
            p
        });
    }

    /// Shows a picture that takes longer, such as a cat. It may appear a few frames later.
    pub fn picture(&mut self, ui: &Ui, slot: Id, rect: Rect, what: impl Hash, make: impl FnOnce(u32) -> Pixmap) {
        self.show(ui, slot, rect, what, false, |w, _, _| make(w));
    }

    fn show(
        &mut self,
        ui: &Ui,
        slot: Id,
        rect: Rect,
        what: impl Hash,
        now: bool,
        make: impl FnOnce(u32, u32, f32) -> Pixmap,
    ) {
        let k = ui.pixels_per_point();
        let size = (rect.size() * k).round().max(Vec2::splat(1.0));
        let (w, h) = (size.x as u32, size.y as u32);
        let mut hash = DefaultHasher::new();
        (what, w, h).hash(&mut hash);
        let what = hash.finish();

        let known = self.made.get(&slot).is_some_and(|m| m.what == what);
        if !known {
            if !now && self.spent > self.patience {
                ui.ctx().request_repaint();
            } else {
                let began = Instant::now();
                let image = texture(&make(w, h, k));
                match self.made.get_mut(&slot) {
                    Some(m) => {
                        m.texture.set(image, LINEAR);
                        m.what = what;
                    }
                    None => {
                        let texture = ui.ctx().load_texture("drawing", image, LINEAR);
                        self.made.insert(slot, Made { what, texture, used: 0 });
                    }
                }
                self.spent += began.elapsed();
            }
        }
        if let Some(m) = self.made.get_mut(&slot) {
            m.used = self.frame;
            // On whole pixels, so that nothing gets blurred.
            let at = (rect.min.to_vec2() * k).round() / k;
            let place = Rect::from_min_size(at.to_pos2(), size / k);
            ui.painter().image(m.texture.id(), place, WHOLE, Color32::WHITE);
        }
    }
}

const WHOLE: Rect = Rect { min: Pos2::ZERO, max: pos2(1.0, 1.0) };

/// A square around a point.
pub fn square(middle: Pos2, side: f32) -> Rect {
    Rect::from_center_size(middle, vec2(side, side))
}
