//! The shader of the superheroes' powers, on the processor. The original is `crates/gpu/src/spark.shader`.

use cat_core::powers::Spark;
use tiny_skia::PixmapMut;

use crate::cat::{each_strip, over};

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn edge(d: f32, aa: f32) -> f32 {
    (0.5 - d / aa).clamp(0.0, 1.0)
}
/// A colour that turns white where `white` is 1, premultiplied.
fn ink(c: [f32; 3], white: [f32; 3], t: f32, al: f32) -> [f32; 4] {
    [lerp(c[0], white[0], t) * al, lerp(c[1], white[1], t) * al, lerp(c[2], white[2], t) * al, al]
}

struct Quad<'a> {
    s: &'a Spark,
    dir: (f32, f32),
    long: f32,
    pad: f32,
}

impl Quad<'_> {
    fn new(s: &Spark) -> Quad<'_> {
        let (dx, dy) = (s.ab.z - s.ab.x, s.ab.w - s.ab.y);
        let long = dx.hypot(dy);
        let r = s.shape.x.max(s.shape.y);
        let pad = if s.shape.z == 0.0 { r * 4.0 + 3.0 } else { r * 1.5 + 2.0 };
        Quad { s, dir: if long > 0.001 { (dx / long, dy / long) } else { (1.0, 0.0) }, long, pad }
    }
    /// Left, bottom, right and top.
    fn bounds(&self) -> [f32; 4] {
        let (a, out) = (self.s.ab, self.pad * (self.dir.0.abs() + self.dir.1.abs()));
        [a.x.min(a.z) - out, a.y.min(a.w) - out, a.x.max(a.z) + out, a.y.max(a.w) + out]
    }
    fn at(&self, x: f32, y: f32, aa: f32) -> Option<[f32; 4]> {
        let (px, py) = (x - self.s.ab.x, y - self.s.ab.y);
        let along = px * self.dir.0 + py * self.dir.1;
        let side = (py * self.dir.0 - px * self.dir.1).abs();
        if side > self.pad || along < -self.pad || along > self.long + self.pad {
            return None;
        }
        Some(shade(self.s, px, py, aa))
    }
}

fn shade(s: &Spark, px: f32, py: f32, aa: f32) -> [f32; 4] {
    let (r, a, col) = (s.shape.x, s.color.w, [s.color.x, s.color.y, s.color.z]);
    let kind = s.shape.z as i32;
    if kind == 0 || kind == 7 {
        let (bx, by) = (s.ab.z - s.ab.x, s.ab.w - s.ab.y);
        let t = ((px * bx + py * by) / (bx * bx + by * by).max(1e-4)).clamp(0.0, 1.0);
        let (w, d) = (lerp(s.shape.x, s.shape.y, t), (px - bx * t).hypot(py - by * t));
        if kind == 7 {
            return [edge(d - w * 0.55, aa) * a; 4];
        }
        let glow = if w >= 0.05 { 0.34 * (-d * d / (w * w * 5.0 + 2.0)).exp() } else { 0.0 };
        return ink(col, col, 0.0, edge(d - w * 1.25 - 0.5, aa).max(glow) * a);
    }
    let k = r.max(0.01);
    let (q, e, (sn, cs)) = ((px / k, py / k), aa / k, s.shape.w.sin_cos());
    let g = (q.0 * cs + q.1 * sn, -q.0 * sn + q.1 * cs);
    match kind {
        // Flame: a drop with a hot middle.
        1 => {
            let d = (q.0 * (1.0 + q.1.max(0.0) * 0.55)).hypot(q.1 * if q.1 > 0.0 { 0.78 } else { 1.0 });
            let hot = smoothstep(0.62, 0.1, q.0.hypot(q.1 + 0.22));
            ink(col, [1.0, 0.96, 0.72], hot, smoothstep(1.0, 0.72, d) * a)
        }
        // Snowflake: six arms with a dark enough edge for white pages.
        2 => {
            let sixth = std::f32::consts::FRAC_PI_3;
            let turn = g.1.atan2(g.0) / sixth + 0.5;
            let an = (turn - turn.floor() - 0.5).abs() * sixth;
            let (hx, hy) = (g.0.hypot(g.1) * an.cos(), g.0.hypot(g.1) * an.sin());
            let (nx, ny) = (hx - 0.52, hy);
            let d = (hy - 0.09).max(hx - 1.0).min(((ny - nx).abs() - 0.09).max((nx - 0.26).max(-nx)));
            let core = edge(d, e);
            ink(col, [1.0; 3], core, core.max(edge(d - 0.13, e) * 0.85) * a)
        }
        // Four-pointed star.
        3 => {
            let d = g.0.abs().sqrt() + g.1.abs().sqrt() - 1.0;
            let glow = 0.25 * (-(g.0 * g.0 + g.1 * g.1) * 5.0).exp();
            ink(col, [1.0; 3], smoothstep(-0.35, -0.75, d), edge(d, e * 1.5 + 0.02).max(glow) * a)
        }
        // Ring on the ground.
        4 => {
            let d = (q.0.hypot(q.1 / 0.5) - 0.86).abs() - 0.09;
            ink(col, col, 0.0, edge(d, e * 1.6) * a * 0.9)
        }
        // Smoke.
        5 => {
            let d = ((g.0 - 0.25).hypot(g.1 - 0.1) / 0.72)
                .min((g.0 + 0.32).hypot(g.1 - 0.08) / 0.62)
                .min(g.0.hypot(g.1 + 0.28) / 0.66);
            ink(col, col, 0.0, smoothstep(1.0, 0.55, d) * a)
        }
        // Stone.
        _ => {
            let (gx, gy) = (g.0.abs(), g.1.abs());
            let d = gx.max(gy).max((gx + gy) * 0.72) - 0.8;
            let lit = if q.1 > 0.0 { 1.12 } else { 0.85 };
            ink([0.98, 0.97, 0.95], col.map(|c| c * lit), edge(d + 0.16, e), edge(d, e) * a)
        }
    }
}

/// Draws them over the picture. (ox, oy) is the point of the world at its bottom left corner.
pub fn draw(to: &mut PixmapMut<'_>, sparks: &[Spark], scale: f32, ox: f32, oy: f32) {
    const ROWS: usize = 16;
    let (w, h) = (to.width() as usize, to.height() as usize);
    let quads: Vec<_> = sparks.iter().map(|s| (Quad::new(s), Quad::new(s).bounds())).collect();
    let aa = std::f32::consts::SQRT_2 / scale * 0.7;
    each_strip(to.data_mut(), w * 4 * ROWS, if sparks.is_empty() { 0 } else { w * h }, |i, rows| {
        for (q, b) in &quads {
            let (left, right) = (((b[0] - ox) * scale).max(0.0) as usize, ((b[2] - ox) * scale).max(0.0) as usize + 1);
            for (n, line) in rows.chunks_exact_mut(w * 4).enumerate() {
                let y = (h as f32 - (i * ROWS + n) as f32 - 0.5) / scale + oy;
                if y < b[1] || y > b[3] {
                    continue;
                }
                for x in left.min(w)..right.min(w) {
                    if let Some(c) = q.at((x as f32 + 0.5) / scale + ox, y, aa) {
                        over(&mut line[x * 4..x * 4 + 4], c);
                    }
                }
            }
        }
    });
}
