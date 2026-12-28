//! The bones: turns a pose and a style into rounded shapes, already projected onto the screen, for the shader.

use crate::maths::{PI, V2, V3, V4, clamp01, cos, sin};
use crate::pose::{EyeMode, Pose};
use crate::style::{Accessory, Animal, Style, rgba};

/// The canvas is 240 x 220 units, y up. The cat stands on `ORIGIN`.
pub const CANVAS: V2 = V2::new(240.0, 220.0);
pub const ORIGIN: V2 = V2::new(120.0, 58.0);
/// The shader has room for this many bones.
pub const MAX_PRIMS: usize = 100;
/// The camera looks down about 25 degrees.
const CAM_S: f32 = 0.42;
const CAM_C: f32 = 0.9075;

/// One rounded bone. The layout is shared with the shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Prim {
    /// Both ends: x, y, depth, radius.
    pub a: V4,
    pub b: V4,
    /// Shadow end points on the ground.
    pub shadow: V4,
    /// The "back of the cat" direction as the viewer sees it. w is how softly the bone blends in.
    pub up: V4,
    /// Part, start and end along the limb, which ear (1 or -1).
    pub info: V4,
}

/// Everything else the shader needs to know. The layout is shared with it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Uniforms {
    /// Pixels per unit, height in pixels, number of bones, time.
    pub view: V4,
    pub head_c: V4,
    pub head_f: V4,
    pub head_l: V4,
    pub head_u: V4,
    pub fur: V4,
    pub fur2: V4,
    pub eye: V4,
    pub pupil: V4,
    pub outline: V4,
    pub line: V4,
    pub inner: V4,
    pub acc: V4,
    /// Pattern, outline width, eye mode, how open the eyes are.
    pub p1: V4,
    /// Mouth, spinner (-1 is none), nose, eye size.
    pub p2: V4,
    /// Shadow strength, pupil size, animal, unused.
    pub p3: V4,
}

/// The numbers are what the shader expects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Body = 0,
    Neck,
    Head,
    Foreleg,
    Forelow,
    Hindleg,
    Hindlow,
    Paw,
    Ear,
    Tail,
    Acc,
    White,
    Muzzle,
}

#[derive(Clone, Debug, Default)]
pub struct RigFrame {
    pub prims: Vec<Prim>,
    pub u: Uniforms,
    /// Where the effects go: the middle of the head, above the ears, the tapping paw.
    pub head: V2,
    pub ear_top: V2,
    pub paw: V2,
    /// Lines for the "show bones" view.
    pub bones: Vec<Vec<V2>>,
}

/// Exact distance to a capsule whose ends have different radii. The shader has the same.
pub fn cone(p: V2, a: V2, b: V2, ra: f32, rb: f32) -> f32 {
    let (ba, dr, q) = (b - a, ra - rb, p - a);
    let l2 = ba.x * ba.x + ba.y * ba.y;
    let len = |x: f32, y: f32| (x * x + y * y).sqrt();
    if l2 <= dr * dr + 1e-4 {
        return (len(q.x, q.y) - ra).min(len(p.x - b.x, p.y - b.y) - rb);
    }
    let l = l2.sqrt();
    let (dx, dy) = (ba.x / l, ba.y / l);
    let (across, along) = ((dx * q.y - dy * q.x).abs(), dx * q.x + dy * q.y);
    let s = dr / l;
    let c = (1.0 - s * s).sqrt();
    let k = along * c - across * s;
    if k < 0.0 {
        len(across, along) - ra
    } else if k > c * l {
        len(across, along - l) - rb
    } else {
        across * c + along * s - ra
    }
}

/// The shadow lies on the ground, so it is as squashed as the ground is.
const SQUASH: f32 = 2.1;

impl Prim {
    /// Distance from a point to the bone, and to its shadow.
    pub fn distance(&self, p: V2) -> f32 {
        cone(p, V2::new(self.a.x, self.a.y), V2::new(self.b.x, self.b.y), self.a.w, self.b.w)
    }
    pub fn shadow_distance(&self, p: V2) -> f32 {
        let g = |x: f32, y: f32| V2::new(x, y * SQUASH);
        let (a, b) = (g(self.shadow.x, self.shadow.y), g(self.shadow.z, self.shadow.w));
        cone(g(p.x, p.y), a, b, self.a.w * 0.85, self.b.w * 0.85)
    }
}

