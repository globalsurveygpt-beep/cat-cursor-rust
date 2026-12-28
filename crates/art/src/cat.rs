//! The character's shader once more, on the processor. It draws the stills, and the tests compare the
//! graphics cards with it. The original is `crates/gpu/src/cat.shader`; keep the two the same.

use std::f32::consts::TAU;

use cat_core::maths::{V2, V3, V4};
use cat_core::rig::{Prim, RigFrame, Uniforms};
use tiny_skia::PixmapMut;

type C3 = [f32; 3];

fn dot2(a: V2, b: V2) -> f32 {
    a.x * b.x + a.y * b.y
}
fn dot3(a: V3, b: V3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}
fn len(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn mix(a: C3, b: C3, t: f32) -> C3 {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}
fn times(a: C3, k: f32) -> C3 {
    a.map(|x| x * k)
}
fn step(edge: f32, x: f32) -> f32 {
    if x >= edge { 1.0 } else { 0.0 }
}
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn frac(x: f32) -> f32 {
    x - x.floor()
}
fn xy(v: V4) -> V2 {
    V2::new(v.x, v.y)
}
fn xyz(v: V4) -> V3 {
    V3::new(v.x, v.y, v.z)
}
fn rgb(v: V4) -> C3 {
    [v.x, v.y, v.z]
}
/// How different two colours are.
fn apart(a: C3, b: C3) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).abs()).sum()
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k < 0.01 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}
fn cover(d: f32, aa: f32) -> f32 {
    (0.5 - d / aa).clamp(0.0, 1.0)
}
fn hash(p: V2) -> f32 {
    frac((p.x * 41.3 + p.y * 289.1).sin() * 43758.5)
}

/// What the bones have to say about one point.
struct Hit {
    /// Distance to the whole body, to its shadow, and to where a paw touches the ground.
    d: f32,
    shade: f32,
    contact: f32,
    /// Distance to the head and to the legs, and how near those are to the viewer.
    head: f32,
    head_z: f32,
    leg: f32,
    leg_z: f32,
    ears: [f32; 2],
    best: f32,
    win: usize,
    along: f32,
    normal: V3,
}

fn look(p: V2, prims: &[Prim], near: &[u8]) -> Hit {
    let mut h = Hit {
        d: 1e3,
        shade: 1e3,
        contact: 1e3,
        head: 1e3,
        head_z: -1e4,
        leg: 1e3,
        leg_z: -1e4,
        ears: [1e3; 2],
        best: -1e4,
        win: 0,
        along: 0.0,
        normal: V3::new(0.0, 0.0, 1.0),
    };
    let (mut nearest, mut near_at, mut near_t) = (1e3, 0, 0.0);
    for i in near {
        let q = &prims[*i as usize];
        let (a, b) = (xy(q.a), xy(q.b));
        let d = q.distance(p);
        h.d = smin(h.d, d, q.up.w);
        let ba = b - a;
        let t = (dot2(p - a, ba) / dot2(ba, ba).max(1e-3)).clamp(0.0, 1.0);
        let (r, z, part) = (lerp(q.a.w, q.b.w, t), lerp(q.a.z, q.b.z, t), q.info.x as i32);
        if d < nearest {
            (nearest, near_at, near_t) = (d, *i as usize, t);
        }
        if d < 0.0 {
            let off = p - V2::new(lerp(a.x, b.x, t), lerp(a.y, b.y, t));
            let up = (r * r - dot2(off, off)).max(0.0).sqrt();
            if z + up > h.best {
                (h.best, h.win, h.along) = (z + up, *i as usize, t);
                h.normal = V3::new(off.x / r, off.y / r, up / r);
            }
        }
        if part == 2 && d < h.head {
            (h.head, h.head_z) = (d, z);
        }
        if (part == 4 || part == 6) && d > 0.0 && d < h.leg {
            (h.leg, h.leg_z) = (d, z);
        }
        if part == 8 {
            let e = &mut h.ears[usize::from(q.info.w <= 0.0)];
            *e = e.min(d);
        }
        let ds = q.shadow_distance(p);
        h.shade = smin(h.shade, ds, 6.0);
        if part == 7 {
            h.contact = h.contact.min(ds);
        }
    }
    if h.best < -9e3 {
        (h.win, h.along) = (near_at, near_t);
    }
    h
}

