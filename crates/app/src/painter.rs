//! Turns what egui wants to see into jobs for the graphics card.

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

use cat_core::maths::V2;
use cat_gpu::{Area, Gpu, Image, Job, Vertex, View};
use cat_ui::egui::epaint::{ClippedPrimitive, ImageData, ImageDelta, Primitive};
use cat_ui::egui::{Rect, TextureId};
use cat_ui::stage::Scene;

#[derive(Default)]
pub struct Painter {
    images: HashMap<TextureId, (Image, [usize; 2])>,
}

/// One thing to draw, ready for the card.
pub enum Part {
    Mesh { texture: TextureId, vertices: Vec<Vertex>, indices: Vec<u32>, clip: Area },
    Scene { scene: Arc<dyn Any + Send + Sync>, cat: View, sparks: View },
}

/// A rectangle in whole pixels.
fn area(r: Rect, k: f32) -> Area {
    let [x, y, right, bottom] = [r.left(), r.top(), r.right(), r.bottom()].map(|v| (v * k).round() as i32);
    Area::new(x, y, (right - x).max(0), (bottom - y).max(0))
}

impl Painter {
    /// Takes in a new or changed picture. Do it before painting.
    pub fn learn(&mut self, gpu: &Gpu, id: TextureId, d: &ImageDelta) -> Result<(), String> {
        let ImageData::Color(image) = &d.image;
        let [w, h] = image.resolution();
        let known = self.images.get(&id).is_some_and(|(_, size)| *size == [w, h]);
        if d.pos.is_none() && !known {
            let new = gpu.image(w as u32, h as u32).map_err(|e| e.to_string())?;
            self.images.insert(id, (new, [w, h]));
        }
        let [x, y] = d.pos.unwrap_or_default();
        if let Some((to, _)) = self.images.get(&id) {
            gpu.write(to, Area::new(x as i32, y as i32, w as i32, h as i32), image.as_raw());
        }
        Ok(())
    }
    /// Do it after painting.
    pub fn forget(&mut self, id: TextureId) {
        self.images.remove(&id);
    }

    /// `k`: pixels per point.
    pub fn parts(all: Vec<ClippedPrimitive>, k: f32, screen: Area) -> Vec<Part> {
        all.into_iter()
            .filter_map(|p| {
                let clip = area(p.clip_rect, k).both(screen);
                match p.primitive {
                    _ if clip.is_empty() => None,
                    Primitive::Mesh(m) => {
                        let corner = |v: &cat_ui::egui::epaint::Vertex| Vertex {
                            pos: [v.pos.x * k, v.pos.y * k],
                            uv: [v.uv.x, v.uv.y],
                            color: v.color.to_array(),
                        };
                        let vertices = m.vertices.iter().map(corner).collect();
                        Some(Part::Mesh { texture: m.texture_id, vertices, indices: m.indices, clip })
                    }
                    Primitive::Callback(c) => {
                        let whole = area(c.rect, k);
                        let seen = whole.both(clip);
                        let scene = c.callback.downcast_ref::<Scene>()?;
                        // The world's origin is the lower left corner of the whole rectangle.
                        let view = |scale: f32| View {
                            area: seen,
                            scale,
                            at: V2::new(
                                (seen.x - whole.x) as f32 / scale,
                                (whole.y + whole.h - seen.y - seen.h) as f32 / scale,
                            ),
                        };
                        let (cat, sparks) = (view(scene.k * k), view(k));
                        (!seen.is_empty()).then(|| Part::Scene { scene: c.callback.clone(), cat, sparks })
                    }
                    // Only for windows inside of windows.
                    Primitive::Clear(_) => None,
                }
            })
            .collect()
    }
    pub fn jobs<'a>(&'a self, parts: &'a [Part]) -> Vec<Job<'a>> {
        let mut out = Vec::with_capacity(parts.len() + 1);
        for p in parts {
            match p {
                Part::Mesh { texture, vertices, indices, clip } => {
                    if let Some((image, _)) = self.images.get(texture) {
                        out.push(Job::Mesh { image, vertices, indices, clip: *clip });
                    }
                }
                Part::Scene { scene, cat, sparks } => {
                    let Some(s) = scene.downcast_ref::<Scene>() else { continue };
                    if !s.sparks.is_empty() {
                        out.push(Job::Sparks { list: &s.sparks, view: *sparks });
                    }
                    out.push(Job::Cat { rig: &s.rig, view: *cat });
                }
            }
        }
        out
    }
}
