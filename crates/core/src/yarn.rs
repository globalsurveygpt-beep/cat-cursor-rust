//! A ball of yarn that lives on the screen. Drag it, throw it, or bump into it. y points up.

use crate::maths::{P2, hypot};
use crate::rng::Rng;

/// The part of a screen that windows may use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
    pub top: f64,
}

#[derive(Clone, Debug)]
pub struct Yarn {
    pub p: P2,
    v: P2,
    /// How far it has rolled, in radians.
    pub spin: f64,
    pub grabbed: bool,
    pointer: P2,
    /// Units on the screen per point: 2 on a screen that is zoomed to 200 %.
    scale: f64,
}

impl Yarn {
    pub const RADIUS: f64 = 17.0;

    /// Thrown from the pointer to a random side.
    pub fn toss(from: P2, scale: f64, rng: &mut Rng) -> Self {
        let mut vx = rng.range(380.0, 620.0) * scale;
        if rng.coin() {
            vx = -vx;
        }
        let v = P2::new(vx, rng.range(-300.0, 300.0) * scale);
        Self { p: from, v, spin: 0.0, grabbed: false, pointer: from, scale }
    }
    pub fn grab(&mut self) {
        self.grabbed = true;
        self.v = P2::default();
    }
    pub fn moving(&self) -> bool {
        self.grabbed || hypot(self.v.x, self.v.y) > 3.0
    }

    pub fn step(&mut self, dt: f64, pointer: P2, held: bool, area: &Area) {
        let (s, r) = (self.scale, Self::RADIUS * self.scale);
        let push = P2::new((pointer.x - self.pointer.x) / dt, (pointer.y - self.pointer.y) / dt);
        self.pointer = pointer;
        if self.grabbed {
            if held {
                self.v.x += (push.x - self.v.x) * 0.35;
                self.v.y += (push.y - self.v.y) * 0.35;
                self.spin -= (pointer.x - self.p.x) / r;
                self.p = pointer;
            } else {
                self.grabbed = false;
                let (speed, most) = (hypot(self.v.x, self.v.y), 1600.0 * s);
                if speed > most {
                    self.v = P2::new(self.v.x * most / speed, self.v.y * most / speed);
                }
            }
            return;
        }
        // A fast pointer kicks it away.
        let (ox, oy) = (self.p.x - pointer.x, self.p.y - pointer.y);
        let (far, speed) = (hypot(ox, oy), hypot(push.x, push.y));
        if !held && far < r + 4.0 && speed > 420.0 * s {
            let (n, kick) = (far.max(1.0), (speed * 0.45).min(700.0 * s));
            self.v.x = ox / n * kick * 0.4 + push.x / speed * kick;
            self.v.y = oy / n * kick * 0.4 + push.y / speed * kick;
        }
        self.p.x += self.v.x * dt;
        self.p.y += self.v.y * dt;
        self.spin -= self.v.x * dt / r;
        let slow = (-1.5 * dt).exp();
        self.v = P2::new(self.v.x * slow, self.v.y * slow);
        if hypot(self.v.x, self.v.y) < 3.0 {
            self.v = P2::default();
        }
        bounce(&mut self.p.x, &mut self.v.x, area.left + r, area.right - r);
        bounce(&mut self.p.y, &mut self.v.y, area.bottom + r, area.top - r);
    }
}

fn bounce(at: &mut f64, v: &mut f64, low: f64, high: f64) {
    if *at < low {
        *at = low;
        *v = v.abs() * 0.7;
    } else if *at > high {
        *at = high;
        *v = -v.abs() * 0.7;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { left: 0.0, bottom: 0.0, right: 800.0, top: 600.0 };
    const FAR: P2 = P2::new(-5000.0, 0.0);

    #[test]
    fn stays_on_the_screen_and_comes_to_rest() {
        for seed in 0..50 {
            let mut y = Yarn::toss(P2::new(400.0, 300.0), 1.0, &mut Rng::new(seed));
            assert!(y.moving());
            y.pointer = FAR;
            for _ in 0..600 {
                y.step(1.0 / 60.0, FAR, false, &SCREEN);
                assert!((17.0..=783.0).contains(&y.p.x) && (17.0..=583.0).contains(&y.p.y), "{:?}", y.p);
            }
            assert!(!y.moving(), "{y:?}");
        }
    }

    #[test]
    fn can_be_dragged_and_thrown() {
        let mut y = Yarn::toss(P2::new(400.0, 300.0), 1.0, &mut Rng::new(1));
        y.grab();
        for i in 1..=10 {
            let hand = P2::new(400.0 + 50.0 * f64::from(i), 300.0);
            y.step(1.0 / 60.0, hand, true, &SCREEN);
            assert_eq!(y.p, hand);
        }
        y.step(1.0 / 60.0, y.p, false, &SCREEN);
        assert!(!y.grabbed && y.v.x > 0.0 && y.v.x <= 1600.0, "{y:?}");
    }

    #[test]
    fn a_fast_pointer_kicks_it() {
        let mut y = Yarn { v: P2::default(), ..Yarn::toss(P2::new(400.0, 300.0), 1.0, &mut Rng::new(1)) };
        y.pointer = P2::new(370.0, 300.0);
        y.step(1.0 / 60.0, P2::new(390.0, 300.0), false, &SCREEN);
        assert!(y.v.x > 300.0, "{y:?}");
    }
}