/// Where a point is on the head: to the front, to the left, up. `round` is above 0 inside its outline.
#[derive(Clone, Copy)]
struct OnHead {
    f: f32,
    l: f32,
    u: f32,
    round: f32,
}

/// How much of the second colour the coat has here.
fn markings(u: &Uniforms, w: &Prim, part: i32, t: f32, dorsal: f32, h: OnHead, aa: f32) -> f32 {
    let (l, uu, f, on, animal) = (h.l, h.u, h.f, part == 2 && h.round > 0.0, u.p3.z);
    let wave = |x: f32| (frac(x) - 0.5).abs() * 2.0;
    let leg = part == 4 || part == 6;
    match u.p1.x as i32 {
        1 => {
            let wv = 0.04 * (dorsal * 5.0).sin();
            if part == 0 || part == 1 {
                let b = wave((t + if part == 1 { 0.1 } else { 0.0 } + wv) * 3.4);
                smoothstep(0.0, 0.12, b - lerp(1.02, 0.60, (dorsal * 0.75 + 0.55).clamp(0.0, 1.0)))
            } else if part == 9 {
                smoothstep(0.0, 0.15, wave(t * 5.5) - 0.5)
            } else if (3..=6).contains(&part) {
                smoothstep(0.0, 0.15, wave(t * 4.0 + 0.2) - 0.72) * step(0.2, t)
            } else if on {
                let mut m = 0f32;
                for k in [-1.0, 0.0, 1.0f32] {
                    let long = if k == 0.0 { 0.30 } else { 0.42 };
                    m = m.max((1.0 - smoothstep(0.03, 0.065, (l - k * 0.2).abs())) * smoothstep(long, long + 0.08, uu));
                }
                if l.abs() > 0.72 {
                    m = m.max(1.0 - smoothstep(0.03, 0.06, (uu - 0.02).abs().min((uu + 0.24).abs())));
                }
                m
            } else {
                0.0
            }
        }
        2 => match part {
            0 => smoothstep(0.12, 0.2, -dorsal - 0.1),
            1 => smoothstep(0.0, 0.1, -dorsal - 0.15),
            7 => 1.0,
            4 | 6 => smoothstep(0.72, 0.76, t),
            9 => smoothstep(0.74, 0.76, t),
            2 if on && f > 0.0 => {
                let blaze = smoothstep(0.0, 0.03, 0.10 - l.abs() - uu.max(0.0) * 0.12)
                    * step(uu, 0.7)
                    * step(-0.5, uu)
                    * if animal == 1.0 { 0.0 } else { 1.0 };
                smoothstep(0.0, 0.06, 0.50 - len(l * 0.95, uu + 0.52)).max(blaze)
            }
            12 => step(dorsal, 0.25),
            _ => 0.0,
        },
        3 => match part {
            0 => step(0.42, (t * 6.5 + 1.2).sin() * 0.7 + dorsal * 0.75),
            2 if on => step(0.0, l * 1.1 + uu * 0.55 - 0.28 + 0.06 * (uu * 9.0).sin()),
            8 => step(0.5, f32::from(w.info.w > 0.0 || animal == 4.0)),
            9 => step(0.35, t),
            5 => step(t, 0.3),
            _ => 0.0,
        },
        4 => match part {
            7..=9 | 12 => 1.0,
            4 | 6 => smoothstep(0.45, 1.0, t),
            2 if on => 1.0 - smoothstep(0.45, 0.95, len(l, uu + 0.22) + if f < 0.0 { 1.0 } else { 0.0 }),
            _ => 0.0,
        },
        5 => {
            let g = if part == 2 {
                V2::new(l * 2.6 + 7.0, uu * 2.6 + 7.0)
            } else {
                V2::new(t * 4.0 + part as f32 * 3.1, dorsal * 2.1 + 9.0)
            };
            let c = V2::new(g.x.floor(), g.y.floor());
            let (r, o) = (hash(c), V2::new(frac(g.x) - 0.5, frac(g.y) - 0.5));
            let far = (r - 0.5) * 0.3;
            if part == 7 || part == 2 && f > 0.3 && uu < 0.25 || r <= 0.3 {
                0.0
            } else {
                1.0 - smoothstep(0.2, 0.28, len(o.x - far, o.y - far))
            }
        }
        // Hero suits: an eye mask whose band goes round, or a hood that is open around the mouth.
        pat @ 6.. => {
            let edge = aa / u.head_c.w * 1.5;
            match part {
                0 | 1 | 3..=7 => 1.0,
                2 if on && f > 0.0 && pat == 6 => {
                    let brow = (uu - 0.03).abs() - 0.27 + 0.10 * l.abs() - 0.05 * smoothstep(0.12, 0.0, l.abs());
                    cover(brow.max(l.abs() - 0.93), edge)
                }
                2 if on && f > 0.0 => 1.0 - cover(len(l * 0.92, uu + 0.62) - 0.46, edge),
                2 if on && pat == 6 => 1.0 - smoothstep(0.08, 0.12, (uu - 0.03).abs()),
                2 if pat == 7 => 1.0,
                8 if pat == 7 => 1.0,
                _ if leg => 1.0,
                _ => 0.0,
            }
        }
        _ => 0.0,
    }
}

