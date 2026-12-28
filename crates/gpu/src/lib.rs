//! Draws the cat, the superheroes' powers and the settings on the graphics card, with Direct3D 11 or Metal.
//!
//! Both offer the same: a `Gpu` that draws a list of jobs into a picture, and an `Image` for the jobs to use.

#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code, reason = "there is no app for other systems"))]

use cat_core::maths::V2;
use cat_core::powers::Spark;
use cat_core::rig::RigFrame;

#[cfg(windows)]
mod d3d;
#[cfg(target_os = "macos")]
mod metal;

#[cfg(windows)]
pub use d3d::{Gpu, Image};
#[cfg(target_os = "macos")]
pub use metal::{Gpu, Image};

/// Nothing to draw with on other systems. Only the numbers for the shaders are tested there.
#[cfg(not(any(windows, target_os = "macos")))]
mod none {
    pub enum Gpu {}
    pub enum Image {}
}
#[cfg(not(any(windows, target_os = "macos")))]
pub use none::{Gpu, Image};

/// A part of the picture, in pixels, y down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn both(self, b: Self) -> Self {
        let (x, y) = (self.x.max(b.x), self.y.max(b.y));
        let (r, d) = ((self.x + self.w).min(b.x + b.w), (self.y + self.h).min(b.y + b.h));
        Self::new(x, y, (r - x).max(0), (d - y).max(0))
    }
    pub const fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }
}

/// How a world with y up is seen in an area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub area: Area,
    /// Pixels per unit.
    pub scale: f32,
    /// The point at the lower left corner of the area.
    pub at: V2,
}

/// A corner of a triangle: pixels, a place in the texture from 0 to 1, and a premultiplied colour.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

/// One thing to draw. Everything goes over what is there already.
#[derive(Clone, Copy)]
pub enum Job<'a> {
    Cat { rig: &'a RigFrame, view: View },
    Sparks { list: &'a [Spark], view: View },
    Mesh { image: &'a Image, vertices: &'a [Vertex], indices: &'a [u32], clip: Area },
}

/// A whole picture on a rectangle.
pub fn sheet(x: f32, y: f32, w: f32, h: f32, alpha: f32) -> ([Vertex; 4], [u32; 6]) {
    let color = [(alpha.clamp(0.0, 1.0) * 255.0).round() as u8; 4];
    let corner = |u: f32, v: f32| Vertex { pos: [x + w * u, y + h * v], uv: [u, v], color };
    ([corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0), corner(1.0, 1.0)], [0, 1, 2, 2, 1, 3])
}

/// The side of the squares that the cat is cut into, in units.
const SIDE: f32 = 10.0;
/// How many bytes of bones the shader has room for.
const WHO: usize = 16 * 1024;

/// One square for the vertex shader.
#[repr(C)]
#[derive(Clone, Copy)]
struct Tile {
    /// Left, top, right and bottom, in pixels.
    corners: [f32; 4],
    list: [u32; 2],
    unused: [u32; 2],
}

/// The cat, packed for the shader.
struct Packed {
    uniforms: [[f32; 4]; 17],
    tiles: Vec<Tile>,
    who: Vec<u8>,
}

fn pack(f: &RigFrame, v: &View) -> Packed {
    // Edges are smoothed over about a pixel, and colours compared with the next ones.
    let (tiles, mut who) = f.tiles(SIDE, 2.5 / v.scale);
    // Too many would mean a cat curled up into a point. Then some see all the bones that fit.
    who.resize(WHO, 0);
    let (left, bottom) = (v.area.x as f32, (v.area.y + v.area.h) as f32);
    let place = |t: &cat_core::rig::Tile| {
        let (x, y, side) = (left + (t.at.x - v.at.x) * v.scale, bottom - (t.at.y - v.at.y) * v.scale, SIDE * v.scale);
        let count = t.count.min((WHO as u32).saturating_sub(t.start));
        Tile { corners: [x, y - side, x + side, y], list: [t.start, count], unused: [0; 2] }
    };
    let u = &f.u;
    let four = |v: cat_core::maths::V4| [v.x, v.y, v.z, v.w];
    let mut uniforms = [[0.0; 4]; 17];
    let known = [
        u.view, u.head_c, u.head_f, u.head_l, u.head_u, u.fur, u.fur2, u.eye, u.pupil, u.outline, u.line, u.inner,
        u.acc, u.p1, u.p2, u.p3,
    ];
    uniforms.iter_mut().zip(known).for_each(|(to, v)| *to = four(v));
    uniforms[0][0] = v.scale;
    uniforms[16] = [left, bottom, v.at.x, v.at.y];
    Packed { uniforms, tiles: tiles.iter().map(place).collect(), who }
}

/// The part of the world that a view shows: left, bottom, width and height.
fn world(v: &View) -> [f32; 4] {
    [v.at.x, v.at.y, v.area.w as f32 / v.scale, v.area.h as f32 / v.scale]
}

/// Any plain values as bytes.
#[cfg(any(windows, target_os = "macos"))]
fn bytes<T: Copy>(list: &[T]) -> &[u8] {
    // SAFETY: only used for `repr(C)` types made of numbers without gaps, and for arrays of numbers.
    unsafe { std::slice::from_raw_parts(list.as_ptr().cast(), std::mem::size_of_val(list)) }
}
