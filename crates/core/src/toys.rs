//! What the character plays with when it is left alone.

use crate::maths::{PI, V3, cos, frac, sin, smooth};
use crate::named::named;
use crate::pose::Pose;
use crate::rng::Rng;

named! {
    Plaything { None = "none", Any = "any", Yarn = "yarn", Mouse = "mouse", Feather = "feather", Fish = "fish" }
}

/// Where a toy is, in cat space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub p: V3,
    pub turn: f32,
    pub back: bool,
}

/// How long one round with the mouse and with the fish takes, in seconds.
const MOUSE: f32 = 5.6;
const FISH: f32 = 6.4;

const fn v(x: f32, y: f32, z: f32) -> V3 {
    V3::new(x, y, z)
}

/// One tap of the ball: from which side, how far along, and whether it flies up this time.
fn bat(t: f32) -> (f32, f32, bool) {
    let c = t / 0.75;
    let n = c as i32;
    (if n % 2 == 0 { 1.0 } else { -1.0 }, frac(c), n % 5 == 4)
}

impl Plaything {
    pub const REAL: [Self; 4] = [Self::Yarn, Self::Mouse, Self::Feather, Self::Fish];

    /// The toy to bring out. `Any` is a surprise.
    pub fn pick(self, rng: &mut Rng) -> Self {
        match self {
            Self::Any => rng.pick(&Self::REAL),
            Self::None => Self::Yarn,
            toy => toy,
        }
    }

    /// Where the toy is after `t` seconds of play. The cat's pose follows the same clock.
    pub fn at(self, t: f32) -> Spot {
        let mut s = Spot::default();
        match self {
            Self::Mouse => {
                let u = t % MOUSE;
                let g = 2.0 * PI * smooth(u / 2.8);
                s.p = v(48.0 + 7.0 * sin(2.0 * g), 22.0 * sin(g), 5.0);
                s.back = u < 2.8 && cos(g) < 0.0;
                if u > 3.1 && u < 4.6 {
                    s.p.y = sin(t * 42.0) * 0.7;
                    s.turn = sin(t * 31.0) * 0.05;
                }
            }
            Self::Feather => {
                s.p = v(37.0 + 3.0 * sin(t * 2.3), 15.0 * sin(t * 1.9), 47.0 + 9.0 * sin(t * 3.1));
                s.turn = 0.45 * sin(t * 1.9 + 1.2) + 0.12 * sin(t * 9.0);
            }
            Self::Fish => {
                let u = t % FISH;
                let (floor, held) = (v(42.0, 0.0, 6.0), v(-1.0, 0.0, 53.0));
                if u < 2.1 {
                    let q = frac(u / 0.7);
                    let hop = 4.0 * q * (1.0 - q);
                    s.p = floor + v(0.0, 0.0, 13.0 * hop);
                    s.turn = sin(q * 2.0 * PI) * 0.5;
                } else if u < 5.4 {
                    let (k, shake) = (smooth((u - 2.1) / 0.4), sin(t * 15.0));
                    s.p = floor.mix(held, k) + v(0.0, shake * 0.8 * k, shake * 1.2 * k + 10.0 * sin(k * PI));
                    s.turn = k * (0.25 + shake * 0.09);
                } else {
                    let k = smooth((u - 5.4) / 0.5);
                    s.p = held.mix(floor, k) + v(0.0, 0.0, 10.0 * sin(k * PI));
                    s.turn = (1.0 - k) * 0.25;
                }
            }
            Self::None | Self::Any | Self::Yarn => {
                let (side, q, high) = bat(t);
                let e = 1.0 - (1.0 - q) * (1.0 - q);
                let up = if high { 34.0 } else { 4.0 };
                s.p = v(42.0, side * 12.0 * (1.0 - 2.0 * e), 8.5 + up * 4.0 * q * (1.0 - q));
                s.turn = -s.p.y / 8.5;
            }
        }
        s
    }