fn eyes(u: &Uniforms, mut col: C3, h: OnHead, aa: f32) -> C3 {
    let es = 0.245 * u.p2.w;
    let e = V2::new((h.l.abs() - 0.43) / es, (h.u - 0.03) / es);
    let fw = (aa / u.head_c.w / es * 1.1 / h.f.abs().max(0.3)).max(0.02);
    let (eye, pupil, fur, big, open) = (rgb(u.eye), rgb(u.pupil), rgb(u.fur), u.p3.y, u.p1.w);
    let mode = if u.p1.z < 1.0 && open < 0.25 { 2 } else { u.p1.z as i32 };
    match mode {
        0 => {
            let g = V2::new(e.x, e.y / lerp(0.4, 1.0, open));
            let r = len(g.x, g.y);
            col = mix(col, eye, cover(r - 1.0, fw));
            col = mix(col, pupil, cover(r - big, fw));
            // A glint, on the same side in both eyes.
            let glint = if big > 0.8 { 0.24 } else { 0.15 };
            mix(col, [1.0; 3], cover(len(g.x + 0.24, g.y - 0.30) - glint, fw))
        }
        3 => {
            let a = e.y.atan2(e.x) / TAU * if h.l > 0.0 { 1.0 } else { -1.0 };
            let r = len(e.x, e.y);
            let sp = (frac(r * 2.1 - a - u.view.w * 1.5) - 0.5).abs() * 2.0;
            mix(col, eye, cover(r - 1.05, fw) * smoothstep(0.35, 0.6, sp))
        }
        _ => {
            let g = V2::new(e.x, e.y * if mode == 1 { 1.0 } else { -1.0 } + 0.45);
            let arc = ((len(g.x, g.y) - 1.0).abs() - 0.17).max(-(g.y - 0.25));
            let mut ec = if apart(eye, fur) > 0.5 && big < 0.8 { eye } else { pupil };
            if apart(ec, fur) < 0.3 {
                ec = eye;
            }
            mix(col, ec, cover(arc, fw))
        }
    }
}

