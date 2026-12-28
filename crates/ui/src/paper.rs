//! Paints the settings without a window and without a graphics card, for the tests and for pictures of them.

use std::collections::HashMap;

use cat_art::canvas::{Canvas, blank};
use cat_art::{Pixmap, PremultipliedColorU8};
use cat_art::{cat, spark};
use egui::epaint::{ClippedPrimitive, ImageData, Mesh, Primitive};
use egui::{Color32, Event, FullOutput, Pos2, RawInput, Rect, TextureId, TexturesDelta, Vec2, pos2};

use crate::fonts;
use crate::model::Model;
use crate::stage::Scene;
use crate::studio::Studio;

struct Sheet {
    size: [usize; 2],
    pixels: Vec<Color32>,
}

/// A window that exists only in memory.
pub struct Paper {
    pub ctx: egui::Context,
    pub size: Vec2,
    /// Pixels per point.
    pub k: f32,
    pub time: f64,
    pub events: Vec<Event>,
    sheets: HashMap<TextureId, Sheet>,
    last: Option<FullOutput>,
}

impl Paper {
    pub fn new(size: Vec2, k: f32) -> Self {
        let ctx = egui::Context::default();
        fonts::install(&ctx);
        ctx.enable_accesskit();
        Self { ctx, size, k, time: 0.0, events: Vec::new(), sheets: HashMap::new(), last: None }
    }