    /// The pose that goes with the toy.
    pub(crate) fn pose(self, p: &mut Pose, t: f32) {
        let V3 { y, z, .. } = self.at(t).p;
        p.tail_base = v(-13.0, 0.0, -4.0);
        p.tail_up = 0.35;
        p.tail_curl = 0.1;
        p.tail_side = sin(t * 5.0) * 0.6;
        p.tail_side_curl = sin(t * 5.0 - 0.9) * 0.12;
        match self {
            Self::Mouse => hunt(p, t, y),
            Self::Feather => swat(p, t, y, z),
            Self::Fish => {
                let u = t % FISH;
                crouch(p);
                if u < 2.1 {
                    let (q, left) = (frac(u / 0.7), (u / 0.7) as i32 % 2 == 0);
                    let side = if left { 1.0 } else { -1.0 };
                    p.head.z += (z - 6.0) * 0.35;
                    p.head_pitch = -0.3 + (z - 6.0) * 0.025;
                    let paw = if q < 0.25 {
                        v(38.0, 3.0 * side, 9.0)
                    } else {
                        v(28.0, 7.0 * side, 5.0 + 14.0 * smooth((q - 0.6) / 0.3))
                    };
                    *(if left { &mut p.fl } else { &mut p.fr }) = paw;
                } else if u < 5.4 {
                    hug(p, t);
                }
            }
            Self::None | Self::Any | Self::Yarn => {
                let (side, q, high) = bat(t);
                crouch(p);
                p.head.y = y * 0.3;
                p.head_yaw = y * 0.035;
                p.head_roll = -y * 0.008;
                if high {
                    p.head.z += (z - 8.0) * 0.3;
                    p.head_pitch += (z - 8.0) * 0.022;
                }
                let hit = v(36.0, side * (12.0 - 10.0 * (q / 0.25).min(1.0)), 11.0);
                let wait = v(30.0, -side * 13.0, 7.0 + 11.0 * smooth((q - 0.45) / 0.3));
                let (near, far) = if side > 0.0 { (&mut p.fl, &mut p.fr) } else { (&mut p.fr, &mut p.fl) };
                if q < 0.35 {
                    *near = hit;
                }
                if q > 0.45 {
                    *far = wait;
                }
            }
        }
    }

    /// The moments when it closes its eyes with joy.
    pub fn happy(self, t: f32) -> bool {
        match self {
            Self::Mouse => t % MOUSE > 3.2 && t % MOUSE < 4.6,
            Self::Fish => t % FISH > 2.6 && t % FISH < 5.3,
            _ => false,
        }
    }
}

fn crouch(p: &mut Pose) {
    p.hip = v(-11.0, 0.0, 18.0);
    p.chest = v(6.0, 0.0, 30.0);
    p.head = v(17.0, 0.0, 50.0);
    p.hip_r = 18.0;
    p.chest_r = 14.0;
    p.head_pitch = -0.22;
    p.fl = v(19.0, 7.0, 5.0);
    p.fr = v(19.0, -7.0, 5.0);
    p.hl = v(-1.0, 11.0, 5.0);
    p.hr = v(-1.0, -11.0, 5.0);
}

/// The wind-up mouse: stalk it, jump, hold it down, let it go.
fn hunt(p: &mut Pose, t: f32, y: f32) {
    let u = t % MOUSE;
    p.tail_base = v(-11.0, 0.0, 5.0);
    p.tail_up = 1.0;
    if u < 2.8 {
        // Low in front, back end wiggling.
        let w = if u > 1.7 { 1.0 } else { 0.3 };
        p.hip = v(-15.0, sin(t * 17.0) * 2.6 * w, 33.0);
        p.chest = v(9.0, 0.0, 20.0);
        p.head = v(20.0, y * 0.22, 35.0);
        p.head_pitch = -0.12;
        p.head_yaw = y * 0.034;
        p.fl = v(25.0, 6.0, 5.0);
        p.fr = v(25.0, -6.0, 5.0);
        p.tail_side = sin(t * 9.0) * 0.5;
    } else if u < 3.1 {
        p.lift = 15.0 * sin((u - 2.8) / 0.3 * PI);
        p.squash = 0.07;
        p.hip = v(-10.0, 0.0, 35.0);
        p.chest = v(15.0, 0.0, 33.0);
        p.head = v(28.0, 0.0, 49.0);
        p.head_pitch = -0.25;
        p.fl = v(36.0, 6.0, 20.0);
        p.fr = v(36.0, -6.0, 20.0);
    } else if u < 4.6 {
        let b = sin(t * 12.0) * 1.3;
        p.hip = v(-13.0, 0.0, 36.0);
        p.chest = v(15.0, 0.0, 21.0);
        p.head = v(25.0, 0.0, 38.0 + b);
        p.head_pitch = -0.3 + b * 0.04;
        p.head_roll = sin(t * 6.0) * 0.12;
        p.fl = v(42.0, 6.0, 7.0);
        p.fr = v(42.0, -6.0, 7.0);
        p.squash = if u < 3.25 { -0.1 } else { 0.0 };
        p.tail_side = sin(t * 11.0) * 0.5;
    } else {
        p.hip = v(-14.0, 0.0, 28.0);
        p.chest = v(6.0, 0.0, 29.0);
        p.head = v(17.0, 0.0, 51.0);
        p.head_roll = 0.2;
        p.head_pitch = -0.1;
        p.fl = v(24.0, 7.0, 5.0);
        p.fr = v(20.0, -7.0, 5.0);
    }
}