fn mouth_and_spinner(u: &Uniforms, mut col: C3, h: OnHead, aa: f32) -> C3 {
    let (l, uu, fa) = (h.l, h.u, aa / u.head_c.w * 1.2);
    let k = u.p2.x;
    if k > 0.03 {
        let g = V2::new(l, uu + 0.42);
        let hole = (len(g.x / 0.20, g.y / (0.30 * k)) - 1.0).max((g.y - 0.12 * k) / 0.2) * 0.2;
        col = mix(col, [0.66, 0.13, 0.18], cover(hole, fa));
        let tongue = (len(g.x / 0.13, (g.y + 0.22 * k) / 0.12) - 1.0) * 0.12;
        col = mix(col, [0.95, 0.50, 0.52], cover(hole.max(tongue), fa));
        let tooth = ((l.abs() - 0.09).abs() - 0.035 * ((g.y + 0.02) / (0.12 * k)).clamp(0.0, 1.0)).max(-g.y - 0.02);
        col = mix(col, [1.0; 3], cover(tooth.max(hole), fa) * step(0.4, k));
    }
    if u.p2.y >= 0.0 {
        let g = V2::new(l, uu - 0.52);
        let cell = (g.x.atan2(g.y) / TAU * 8.0 + 0.5).floor();
        let ca = cell / 8.0 * TAU;
        let on = frac(cell / 8.0 - u.p2.y);
        let dot = if (u.fur.x + u.fur.y + u.fur.z) * 0.33 > 0.5 { [0.1; 3] } else { [1.0; 3] };
        let d = len(g.x - ca.sin() * 0.155, g.y - ca.cos() * 0.155) - 0.036;
        col = mix(col, dot, cover(d, fa) * lerp(0.15, 1.0, on * on) * step(len(g.x, g.y), 0.3));
    }
    col
}

/// The colour at a point, premultiplied.
fn shade(p: V2, u: &Uniforms, prims: &[Prim], near: &[u8]) -> [f32; 4] {
    let aa = 1.3 / u.view.x;
    let hit = look(p, prims, near);
    let (inside, ow) = (cover(hit.d, aa), u.p1.y);
    let rim = cover(hit.d - ow, aa);
    let ground = u.p3.x * (0.85 * smoothstep(9.0, -12.0, hit.shade) + 0.75 * smoothstep(8.0, -5.0, hit.contact));
    // Keeps the white edge readable on white pages.
    let halo = 0.10 * smoothstep(ow + 3.5, ow, hit.d);
    let mut c = [0.0, 0.0, 0.0, ground.max(halo) * (1.0 - rim) + rim];
    for (to, edge) in c.iter_mut().zip(rgb(u.outline)) {
        *to = edge * rim;
    }
    if inside <= 0.0 {
        return c;
    }
    let col = coat(p, u, &prims[hit.win], &hit, aa);
    for (to, x) in c.iter_mut().zip([col[0], col[1], col[2], 1.0]) {
        *to = *to * (1.0 - inside) + x * inside;
    }
    c
}

