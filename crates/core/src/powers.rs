//! What a hero leaves behind: lightning, flames, snow, stones, smoke or stars. Screen points, y up.

use std::f64::consts::PI;

use crate::maths::{P2, V4, hypot};
use crate::pose::Act;
use crate::rng::Rng;
use crate::style::{Power, Style, rgba};

/// The numbers are what the shader expects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glow {
    Bolt = 0,
    Flame,
    Flake,
    Star,
    Ring,
    Smoke,
    Rock,
    Core,
}

/// One glowing or solid thing: a line between two points with a radius at each end. Shared with the shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spark {
    /// Both points: x, y, x, y.
    pub ab: V4,
    pub color: V4,
    /// Both radii, kind, turn.
    pub shape: V4,
}

impl Spark {
    /// How far its light reaches around it.
    pub fn pad(&self) -> f32 {
        let r = self.shape.x.max(self.shape.y);
        if self.shape.z == 0.0 { r * 4.0 + 3.0 } else { r * 1.5 + 2.0 }
    }
    /// Left, bottom, right and top of everything it lights up.
    pub fn bounds(&self) -> [f32; 4] {
        let (a, out) = (self.ab, self.pad() * std::f32::consts::SQRT_2);
        [a.x.min(a.z) - out, a.y.min(a.w) - out, a.x.max(a.z) + out, a.y.max(a.w) + out]
    }
}

#[derive(Clone, Copy, Debug)]
struct Bit {
    p: P2,
    v: P2,
    age: f64,
    life: f64,
    r: f64,
    grow: f64,
    turn: f64,
    spin: f64,
    kind: Glow,
    color: V4,
    fall: f64,
    floor: f64,
}

impl Bit {
    fn new(kind: Glow, p: P2, color: V4) -> Self {
        Self {
            p,
            v: P2::default(),
            age: 0.0,
            life: 1.0,
            r: 1.0,
            grow: 0.0,
            turn: 0.0,
            spin: 0.0,
            kind,
            color,
            fall: 0.0,
            floor: f64::NEG_INFINITY,
        }
    }
}

#[derive(Clone, Debug)]
struct Arc {
    points: Vec<P2>,
    age: f64,
    life: f64,
    w: f64,
    color: V4,
}

#[derive(Clone, Copy, Debug)]
struct Step {
    p: P2,
    t: f64,
    /// It was moving fast enough here to leave a trail.
    on: bool,
}

/// What the hero is doing in this frame.
#[derive(Clone, Copy, Debug)]
pub struct HeroFrame {
    pub power: Power,
    /// Where it stands, and points per rig unit.
    pub feet: P2,
    pub k: f64,
    pub act: Act,
    pub cue: Option<Act>,
    pub paw: P2,
    /// Moves everything. The preview runs on the spot, so its trail is carried backwards instead.
    pub drift: P2,
    /// The hero is hidden: nothing new appears.
    pub quiet: bool,
}

/// How long the trail stays, in seconds.
const TRAIL: f64 = 0.34;
/// Lightning has four strands, and every strand this many kinks.
const KINKS: usize = 64;

#[derive(Clone, Debug)]
pub struct Powers {
    bits: Vec<Bit>,
    arcs: Vec<Arc>,
    trail: Vec<Step>,
    clock: f64,
    owed: f64,
    next_idle: f64,
    strands: [[f64; KINKS]; 4],
    strand_at: f64,
    kind: Power,
    rng: Rng,
}

fn faded(mut c: V4, alpha: f64) -> V4 {
    c.w = alpha as f32;
    c
}