/// The feather: swat at it with one paw, and jump for it every fourth time.
fn swat(p: &mut Pose, t: f32, y: f32, z: f32) {
    let c = t / 0.7;
    let (q, jump, left) = (frac(c), c as i32 % 4 == 3, y > 0.0);
    p.hip = v(-9.0, 0.0, 18.0);
    p.chest = v(3.0, 0.0, 38.0);
    p.head = v(9.0, y * 0.18, 63.0);
    p.hip_r = 18.0;
    p.chest_r = 14.0;
    p.fl = v(13.0, 6.0, 5.0);
    p.fr = v(13.0, -6.0, 5.0);
    p.hl = v(3.0, 11.0, 5.0);
    p.hr = v(3.0, -11.0, 5.0);
    p.head_yaw = y * 0.03;
    p.head_pitch = 0.1 + (z - 47.0) * 0.02;
    p.head_roll = y * 0.01;
    if jump && q < 0.6 {
        let k = sin(q / 0.6 * PI);
        p.lift = 9.0 * k;
        p.hip.z += 8.0 * k;
        p.squash = 0.06 * k;
        p.fl = v(31.0, y + 5.0, z - 8.0);
        p.fr = v(31.0, y - 5.0, z - 8.0);
    } else {
        let paw = if q < 0.45 {
            v(30.0, y, z - 6.0 + 6.0 * cos(q / 0.45 * PI))
        } else {
            v(23.0, if left { 8.0 } else { -8.0 }, 27.0)
        };
        *(if left { &mut p.fl } else { &mut p.fr }) = paw;
    }
}

/// The plush fish: on its back, hugging and kicking.
fn hug(p: &mut Pose, t: f32) {
    let k = sin(t * 15.0) * 6.0;
    p.hip_r = Pose::REST.hip_r;
    p.chest_r = Pose::REST.chest_r;
    p.roll_x = PI * 0.92;
    p.lift = 2.0;
    p.hip = v(-16.0, 0.0, 33.0);
    p.chest = v(12.0, 0.0, 34.0);
    p.head = v(31.0, 0.0, 33.0);
    p.head_pitch = -0.6;
    p.head_yaw = 0.3;
    p.fl = v(13.0, 9.0, -4.0);
    p.fr = v(13.0, -9.0, -4.0);
    p.hl = v(-15.0 + k, 7.0, -2.0);
    p.hr = v(-15.0 - k, -7.0, -2.0);
    p.tail_up = 0.0;
    p.tail_curl = 0.03;
    p.tail_base = v(-13.0, 0.0, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::{Act, Animator};

    #[test]
    fn toys_move_smoothly_and_the_body_holds_together() {
        for toy in Plaything::REAL {
            let (mut jump, mut old) = (0f32, toy.at(0.0).p);
            for i in 1..3000 {
                let here = toy.at(i as f32 / 120.0).p;
                jump = jump.max((here - old).length());
                old = here;
            }
            let mut a = Animator::new(1);
            a.toys = toy;
            a.play(Act::Play, false);
            let mut body = 0f32;
            for _ in 0..1500 {
                a.step(1.0 / 60.0);
                body = body.max(a.pose.head.length()).max(a.pose.fl.length()).max(a.pose.hl.length());
            }
            assert!(jump < 5.0 && body < 95.0, "{toy:?}: {jump} {body}");
        }
    }

    #[test]
    fn a_surprise_is_always_a_real_toy() {
        let mut r = Rng::new(3);
        for _ in 0..100 {
            assert!(Plaything::REAL.contains(&Plaything::Any.pick(&mut r)));
        }
        assert_eq!(Plaything::None.pick(&mut r), Plaything::Yarn);
    }
}