fn coat(p: V2, u: &Uniforms, w: &Prim, hit: &Hit, aa: f32) -> C3 {
    let (part, pat, animal) = (w.info.x as i32, u.p1.x as i32, u.p3.z);
    let (t, dorsal) = (lerp(w.info.y, w.info.z, hit.along), dot3(hit.normal, xyz(w.up)));
    let (vf, vl, vu, centre, r) = (xyz(u.head_f), xyz(u.head_l), xyz(u.head_u), xy(u.head_c), u.head_c.w);
    let hq = V2::new((p.x - centre.x) / r, (p.y - centre.y) / r);
    let round = 1.0 - dot2(hq, hq);
    let hv = V3::new(hq.x, hq.y, round.max(0.0).sqrt());
    let h = OnHead { f: dot3(hv, vf), l: dot3(hv, vl), u: dot3(hv, vu), round };
    let is_head = part == 2 || part == 12;

    let mut col = rgb(u.fur);
    if part <= 9 || part == 12 {
        let m = markings(u, w, part, t, dorsal, h, aa);
        col = mix(col, rgb(u.fur2), m.clamp(0.0, 1.0));
        if pat >= 6 {
            // Boots and belt in the cape's colour.
            let ac = match part {
                7 => 1.0,
                4 | 6 => smoothstep(0.70, 0.74, t),
                0 => 1.0 - smoothstep(0.055, 0.075, (t - 0.30).abs()),
                _ => 0.0,
            };
            col = mix(col, rgb(u.acc), ac);
        }
        if animal == 1.0 && part == 7 && pat < 6 {
            col = rgb(u.inner); // fox socks
        }
        if animal == 3.0 && part == 12 {
            col = rgb(u.fur2); // bear muzzle
        }
        if part == 8 && animal != 4.0 {
            let d = hit.ears[usize::from(w.info.w <= 0.0)];
            let low = if animal == 3.0 { 1.0 } else { smoothstep(0.12, 0.5, t) };
            col = mix(col, rgb(u.inner), cover(d + 2.9, aa * 2.0) * smoothstep(0.15, 0.4, vf.z) * low);
        }
    } else if part == 10 {
        col = times(rgb(u.acc), lerp(0.86, 1.0, (hit.normal.y + 0.7).clamp(0.0, 1.0)));
    } else if part == 11 {
        col = times([0.985, 0.98, 0.96], lerp(0.9, 1.0, (hit.normal.y + 0.8).clamp(0.0, 1.0)));
    }
    if part == 11 && u.p2.z < 5.0 && u.p3.w == 1.0 {
        col = times([0.95, 0.75, 0.25], lerp(0.8, 1.05, (hit.normal.y + 0.7).clamp(0.0, 1.0)));
    }

    // Gently darker towards the ground, which gives light coats some volume.
    let low = mix([0.945, 0.925, 0.90], [1.0; 3], smoothstep(-3.0, -0.6, (p.y - centre.y) / r));
    col = [col[0] * low[0], col[1] * low[1], col[2] * low[2]];

    // Soft crease where the head or a leg overlaps the body.
    let line = rgb(u.line);
    if !is_head && part != 8 && part < 10 && hit.head_z > hit.best && hit.head > 0.0 {
        let (d, n) = ((p - centre), V2::new(-vf.x, -0.45));
        let facing = dot2(d, n) / (len(d.x, d.y) * len(n.x, n.y));
        let k = cover((hit.head - 0.5).abs() - 0.3, aa) * 0.85 * smoothstep(0.12, 0.4, vf.z);
        col = mix(col, line, k * smoothstep(-0.35, 0.75, facing));
    }
    if part < 8 && !is_head && hit.leg_z + 2.0 > hit.best && hit.leg < 2.0 {
        col = mix(col, line, cover((hit.leg - 0.4).abs() - 0.25, aa) * 0.55);
    }

    if is_head && round > 0.0 && h.f > 0.0 {
        if h.l.abs() < 1.0 {
            col = eyes(u, col, h, aa);
        }
        col = mouth_and_spinner(u, col, h, aa);
    }
    // The nose sits on the tip of the muzzle.
    if (u.p2.z > 0.0 || animal == 1.0 || animal == 4.0) && is_head && vf.z > -0.25 {
        let reach = match animal as i32 {
            1 => 1.34,
            4 => 1.36,
            3 => 1.12,
            _ => 0.97,
        };
        let long = reach > 1.05;
        let down = if long { 0.24 } else { 0.26 };
        let g = V2::new(
            (p.x - centre.x) / r - (vf.x * reach - vu.x * down),
            (p.y - centre.y) / r - (vf.y * reach - vu.y * down),
        );
        let (wide, high) = (if long { 0.15 } else { 0.085 } * vf.z.abs().max(0.55), if long { 0.11 } else { 0.06 });
        let nose = if long { [0.1, 0.07, 0.07] } else { [0.93, 0.50, 0.55] };
        col = mix(col, nose, cover((len(g.x / wide, g.y / high) - 1.0) * high, aa / r));
    }
    col
}

/// Pixels are looked at in squares of this side, each with only the bones that matter there.
const TILE: usize = 8;