impl Powers {
    pub fn new(seed: u64) -> Self {
        Self {
            bits: Vec::new(),
            arcs: Vec::new(),
            trail: Vec::new(),
            clock: 0.0,
            owed: 0.0,
            next_idle: 1.5,
            strands: [[0.0; KINKS]; 4],
            strand_at: 0.0,
            kind: Power::None,
            rng: Rng::new(seed),
        }
    }
    /// There is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.bits.is_empty() && self.arcs.is_empty() && !self.trail.iter().any(|s| s.on)
    }
    pub fn clear(&mut self) {
        self.bits.clear();
        self.arcs.clear();
        self.trail.clear();
    }
    fn r(&mut self, a: f64, b: f64) -> f64 {
        self.rng.range(a, b)
    }

    pub fn step(&mut self, dt: f64, s: &Style, h: &HeroFrame) {
        if h.power != self.kind {
            self.clear();
            self.kind = h.power;
        }
        self.clock += dt;
        self.age(dt, h);
        if h.power == Power::None || h.quiet {
            return;
        }
        let (k, feet) = (h.k, h.feet);
        let (main, second) = (rgba(&s.accent), rgba(&s.accessory_color));

        let last = self.trail.last().map_or(feet, |s| s.p);
        let step = P2::new(feet.x - last.x, feet.y - last.y);
        let far = hypot(step.x, step.y);
        let speed = far / dt.max(0.001) / k;
        let on = h.act == Act::Run || matches!(h.act, Act::Drag | Act::Walk) && speed > 170.0;
        self.trail.push(Step { p: feet, t: self.clock, on });
        if on && h.power != Power::Lightning && far < 600.0 {
            let gap = match h.power {
                Power::Fire => 3.2,
                Power::Shadow => 4.5,
                _ => 6.0,
            };
            self.owed += (far / k / gap + 0.25).min(16.0);
            while self.owed >= 1.0 {
                self.owed -= 1.0;
                self.shed(last, step, feet, k, main, second);
            }
        }
        // The path just run is redrawn with new kinks many times a second.
        if self.clock - self.strand_at > 0.045 {
            self.strand_at = self.clock;
            for strand in &mut self.strands {
                strand.fill_with(|| self.rng.range(-1.0, 1.0));
            }
        }

        // Tapping lets the power out.
        let body = P2::new(feet.x, feet.y + 30.0 * k);
        match h.cue {
            Some(Act::LeftPaw | Act::RightPaw) => self.burst(h.paw, k, main, second, 1.0, feet.y),
            Some(Act::BothPaws) => self.burst(h.paw, k, main, second, 1.5, feet.y),
            Some(Act::Meow | Act::Fall) => self.burst(body, k, main, second, 1.3, feet.y),
            _ => {}
        }
        // Standing still, a little of it leaks out now and then.
        if matches!(h.act, Act::Idle | Act::Sit) && self.clock > self.next_idle {
            self.leak(body, feet, k, main, second);
        }
    }

    /// Everything gets older and moves on.
    fn age(&mut self, dt: f64, h: &HeroFrame) {
        let k = h.k;
        let slow = (-2.2 * dt).exp();
        for b in &mut self.bits {
            b.age += dt;
            b.v.y -= b.fall * k * dt;
            b.p.x += (b.v.x + h.drift.x) * dt;
            b.p.y += (b.v.y + h.drift.y) * dt;
            if b.fall > 0.0 && b.p.y < b.floor {
                b.p.y = b.floor;
                b.v.y *= -0.35;
                b.v.x *= 0.6;
            }
            b.v.x *= slow;
            if b.fall == 0.0 {
                b.v.y *= slow;
            }
            b.r += b.grow * k * dt;
            b.turn += b.spin * dt;
        }
        self.bits.retain(|b| b.age < b.life && b.r > 0.0);
        let (dx, dy) = (h.drift.x * dt, h.drift.y * dt);
        for a in &mut self.arcs {
            a.age += dt;
            for p in &mut a.points {
                p.x += dx;
                p.y += dy;
            }
        }
        self.arcs.retain(|a| a.age < a.life);
        for s in &mut self.trail {
            s.p.x += dx;
            s.p.y += dy;
        }
        let clock = self.clock;
        self.trail.retain(|s| clock - s.t <= TRAIL);
    }

    /// One piece of the trail, somewhere along the last step.
    fn shed(&mut self, last: P2, step: P2, feet: P2, k: f64, main: V4, second: V4) {
        let u = self.r(0.0, 1.0);
        let at = P2::new(last.x + step.x * u + self.r(-9.0, 9.0) * k, last.y + step.y * u + self.r(8.0, 48.0) * k);
        // Ice and stone come in two kinds, one of them solid.
        let solid = match self.kind {
            Power::Ice => self.r(0.0, 1.0) < 0.55,
            Power::Quake => self.r(0.0, 1.0) < 0.35,
            _ => false,
        };
        match self.kind {
            Power::Fire => self.flame(at, k, main, second),
            Power::Ice if solid => {
                let b = Bit {
                    v: P2::new(self.r(-20.0, 20.0) * k, self.r(-25.0, 15.0) * k),
                    life: self.r(0.6, 1.1),
                    r: self.r(3.0, 6.5) * k,
                    grow: -1.0,
                    turn: self.r(0.0, 3.0),
                    spin: self.r(-2.0, 2.0),
                    ..Bit::new(Glow::Flake, at, main)
                };
                self.bits.push(b);
            }
            Power::Ice => {
                let p = P2::new(at.x, feet.y + self.r(-2.0, 5.0) * k);
                let r = self.r(4.0, 8.0) * k;
                let mist = faded(rgba("EAF8FF"), 0.55);
                self.bits.push(Bit { life: 0.9, r, grow: -4.0, ..Bit::new(Glow::Smoke, p, mist) });
            }
            Power::Quake if solid => {
                let v = P2::new(self.r(-60.0, 60.0) * k, self.r(60.0, 150.0) * k);
                let floor = feet.y + self.r(-6.0, 4.0) * k;
                self.rock(P2::new(at.x, feet.y + 3.0 * k), k, v, floor);
            }
            Power::Quake => {
                let p = P2::new(at.x, feet.y + self.r(0.0, 6.0) * k);
                let v = P2::new(self.r(-14.0, 14.0) * k, self.r(5.0, 24.0) * k);
                let r = self.r(4.0, 8.0) * k;
                let dust = faded(rgba("CBB79C"), 0.5);
                self.bits.push(Bit { v, life: 0.55, r, grow: 12.0, ..Bit::new(Glow::Smoke, p, dust) });
            }
            Power::Shadow => self.smoke(at, k, main, second),
            Power::Stars => {
                let mut b = Bit {
                    v: P2::new(self.r(-18.0, 18.0) * k, self.r(-18.0, 18.0) * k),
                    life: self.r(0.5, 1.0),
                    r: self.r(6.0, 13.0) * k,
                    grow: -7.0,
                    turn: self.r(-0.4, 0.4),
                    spin: self.r(-1.0, 1.0),
                    ..Bit::new(Glow::Star, at, main)
                };
                if self.r(0.0, 1.0) >= 0.65 {
                    b.color = second;
                }
                self.bits.push(b);
            }
            Power::None | Power::Lightning => {}
        }
    }

    fn leak(&mut self, body: P2, feet: P2, k: f64, main: V4, second: V4) {
        self.next_idle = self.clock + self.r(0.35, 1.1);
        let side = if self.rng.coin() { 1.0 } else { -1.0 };
        let at = P2::new(body.x + side * self.r(16.0, 34.0) * k, body.y + self.r(-18.0, 26.0) * k);
        match self.kind {
            Power::Lightning => {
                let end = P2::new(at.x + side * self.r(8.0, 20.0) * k, at.y + self.r(-20.0, 20.0) * k);
                let color = if self.rng.coin() { main } else { second };
                self.arc(at, end, k, 0.16, color, k);
            }
            Power::Fire => self.flame(at, k * 0.7, main, second),
            Power::Ice => {
                let v = P2::new(self.r(-6.0, 6.0) * k, -22.0 * k);
                let p = P2::new(at.x, at.y + 26.0 * k);
                let b = Bit { v, life: 1.6, r: 4.0 * k, grow: -1.5, spin: 1.0, ..Bit::new(Glow::Flake, p, main) };
                self.bits.push(b);
            }
            Power::Shadow => self.smoke(P2::new(at.x, feet.y + 6.0 * k), k * 0.8, main, second),
            Power::Stars => {
                let v = P2::new(0.0, 9.0 * k);
                let b = Bit { v, life: 0.9, r: 9.0 * k, grow: -5.0, spin: 0.8, ..Bit::new(Glow::Star, at, main) };
                self.bits.push(b);
            }
            Power::None | Power::Quake => {}
        }
    }

    fn flame(&mut self, p: P2, k: f64, a: V4, b: V4) {
        let mut bit = Bit {
            v: P2::new(self.r(-14.0, 14.0) * k, self.r(28.0, 85.0) * k),
            life: self.r(0.3, 0.62),
            r: self.r(9.0, 17.0) * k,
            grow: -20.0,
            ..Bit::new(Glow::Flame, p, a)
        };
        if self.r(0.0, 1.0) >= 0.6 {
            bit.color = b;
        }
        self.bits.push(bit);
    }
    fn smoke(&mut self, p: P2, k: f64, a: V4, b: V4) {
        let color = faded(if self.r(0.0, 1.0) < 0.7 { b } else { a }, 0.55);
        let bit = Bit {
            v: P2::new(self.r(-16.0, 16.0) * k, self.r(2.0, 26.0) * k),
            life: self.r(0.5, 0.95),
            r: self.r(9.0, 16.0) * k,
            grow: 12.0,
            turn: self.r(0.0, 6.0),
            spin: self.r(-2.0, 2.0),
            ..Bit::new(Glow::Smoke, p, color)
        };
        self.bits.push(bit);
    }
    fn rock(&mut self, p: P2, k: f64, v: P2, floor: f64) {
        let bit = Bit {
            v,
            life: self.r(0.55, 0.9),
            r: self.r(4.0, 8.0) * k,
            grow: -1.0,
            turn: self.r(0.0, 6.0),
            spin: self.r(-9.0, 9.0),
            fall: 620.0,
            floor,
            ..Bit::new(Glow::Rock, p, rgba("8B7B6B"))
        };
        self.bits.push(bit);
    }
    /// A crooked line from `a` to `b`.
    fn arc(&mut self, a: P2, b: P2, w: f64, life: f64, color: V4, k: f64) {
        const N: usize = 7;
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let l = hypot(dx, dy).max(1.0);
        let points = (0..=N).map(|i| {
            let u = i as f64 / N as f64;
            let j = if i == 0 || i == N { 0.0 } else { self.rng.range(-1.0, 1.0) * (9.0 * k).min(l * 0.2) };
            P2::new(a.x + dx * u - dy / l * j, a.y + dy * u + dx / l * j)
        });
        let points = points.collect();
        self.arcs.push(Arc { points, age: 0.0, life, w, color });
    }

    /// The power let out all at once around `p`.
    fn burst(&mut self, p: P2, k: f64, a: V4, b: V4, big: f64, floor: f64) {
        let count = |n: f64| (n * big) as usize;
        match self.kind {
            Power::Lightning => {
                self.around(count(7.0), |me, g, i| {
                    let l = me.r(26.0, 52.0) * k * big;
                    let end = P2::new(p.x + g.cos() * l, p.y + g.sin() * l * 0.75);
                    let life = me.r(0.14, 0.3);
                    me.arc(p, end, 1.5 * k, life, if i % 2 == 0 { a } else { b }, k);
                });
                self.bits.push(Bit { life: 0.22, r: 6.0 * k, grow: 130.0 * big, ..Bit::new(Glow::Ring, p, a) });
            }
            Power::Fire => self.around(count(16.0), |me, g, _| {
                me.flame(p, k, a, b);
                let v = P2::new(g.cos() * me.r(50.0, 130.0) * k * big, g.sin() * me.r(30.0, 80.0) * k * big + 35.0 * k);
                me.throw_last(v);
            }),
            Power::Ice => {
                self.around(count(8.0), |me, g, _| {
                    let l = me.r(16.0, 30.0) * k * big;
                    let points = vec![p, P2::new(p.x + g.cos() * l, p.y + g.sin() * l * 0.7)];
                    me.arcs.push(Arc { points, age: 0.0, life: 0.4, w: 2.6 * k, color: a });
                });
                self.around(count(8.0), |me, g, _| {
                    let bit = Bit {
                        v: P2::new(g.cos() * me.r(40.0, 110.0) * k, g.sin() * me.r(30.0, 80.0) * k + 20.0 * k),
                        life: 0.75,
                        r: me.r(4.0, 7.0) * k,
                        grow: -3.0,
                        spin: me.r(-4.0, 4.0),
                        ..Bit::new(Glow::Flake, p, a)
                    };
                    me.bits.push(bit);
                });
            }
            Power::Quake => {
                for (i, color) in [(0.0, a), (1.0, b)] {
                    self.bits.push(Bit {
                        life: 0.42 + i * 0.14,
                        r: (4.0 - 2.0 * i) * k + 1.0,
                        grow: (120.0 - 35.0 * i) * big,
                        ..Bit::new(Glow::Ring, p, color)
                    });
                }
                self.around(count(9.0), |me, g, _| {
                    let v = P2::new(g.cos() * me.r(50.0, 130.0) * k, me.r(110.0, 230.0) * k * big);
                    let floor = floor + me.r(-10.0, 4.0) * k;
                    me.rock(p, k, v, floor);
                });
            }
            Power::Shadow => self.around(count(12.0), |me, g, _| {
                me.smoke(p, k, a, b);
                let v = P2::new(g.cos() * me.r(40.0, 100.0) * k * big, g.sin() * me.r(25.0, 60.0) * k * big);
                me.throw_last(v);
            }),
            Power::Stars => self.around(count(12.0), |me, g, i| {
                let bit = Bit {
                    v: P2::new(g.cos() * me.r(60.0, 150.0) * k * big, g.sin() * me.r(50.0, 110.0) * k * big),
                    life: me.r(0.45, 0.8),
                    r: me.r(8.0, 15.0) * k,
                    grow: -9.0,
                    turn: me.r(-0.5, 0.5),
                    spin: me.r(-2.0, 2.0),
                    ..Bit::new(Glow::Star, p, if i % 3 == 0 { b } else { a })
                };
                me.bits.push(bit);
            }),
            Power::None => {}
        }
    }
    /// Calls `f` with `n` angles spread around a circle.
    fn around(&mut self, n: usize, mut f: impl FnMut(&mut Self, f64, usize)) {
        let off = self.r(0.0, 6.0);
        for i in 0..n {
            let g = off + i as f64 / n as f64 * 2.0 * PI + self.r(-0.2, 0.2);
            f(self, g, i);
        }
    }
    fn throw_last(&mut self, v: P2) {
        if let Some(b) = self.bits.last_mut() {
            b.v = v;
        }
    }

    /// Everything to draw, furthest back first. `k` is points per rig unit.
    pub fn sparks(&self, s: &Style, k: f64) -> Vec<Spark> {
        let mut out = Sparks::default();
        if self.kind == Power::Lightning {
            self.lightning(&mut out, rgba(&s.accent), rgba(&s.accessory_color), k);
        }
        for b in &self.bits {
            let left = (1.0 - b.age / b.life) * if b.kind == Glow::Smoke { 1.2 } else { 2.2 };
            let mut color = b.color;
            color.w *= left.min(1.0) as f32;
            out.add(b.p, b.p, b.r, b.r, color, b.kind, b.turn);
        }
        for a in &self.arcs {
            let color = faded(a.color, ((1.0 - a.age / a.life) * 1.8).min(1.0));
            let n = (a.points.len() - 1) as f64;
            for (i, ends) in a.points.windows(2).enumerate() {
                let w = |i: usize| a.w * (1.0 - i as f64 / n * 0.8);
                out.add(ends[0], ends[1], w(i), w(i + 1), color, Glow::Bolt, 0.0);
            }
        }
        out.all.append(&mut out.cores);
        out.all
    }

    /// Four crooked strands along the path just run.
    fn lightning(&self, out: &mut Sparks, main: V4, second: V4, k: f64) {
        if self.trail.len() < 3 {
            return;
        }
        // Points at even distances, so the kinks are the same size at every speed.
        let (mut path, mut carry, gap) = (Vec::<(P2, f64)>::new(), 0.0, 13.0 * k);
        for pair in self.trail.windows(2).rev() {
            let (a, b) = (pair[1], pair[0].p);
            let l = a.p.distance(b);
            if !a.on || l <= 0.01 || l >= 900.0 {
                continue;
            }
            while carry <= l && path.len() < 62 {
                let u = carry / l;
                path.push((P2::new(a.p.x + (b.x - a.p.x) * u, a.p.y + (b.y - a.p.y) * u), self.clock - a.t));
                carry += gap;
            }
            carry -= l;
        }
        if path.len() < 2 {
            return;
        }
        let left = |i: usize| (1.0 - path[i].1 / TRAIL).max(0.0);
        for (n, high) in [50.0, 34.0, 20.0, 8.0].into_iter().enumerate() {
            let kink = |of: usize, i: usize| self.strands[(n + of) % 4][i];
            let at = |i: usize| {
                let (p, out) = (path[i].0, (i as f64 / 3.0).min(1.0));
                P2::new(p.x + kink(1, i) * 6.0 * k * out, p.y + (high + kink(0, i) * 11.0 * out) * k)
            };
            for i in 0..path.len() - 1 {
                let (f, g) = (left(i), left(i + 1));
                if f <= 0.02 {
                    break;
                }
                let color = faded(if n % 2 == 0 { main } else { second }, (f * 1.6).min(1.0));
                let w = if n == 1 { 3.0 } else { 2.0 };
                out.add(at(i), at(i + 1), w * k * f, w * k * g, color, Glow::Bolt, 0.0);
                if i > 1 && kink(2, i).abs() > 0.86 {
                    let q = at(i);
                    let end = P2::new(q.x + kink(0, i + 1) * 18.0 * k, q.y + kink(3, i) * 20.0 * k);
                    out.add(q, end, 1.1 * k * f, 0.3 * k, color, Glow::Bolt, 0.0);
                }
            }
        }
    }
}