/// A square of the canvas in which something can be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    /// Its lower left corner.
    pub at: V2,
    /// Its bones: where they start in the list, and how many there are.
    pub start: u32,
    pub count: u32,
}

impl RigFrame {
    /// How near a bone and its shadow must be to change anything within `r` units of a point.
    pub fn reach(&self, r: f32) -> (f32, f32) {
        let soft = self.prims.iter().map(|p| p.up.w).fold(0.0, f32::max);
        // The outline, the halo around it, and how far away a bone still pulls on the others.
        (r + self.u.p1.y + 4.0 + 2.0 * soft, r * SQUASH + 22.0)
    }
    /// Cuts the part of the canvas that isn't empty into squares, each with the few bones that matter there. That
    /// saves most of the work, for the graphics card as well as for the processor. `extra` is how far outside of a
    /// square its bones have to be right too.
    pub fn tiles(&self, side: f32, extra: f32) -> (Vec<Tile>, Vec<u8>) {
        let (body, ground) = self.reach(side * std::f32::consts::FRAC_1_SQRT_2 + extra);
        // Nothing is ever this far outside of the canvas.
        let (cols, rows) = ((CANVAS.x / side).ceil() as i32, (CANVAS.y / side).ceil() as i32);
        let mut near = vec![Vec::new(); (cols * rows) as usize];
        for (i, q) in self.prims.iter().enumerate() {
            let r = q.a.w.max(q.b.w);
            let mut mark = |xs: [f32; 2], ys: [f32; 2], out: V2, far: &dyn Fn(V2) -> bool| {
                let cell = |v: f32, n: i32| ((v / side).floor() as i32).clamp(0, n - 1);
                let (x0, x1) = (cell(xs[0].min(xs[1]) - out.x, cols), cell(xs[0].max(xs[1]) + out.x, cols));
                let (y0, y1) = (cell(ys[0].min(ys[1]) - out.y, rows), cell(ys[0].max(ys[1]) + out.y, rows));
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let list: &mut Vec<u8> = &mut near[(y * cols + x) as usize];
                        let middle = V2::new((x as f32 + 0.5) * side, (y as f32 + 0.5) * side);
                        if list.last() != Some(&(i as u8)) && !far(middle) {
                            list.push(i as u8);
                        }
                    }
                }
            };
            let (out, low) = (r + body, V2::new(r + ground, (r + ground) / SQUASH));
            mark([q.a.x, q.b.x], [q.a.y, q.b.y], V2::new(out, out), &|p| q.distance(p) >= body);
            mark([q.shadow.x, q.shadow.z], [q.shadow.y, q.shadow.w], low, &|p| q.shadow_distance(p) >= ground);
        }
        let (mut tiles, mut all) = (Vec::with_capacity(near.len()), Vec::with_capacity(8192));
        for (n, list) in (0..).zip(near).filter(|(_, list)| !list.is_empty()) {
            let at = V2::new((n % cols) as f32 * side, (n / cols) as f32 * side);
            tiles.push(Tile { at, start: all.len() as u32, count: list.len() as u32 });
            all.extend(list);
        }
        (tiles, all)
    }
}

/// How the cat stands and what is going on around it.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    pub heading: f32,
    pub eyes: EyeMode,
    /// How far around the waiting spinner is. Below 0 is none.
    pub spinner: f32,
    pub time: f32,
    pub shadow: f32,
    pub wind: f32,
}

impl Default for Scene {
    fn default() -> Self {
        Self { heading: -2.3, eyes: EyeMode::Open, spinner: -1.0, time: 0.0, shadow: 1.0, wind: 0.0 }
    }
}

const fn v(x: f32, y: f32, z: f32) -> V3 {
    V3::new(x, y, z)
}