/// The bones that can change anything within `reach` units of a point.
fn close(p: V2, reach: f32, f: &RigFrame) -> Vec<u8> {
    let (body, ground) = f.reach(reach);
    let matters = |q: &Prim| q.distance(p) < body || q.shadow_distance(p) < ground;
    (0u8..).zip(&f.prims).filter(|(_, q)| matters(q)).map(|(i, _)| i).collect()
}

/// Draws the character over the picture. (ox, oy) is the canvas point at its bottom left corner.
pub fn draw(to: &mut PixmapMut<'_>, f: &RigFrame, scale: f32, ox: f32, oy: f32) {
    let (w, h) = (to.width() as usize, to.height() as usize);
    let mut u = f.u;
    u.view.x = scale;
    let at = |x: f32, y: f32| V2::new(x / scale + ox, (h as f32 - y) / scale + oy);

    let strip = |top: usize, rows: &mut [u8]| {
        for x0 in (0..w).step_by(TILE) {
            let middle = at(x0 as f32 + TILE as f32 / 2.0, top as f32 + TILE as f32 / 2.0);
            // The four extra samples reach a little beyond the square.
            let near = close(middle, (TILE as f32 * 0.7072 + 1.0) / scale, f);
            if near.is_empty() {
                continue;
            }
            let see = |x: f32, y: f32| shade(at(x, y), &u, &f.prims, &near);
            for qy in (0..TILE).step_by(2) {
                for qx in (0..TILE).step_by(2) {
                    // Graphics cards measure how fast colours change on squares of two by two pixels.
                    let (x, y) = ((x0 + qx) as f32 + 0.5, (top + qy) as f32 + 0.5);
                    let q = [see(x, y), see(x + 1.0, y), see(x, y + 1.0), see(x + 1.0, y + 1.0)];
                    for (i, c) in q.into_iter().enumerate() {
                        let (px, py) = (x0 + qx + i % 2, qy + i / 2);
                        let Some(to) = rows.get_mut((py * w + px) * 4..(py * w + px + 1) * 4).filter(|_| px < w) else {
                            continue;
                        };
                        let change = |k: usize| (c[k] - q[i ^ 1][k]).abs() + (c[k] - q[i ^ 2][k]).abs();
                        let c = if (0..3).map(change).fold(0.0, f32::max) < 0.06 {
                            c
                        } else {
                            let (x, y) = (px as f32 + 0.5, (top + py) as f32 + 0.5);
                            let s = [(-0.125, -0.375), (0.375, -0.125), (-0.375, 0.125), (0.125, 0.375)]
                                .map(|(dx, dy)| see(x + dx, y + dy));
                            std::array::from_fn(|k| s.iter().map(|c| c[k]).sum::<f32>() * 0.25)
                        };
                        over(to, c);
                    }
                }
            }
        }
    };
    each_strip(to.data_mut(), w * 4 * TILE, w * h, |i, rows| strip(i * TILE, rows));
}

/// Puts a premultiplied colour over a pixel.
pub(crate) fn over(to: &mut [u8], c: [f32; 4]) {
    for (to, c4) in to.iter_mut().zip(c) {
        *to = (c4 * 255.0 + f32::from(*to) * (1.0 - c[3])).round().clamp(0.0, 255.0) as u8;
    }
}

/// Shares strips of a picture among the processor's cores. Small pictures aren't worth the trouble.
pub(crate) fn each_strip(data: &mut [u8], bytes: usize, pixels: usize, work: impl Fn(usize, &mut [u8]) + Sync) {
    let cores = std::thread::available_parallelism().map_or(1, usize::from).min(pixels / 6000 + 1).min(8);
    if cores < 2 {
        return data.chunks_mut(bytes).enumerate().for_each(|(i, s)| work(i, s));
    }
    let todo = std::sync::Mutex::new(data.chunks_mut(bytes).enumerate());
    let next = || todo.lock().expect("no strip panics").next();
    std::thread::scope(|s| {
        for _ in 0..cores {
            s.spawn(|| {
                while let Some((i, strip)) = next() {
                    work(i, strip);
                }
            });
        }
    });
}