#[derive(Default)]
struct Sparks {
    all: Vec<Spark>,
    /// The white middles of the lightning go on last, so they never break at a kink.
    cores: Vec<Spark>,
}

impl Sparks {
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, a: P2, b: P2, ra: f64, rb: f64, color: V4, kind: Glow, turn: f64) {
        let ab = V4::new(a.x as f32, a.y as f32, b.x as f32, b.y as f32);
        let shape = |kind: Glow| V4::new(ra as f32, rb as f32, kind as i32 as f32, turn as f32);
        self.all.push(Spark { ab, color, shape: shape(kind) });
        if kind == Glow::Bolt {
            self.cores.push(Spark { ab, color, shape: shape(Glow::Core) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::builtins;

    #[test]
    fn every_hero_leaves_a_trail_that_goes_away() {
        let heroes: Vec<_> = builtins().into_iter().filter(|s| s.hero != Power::None).collect();
        assert_eq!(heroes.len(), 6);
        for s in heroes {
            let mut p = Powers::new(1);
            let mut h = HeroFrame {
                power: s.hero,
                feet: P2::default(),
                k: 0.72,
                act: Act::Run,
                cue: None,
                paw: P2::default(),
                drift: P2::default(),
                quiet: false,
            };
            for i in 0..30 {
                h.feet.x = f64::from(i) * 12.0;
                p.step(1.0 / 60.0, &s, &h);
            }
            assert!(!p.is_empty() && p.sparks(&s, h.k).len() > 10, "{}", s.id);
            h.quiet = true;
            for _ in 0..150 {
                p.step(1.0 / 60.0, &s, &h);
            }
            assert!(p.is_empty(), "{}", s.id);

            // A click shows something too, and without a power nothing ever does.
            (h.quiet, h.act, h.cue) = (false, Act::LeftPaw, Some(Act::LeftPaw));
            p.step(1.0 / 60.0, &s, &h);
            h.cue = None;
            let most = (0..24).map(|_| {
                p.step(1.0 / 60.0, &s, &h);
                p.sparks(&s, h.k).len()
            });
            assert!(most.max() > Some(3), "{}", s.id);
            h.power = Power::None;
            p.step(1.0 / 60.0, &s, &h);
            assert!(p.is_empty(), "{}", s.id);
        }
    }
}