pub fn project_ground(x: f32, y: f32) -> V2 {
    V2::new(x, y * CAM_S)
}
fn project(w: V3) -> V3 {
    v(w.x + ORIGIN.x, w.y * CAM_S + w.z * CAM_C + ORIGIN.y, -w.y * CAM_C + w.z * CAM_S)
}
fn ground(w: V3) -> V2 {
    V2::new(w.x + w.z * 0.24 + ORIGIN.x, (w.y - w.z * 0.02) * CAM_S + ORIGIN.y - 1.0)
}
/// Sideways out of the chest, for things worn around the neck.
fn forward(f: V3) -> V3 {
    (v(f.z, 0.0, -f.x) + v(0.001, 0.0, 0.0)).unit()
}

struct Rig<'a> {
    out: RigFrame,
    pose: &'a Pose,
    /// Cosine and sine of the heading and of both whole-body rolls.
    turn: (f32, f32),
    roll_x: (f32, f32),
    roll_y: (f32, f32),
    rolling: bool,
    /// The head's own directions (forward, left, up) and size.
    f: V3,
    l: V3,
    u: V3,
    head_size: f32,
}

/// The optional parts of a bone.
struct Bone {
    k: f32,
    up: V3,
    t0: f32,
    t1: f32,
    side: f32,
}
const PLAIN: Bone = Bone { k: 0.0, up: v(0.0, 0.0, 1.0), t0: 0.0, t1: 1.0, side: 0.0 };

pub fn build(pose: &Pose, s: &Style, scene: &Scene) -> RigFrame {
    let of = |a: f32| (cos(a), sin(a));
    let ((cy, sy), (cp, sp), (cr, sr)) = (of(pose.head_yaw), of(pose.head_pitch), of(pose.head_roll));
    let f = v(cy * cp, sy * cp, sp);
    let l0 = v(-sy, cy, 0.0);
    let u0 = f.cross(l0);
    let rig = Rig {
        out: RigFrame { prims: Vec::with_capacity(80), bones: Vec::with_capacity(8), ..RigFrame::default() },
        pose,
        turn: of(scene.heading),
        roll_x: of(pose.roll_x),
        roll_y: of(pose.roll_y),
        rolling: pose.roll_x.abs() > 0.01 || pose.roll_y.abs() > 0.01,
        f,
        l: l0 * cr + u0 * sr,
        u: u0 * cr - l0 * sr,
        head_size: s.head * 1.1,
    };
    rig.run(s, scene)
}