    /// One frame, a sixtieth of a second later.
    pub fn frame(&mut self, show: impl FnMut(&mut egui::Ui)) {
        self.time += 1.0 / 60.0;
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events: std::mem::take(&mut self.events),
            focused: true,
            max_texture_side: Some(8192),
            ..RawInput::default()
        };
        input.viewports.entry(input.viewport_id).or_default().native_pixels_per_point = Some(self.k);
        let mut out = self.ctx.run_ui(input, show);
        self.learn(std::mem::take(&mut out.textures_delta));
        self.last = Some(out);
    }
    /// The settings, for so many frames.
    pub fn studio(&mut self, s: &mut Studio, m: &mut Model, frames: u32) {
        s.kit.pics.patience = std::time::Duration::from_secs(60);
        for _ in 0..frames {
            self.frame(|ui| s.show(ui, m));
        }
    }
    /// What a screen reader is told.
    pub fn nodes(&self) -> Vec<(egui::accesskit::NodeId, egui::accesskit::Node)> {
        let update = self.last.as_ref().and_then(|l| l.platform_output.accesskit_update.as_ref());
        update.map(|u| u.nodes.clone()).unwrap_or_default()
    }

    fn learn(&mut self, mut news: TexturesDelta) {
        for (id, d) in
            std::mem::take(&mut news.set).into_iter().flat_map(|(id, all)| all.into_iter().map(move |d| (id, d)))
        {
            let ImageData::Color(image) = d.image;
            let (size, pixels) = (image.resolution(), image.pixels());
            match d.pos {
                None => _ = self.sheets.insert(id, Sheet { size, pixels: pixels.to_vec() }),
                Some([x, y]) => {
                    let Some(s) = self.sheets.get_mut(&id) else { continue };
                    for (row, line) in pixels.chunks(size[0]).enumerate() {
                        let at = (y + row) * s.size[0] + x;
                        s.pixels[at..at + line.len()].copy_from_slice(line);
                    }
                }
            }
        }
        for id in std::mem::take(&mut news.free) {
            self.sheets.remove(&id);
        }
    }

    /// The last frame.
    pub fn picture(&self) -> Pixmap {
        let mut out = blank((self.size.x * self.k) as u32, (self.size.y * self.k) as u32);
        let Some(last) = &self.last else { return out };
        for p in self.ctx.tessellate(last.shapes.clone(), last.pixels_per_point) {
            match &p.primitive {
                Primitive::Mesh(m) => self.mesh(&mut out, m, &p),
                Primitive::Callback(c) => {
                    if let Some(s) = c.callback.downcast_ref::<Scene>() {
                        self.scene(&mut out, s, c.rect, p.clip_rect);
                    }
                }
                // Only for windows inside of windows.
                Primitive::Clear(_) => {}
            }
        }
        out
    }

    fn scene(&self, out: &mut Pixmap, s: &Scene, rect: Rect, clip: Rect) {
        let k = self.k;
        let (w, h) = ((rect.width() * k) as u32, (rect.height() * k) as u32);
        let mut p = blank(w, h);
        spark::draw(&mut p.as_mut(), &s.sparks, k, 0.0, 0.0);
        cat::draw(&mut p.as_mut(), &s.rig, s.k * k, 0.0, 0.0);
        let mut c = Canvas::new(out.as_mut());
        let inside =
            |r: Rect| cat_art::canvas::Shape::rounded(r.left() * k, r.top() * k, r.width() * k, r.height() * k, 0.1);
        c.inside(&inside(clip), |c| c.picture(p.as_ref(), rect.left() * k, rect.top() * k, w as f32, h as f32));
    }

    fn mesh(&self, out: &mut Pixmap, m: &Mesh, p: &ClippedPrimitive) {
        let Some(sheet) = self.sheets.get(&m.texture_id) else { return };
        let (w, h) = (out.width() as i32, out.height() as i32);
        let to = |v: f32, most: i32| ((v * self.k).round() as i32).clamp(0, most);
        let clip = p.clip_rect;
        let (x0, x1, y0, y1) = (to(clip.left(), w), to(clip.right(), w), to(clip.top(), h), to(clip.bottom(), h));
        let pixels = out.pixels_mut();
        for t in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| &m.vertices[i as usize]);
            let [pa, pb, pc] = [a, b, c].map(|v| pos2(v.pos.x * self.k, v.pos.y * self.k));
            let cross = |p: Pos2, q: Pos2, r: Pos2| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
            let area = cross(pa, pb, pc);
            if area == 0.0 {
                continue;
            }
            let low = |f: fn(Pos2) -> f32, from: i32| (f(pa).min(f(pb)).min(f(pc)).floor() as i32).max(from);
            let high = |f: fn(Pos2) -> f32, to: i32| (f(pa).max(f(pb)).max(f(pc)).ceil() as i32).min(to);
            for y in low(|p| p.y, y0)..high(|p| p.y, y1) {
                for x in low(|p| p.x, x0)..high(|p| p.x, x1) {
                    let at = pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let k = [cross(pb, pc, at), cross(pc, pa, at), cross(pa, pb, at)].map(|v| v / area);
                    // Pixels on an edge between two triangles belong to one of them only.
                    let sides = [(pb, pc), (pc, pa), (pa, pb)];
                    let mine = k.iter().zip(sides).all(|(k, (p, q))| {
                        let first = if area > 0.0 {
                            q.y < p.y || q.y == p.y && q.x > p.x
                        } else {
                            q.y > p.y || q.y == p.y && q.x < p.x
                        };
                        *k > 0.0 || *k == 0.0 && first
                    });
                    if !mine {
                        continue;
                    }
                    let mix = |f: fn(&egui::epaint::Vertex) -> f32| f(a) * k[0] + f(b) * k[1] + f(c) * k[2];
                    let texel = sheet.at(mix(|v| v.uv.x), mix(|v| v.uv.y));
                    let color = [
                        mix(|v| f32::from(v.color.r())),
                        mix(|v| f32::from(v.color.g())),
                        mix(|v| f32::from(v.color.b())),
                        mix(|v| f32::from(v.color.a())),
                    ];
                    let to = &mut pixels[(y * w + x) as usize];
                    let from = [0, 1, 2, 3].map(|i| texel[i] * color[i] / 255.0);
                    let old = [to.red(), to.green(), to.blue(), to.alpha()].map(f32::from);
                    let new =
                        [0, 1, 2, 3].map(|i| (from[i] + old[i] * (1.0 - from[3] / 255.0)).round().min(255.0) as u8);
                    let max = new[3];
                    if let Some(c) =
                        PremultipliedColorU8::from_rgba(new[0].min(max), new[1].min(max), new[2].min(max), max)
                    {
                        *to = c;
                    }
                }
            }
        }
    }
}

impl Sheet {
    /// Between the four nearest pixels.
    fn at(&self, u: f32, v: f32) -> [f32; 4] {
        let [w, h] = self.size;
        let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
        let get = |x: f32, y: f32| {
            let (x, y) = (x.clamp(0.0, w as f32 - 1.0) as usize, y.clamp(0.0, h as f32 - 1.0) as usize);
            self.pixels[y * w + x].to_array().map(f32::from)
        };
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let (x, y) = (x.floor(), y.floor());
        let [a, b, c, d] = [get(x, y), get(x + 1.0, y), get(x, y + 1.0), get(x + 1.0, y + 1.0)];
        [0, 1, 2, 3].map(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
    }
}