impl Rig<'_> {
    fn roll(&self, p: V3) -> V3 {
        if !self.rolling {
            return p;
        }
        let ((cx, sx), (cy, sy)) = (self.roll_x, self.roll_y);
        let a = v(p.x * cy + p.z * sy, p.y, -p.x * sy + p.z * cy);
        v(a.x, a.y * cx - a.z * sx, a.y * sx + a.z * cx)
    }
    fn turned(&self, q: V3) -> V3 {
        let (c, s) = self.turn;
        v(q.x * c - q.y * s, q.x * s + q.y * c, q.z)
    }
    fn world(&self, mut q: V3) -> V3 {
        const PIVOT: f32 = 23.0;
        let squash = self.pose.squash;
        q.z -= PIVOT;
        q = self.roll(q);
        q.z += PIVOT;
        q.x *= 1.0 - squash * 0.5;
        q.y *= 1.0 - squash * 0.5;
        q.z = q.z * (1.0 + squash) + self.pose.lift;
        self.turned(q)
    }
    fn view_dir(&self, d: V3) -> V3 {
        let w = self.turned(self.roll(d));
        v(w.x, w.y * CAM_S + w.z * CAM_C, -w.y * CAM_C + w.z * CAM_S)
    }
    fn flat(&self, p: V3) -> V2 {
        let q = project(self.world(p));
        V2::new(q.x, q.y)
    }
    /// A point on the head: forward, left, up.
    fn on_head(&self, f: f32, l: f32, u: f32) -> V3 {
        self.pose.head + (self.f * f + self.l * l + self.u * u) * self.head_size
    }

    fn add(&mut self, a: V3, ra: f32, b: V3, rb: f32, part: Part, bone: Bone) {
        let (wa, wb) = (self.world(a), self.world(b));
        let (ga, gb) = (ground(wa), ground(wb));
        let prim = Prim {
            a: V4::from_v3(project(wa), ra),
            b: V4::from_v3(project(wb), rb),
            shadow: V4::new(ga.x, ga.y, gb.x, gb.y),
            up: V4::from_v3(self.view_dir(bone.up), bone.k),
            info: V4::new(part as i32 as f32, bone.t0, bone.t1, bone.side),
        };
        self.out.prims.push(prim);
    }

    fn run(mut self, s: &Style, scene: &Scene) -> RigFrame {
        let pose = self.pose;
        let hs = self.head_size;
        let axis = (pose.chest - pose.hip).unit();
        let dorsal = (v(-axis.z, 0.0, axis.x) + v(0.0, 0.0, 0.001)).unit();
        let (hip_r, chest_r) = (pose.hip_r * s.chub, pose.chest_r * s.chub);
        let neck_end = pose.chest.mix(pose.head, 0.6);
        let head_r = 19.0 * hs;
        self.add(pose.hip, hip_r, pose.chest, chest_r, Part::Body, Bone { up: dorsal, ..PLAIN });
        self.add(pose.chest, chest_r * 0.92, neck_end, 13.0 * hs, Part::Neck, Bone { k: 9.0, up: dorsal, ..PLAIN });

        let up = self.u;
        let (back, front) = (self.on_head(-1.5, 0.0, 2.0), self.on_head(3.0, 0.0, -3.0));
        self.add(back, 18.0 * hs, front, 16.0 * hs, Part::Head, Bone { k: 8.0, up, ..PLAIN });
        // Length and height of the muzzle, both radii, and how softly it blends in.
        let muzzle = match s.animal {
            Animal::Fox => Some((23.0, -7.0, 10.0, 3.2, 5.0)),
            Animal::Dog => Some((19.0, -7.0, 10.0, 7.0, 5.0)),
            Animal::Bear => Some((15.0, -6.0, 9.0, 7.0, 3.0)),
            _ => None,
        };
        if let Some((far, low, ra, rb, k)) = muzzle {
            let (a, b) = (self.on_head(8.0, 0.0, -6.0), self.on_head(far, 0.0, low));
            self.add(a, ra * hs, b, rb * hs, Part::Muzzle, Bone { k, up, ..PLAIN });
        }

        self.ears(s);
        self.leg(pose.chest + v(0.0, 6.0, -3.0), pose.fl, true);
        self.leg(pose.chest + v(0.0, -6.0, -3.0), pose.fr, true);
        self.leg(pose.hip + v(-1.0, 7.0, -3.0), pose.hl, false);
        self.leg(pose.hip + v(-1.0, -7.0, -3.0), pose.hr, false);
        self.tail(s, scene.time, hip_r);
        match s.accessory {
            Accessory::None => {}
            Accessory::Collar | Accessory::Bow => self.collar(s),
            Accessory::Cape => self.cape(s, scene, dorsal, hip_r),
            Accessory::Santa => self.santa(scene.time),
        }
        self.face(s, scene, head_r);
        self.skeleton(neck_end);
        self.out
    }

    fn ears(&mut self, s: &Style) {
        let (e, back) = (s.ears, self.pose.ear_back);
        let up = self.f;
        for side in [1.0, -1.0] {
            let ear = |k, t0, t1| Bone { k, up, t0, t1, side };
            match s.animal {
                Animal::Bunny => {
                    let flop = 0.12 + back * 0.7;
                    let root = self.on_head(-1.0, side * 7.0, 11.0);
                    let mid = self.on_head(-3.0 - 18.0 * flop, side * 9.0, 12.0 + 22.0 * e);
                    let high = 10.0 + 46.0 * e * (1.0 - flop * 0.5);
                    let tip = self.on_head(-4.0 - 46.0 * flop, side * (11.0 + 6.0 * flop), high);
                    self.add(root, 6.0, mid, 7.2, Part::Ear, ear(5.0, 0.0, 0.5));
                    self.add(mid, 7.2, tip, 3.6, Part::Ear, ear(3.0, 0.5, 1.0));
                }
                Animal::Bear => {
                    let (a, b) =
                        (self.on_head(-2.0, side * 12.0, 12.0), self.on_head(-3.0 - 4.0 * back, side * 14.0, 17.0));
                    self.add(a, 7.0 * e, b, 7.0 * e, Part::Ear, ear(2.0, 0.0, 1.0));
                }
                Animal::Dog => {
                    let root = self.on_head(-2.0, side * 13.0, 12.0);
                    let mid = self.on_head(-3.0 - 6.0 * back, side * 20.0, 6.0);
                    let tip = self.on_head(-2.0 - 12.0 * back, side * 21.0, 6.0 - 15.0 * e);
                    self.add(root, 6.0, mid, 7.5 * e, Part::Ear, ear(3.0, 0.0, 0.5));
                    self.add(mid, 7.5 * e, tip, 6.0 * e, Part::Ear, ear(2.0, 0.5, 1.0));
                }
                Animal::Cat | Animal::Fox | Animal::Picture => {
                    // Two bones, wide in the middle, for a leaf shape instead of a spike.
                    let tuck = self.pose.tuck;
                    let tall = (24.0 - 6.0 * back) * e * (1.0 - tuck * 0.55);
                    let root = self.on_head(-2.0, side * 9.0, 7.0);
                    let mid = self.on_head(-2.5 - 4.0 * back, side * (11.0 + 2.0 * back), 9.0 + tall * 0.5);
                    let tip = self.on_head(-4.0 - 11.0 * back, side * (13.0 + 6.0 * back), 9.0 + tall);
                    self.add(root, 10.5, mid, 6.9, Part::Ear, ear(6.0, 0.0, 0.5));
                    self.add(mid, 6.9, tip, 1.5 + tuck * 3.0, Part::Ear, ear(5.0, 0.5, 1.0));
                }
            }
        }
    }

    /// Shoulder to knee to paw.
    fn leg(&mut self, root: V3, paw: V3, front: bool) {
        let (bend, r, upper, lower) =
            if front { (-2.0, 8.0, Part::Foreleg, Part::Forelow) } else { (4.0, 9.4, Part::Hindleg, Part::Hindlow) };
        let knee = root.mix(paw, 0.52) + v(bend, 0.0, 0.0);
        let foot = paw + v(3.2, 0.0, 0.0);
        self.add(root, r, knee, 6.7, upper, Bone { k: 6.0, t1: 0.5, ..PLAIN });
        self.add(knee, 6.7, paw, 6.0, lower, Bone { k: 4.0, t0: 0.5, ..PLAIN });
        self.add(paw, 6.2, foot, 6.0, Part::Paw, Bone { k: 2.0, ..PLAIN });
        let line = [root, knee, paw, foot].map(|p| self.flat(p)).to_vec();
        self.out.bones.push(line);
    }

    fn tail(&mut self, s: &Style, time: f32, hip_r: f32) {
        const N: usize = 18;
        let pose = self.pose;
        let mut at = pose.hip + pose.tail_base;
        let mut line = Vec::with_capacity(N + 2);
        line.extend([self.flat(pose.hip), self.flat(at)]);
        if matches!(s.animal, Animal::Bunny | Animal::Bear) {
            let part = if s.animal == Animal::Bunny { Part::White } else { Part::Tail };
            let stub = pose.hip + v(-hip_r * 0.95, 0.0, 4.0);
            self.add(stub, 7.0 * s.tail, stub + v(-1.0, 0.0, 1.0), 7.0 * s.tail, part, Bone { k: 1.0, ..PLAIN });
        } else {
            let n = N as f32;
            let length = 60.0 * s.tail * (1.0 - pose.tuck * 0.55) / n;
            let radius = |t: f32| {
                let fluff = (s.fluff - 1.0) * 4.2 * sin(PI * (0.12 + t * 0.86).min(1.0));
                5.2 - 2.2 * t + fluff + if t == 0.0 { 0.8 } else { 0.0 }
            };
            let (mut up, mut side) = (pose.tail_up, pose.tail_side);
            for i in 0..N {
                let mut next = at + v(-cos(up) * cos(side), cos(up) * sin(side), sin(up)) * length;
                if !self.rolling {
                    next.z = next.z.max(4.5);
                }
                let (t0, t1) = (i as f32 / n, (i + 1) as f32 / n);
                let bone = Bone { k: if i == 0 { 7.0 } else { 1.5 }, up: v(-1.0, 0.0, 0.0), t0, t1, side: 0.0 };
                self.add(at, radius(t0), next, radius(t1), Part::Tail, bone);
                at = next;
                line.push(self.flat(at));
                // Curls more towards the tip, with a slow wave running down it.
                let w = i as f32 / (n - 1.0);
                let share = 7.0 / n * (0.55 + 0.9 * w);
                up += pose.tail_curl * 1.16 * share;
                side += (pose.tail_side_curl + pose.tail_wave * sin(time * 3.2 - w * 3.4)) * share;
            }
        }
        self.out.bones.push(line);
    }

    /// A ring of ten bones around `n`, tilted so that `fw` points out of the chest.
    fn ring(&mut self, n: V3, fw: V3, r: f32, thick: f32) {
        let mut prev = n + fw * (r * 0.9);
        for i in 1..=10 {
            let a = i as f32 / 10.0 * 2.0 * PI;
            let q = n + (fw * (cos(a) * 0.9) + v(0.0, 1.0, 0.0) * sin(a)) * r;
            self.add(prev, thick, q, thick, Part::Acc, PLAIN);
            prev = q;
        }
    }

    /// A collar with a bell, or a bow tie.
    fn collar(&mut self, s: &Style) {
        let pose = self.pose;
        let n = pose.chest.mix(pose.head, 0.42);
        let f = (pose.head - pose.chest).unit();
        let (fw, r) = (forward(f), 12.6 * s.chub.max(self.head_size));
        self.ring(n, fw, r, 2.6);
        let c = n + fw * (r + 2.5) - f;
        if s.accessory == Accessory::Collar {
            self.add(c - f * 2.5, 4.0, c - f * 3.0, 4.0, Part::White, PLAIN);
        } else {
            for y in [1.0, -1.0] {
                self.add(c + v(0.0, y, 0.0), 1.6, c + v(0.0, y * 8.5, 0.0) + f * 0.5, 5.0, Part::Acc, PLAIN);
            }
            self.add(c + fw * 2.0, 2.6, c + fw * 2.0, 2.5, Part::White, PLAIN);
        }
    }

    /// Three soft strands from the shoulders, close enough to read as one cloth.
    fn cape(&mut self, s: &Style, scene: &Scene, dorsal: V3, hip_r: f32) {
        let (pose, wind) = (self.pose, scene.wind);
        let back = (pose.hip - pose.chest).unit();
        let n = pose.chest.mix(pose.head, 0.3);
        for y in [0.0, -1.0, 1.0] {
            let flap = sin(scene.time * (4.0 + 13.0 * wind) + y * 1.3) * (0.6 + 4.4 * wind);
            let a = n + v(-3.0, y * 7.0, 3.0);
            let b = pose.chest.mix(pose.hip, 0.55) + dorsal * (hip_r + 1.5 + 5.0 * wind) + v(0.0, y * 9.0, flap * 0.4);
            let mut c =
                pose.hip + dorsal * (hip_r + 0.5 + 9.0 * wind) + back * (6.0 + 10.0 * wind) + v(0.0, y * 12.0, flap);
            let hanging = v(-5.0, y * 2.0, -14.0);
            let mut d = c + hanging.mix(v(-19.0, y * 3.0, 3.0) + v(0.0, 0.0, -flap * 1.7), wind);
            if !self.rolling {
                c.z = c.z.max(7.0);
                d.z = d.z.max(5.0);
            }
            for (a, ra, b, rb) in [(a, 5.0, b, 5.5), (b, 5.5, c, 6.0), (c, 6.0, d, 5.0)] {
                self.add(a, ra, b, rb, Part::Acc, Bone { k: 3.0, ..PLAIN });
            }
        }
        let fw = forward((pose.head - pose.chest).unit());
        self.ring(pose.chest.mix(pose.head, 0.4), fw, 12.4 * s.chub.max(self.head_size), 2.8);
    }

    fn santa(&mut self, time: f32) {
        let tilt = sin(time * 2.0) * 2.0;
        let mut prev = self.on_head(1.0, 12.5, 14.5);
        for i in 1..=10 {
            let a = i as f32 / 10.0 * 2.0 * PI;
            let q = self.on_head(1.0 + 10.0 * -sin(a), 12.5 * cos(a), 14.5);
            self.add(prev, 3.6, q, 3.6, Part::White, PLAIN);
            prev = q;
        }
        let (root, bend) = (self.on_head(0.0, 0.0, 17.0), self.on_head(-5.0, 4.0, 33.0));
        let tip = self.on_head(-12.0, 14.0 + tilt, 34.0);
        let (ball, end) = (self.on_head(-13.0, 18.0 + tilt, 30.0), self.on_head(-13.0, 18.0 + tilt, 30.1));
        self.add(root, 11.5, bend, 5.5, Part::Acc, PLAIN);
        self.add(bend, 5.5, tip, 2.6, Part::Acc, Bone { k: 1.0, ..PLAIN });
        self.add(ball, 4.8, end, 4.8, Part::White, PLAIN);
    }

    /// The face, colours and switches for the shader, and where the effects go.
    fn face(&mut self, s: &Style, scene: &Scene, head_r: f32) {
        let pose = self.pose;
        let c = project(self.world(self.on_head(1.2, 0.0, 0.0)));
        let fur = rgba(&s.fur);
        // Creases are drawn lighter on dark coats and darker on light ones.
        let dark = fur.x * 0.3 + fur.y * 0.59 + fur.z * 0.11 < 0.25;
        let line = |x: f32| if dark { x + (1.0 - x) * 0.26 } else { x * 0.72 };
        self.out.u = Uniforms {
            view: V4::new(0.0, 0.0, self.out.prims.len() as f32, scene.time),
            head_c: V4::from_v3(c, head_r),
            head_f: V4::from_v3(self.view_dir(self.f), 0.0),
            head_l: V4::from_v3(self.view_dir(self.l), 0.0),
            head_u: V4::from_v3(self.view_dir(self.u), 0.0),
            fur,
            fur2: rgba(&s.fur2),
            eye: rgba(&s.eye),
            pupil: rgba(&s.pupil),
            outline: rgba(&s.outline),
            line: V4::new(line(fur.x), line(fur.y), line(fur.z), 1.0),
            inner: rgba(&s.inner),
            acc: rgba(&s.accessory_color),
            p1: V4::new(s.pattern as i32 as f32, 3.4 * s.outline_width, scene.eyes as i32 as f32, pose.eye_open),
            p2: V4::new(pose.mouth, scene.spinner, if s.nose { 1.0 } else { 0.0 }, s.eye_size),
            p3: V4::new(0.17 * scene.shadow, s.pupil_size, s.animal as i32 as f32, 0.0),
        };
        let (left, right) = (self.flat(self.on_head(-4.0, 13.0, 38.0)), self.flat(self.on_head(-4.0, -13.0, 38.0)));
        self.out.head = V2::new(c.x, c.y);
        self.out.ear_top = V2::new(c.x, left.y.max(right.y));
        // Whichever paw is in front.
        let lead = clamp01((pose.fr.x - pose.fl.x) / 12.0 + 0.5);
        self.out.paw = self.flat(pose.fl.mix(pose.fr, lead) + v(5.0, 0.0, -4.0));
    }

    fn skeleton(&mut self, neck_end: V3) {
        let p = self.pose;
        let spine = [p.hip, p.hip.mix(p.chest, 0.5), p.chest, neck_end, p.head];
        self.out.bones.push(spine.map(|q| self.flat(q)).to_vec());
        for side in [1.0, -1.0] {
            let ear = [p.head, self.on_head(-2.0, side * 9.0, 14.0), self.on_head(-4.0, side * 13.0, 36.0)];
            self.out.bones.push(ear.map(|q| self.flat(q)).to_vec());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::builtins;

    #[test]
    fn every_character_fits_the_shader() {
        for s in builtins() {
            for accessory in Accessory::ALL {
                let s = Style { accessory: *accessory, ..s.clone() };
                let f = build(&Pose::REST, &s, &Scene::default());
                assert!(f.prims.len() <= MAX_PRIMS, "{}: {}", s.id, f.prims.len());
                assert_eq!(f.u.view.z, f.prims.len() as f32);
            }
        }
        assert_eq!((size_of::<Prim>(), size_of::<Uniforms>()), (80, 256));
    }
}
