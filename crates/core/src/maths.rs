//! Vectors and small helpers. Trigonometry goes through `f64` like the C# version did,
//! so that poses can be compared with it number by number.

use std::ops::{Add, AddAssign, Mul, Sub};

pub const PI: f32 = std::f32::consts::PI;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

/// A place on the screen, y up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct P2 {
    pub x: f64,
    pub y: f64,
}

/// Cat space: x forward, y left, z up.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl V2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

impl std::ops::Sub for V2 {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self::new(self.x - b.x, self.y - b.y)
    }
}

impl P2 {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub fn distance(self, b: Self) -> f64 {
        hypot(self.x - b.x, self.y - b.y)
    }
}

impl V3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    pub fn length(self) -> f32 {
        f64::from(self.x * self.x + self.y * self.y + self.z * self.z).sqrt() as f32
    }
    /// Not defined for a vector of length zero.
    pub fn unit(self) -> Self {
        self * (1.0 / self.length())
    }
    pub fn cross(self, b: Self) -> Self {
        Self::new(self.y * b.z - self.z * b.y, self.z * b.x - self.x * b.z, self.x * b.y - self.y * b.x)
    }
    pub fn mix(self, b: Self, t: f32) -> Self {
        self + (b - self) * t
    }
}

impl Add for V3 {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self::new(self.x + b.x, self.y + b.y, self.z + b.z)
    }
}
impl AddAssign for V3 {
    fn add_assign(&mut self, b: Self) {
        *self = *self + b;
    }
}
impl Sub for V3 {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self::new(self.x - b.x, self.y - b.y, self.z - b.z)
    }
}
impl Mul<f32> for V3 {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }
}

impl V4 {
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }
    pub const fn from_v3(v: V3, w: f32) -> Self {
        Self::new(v.x, v.y, v.z, w)
    }
}

pub fn sin(a: f32) -> f32 {
    f64::from(a).sin() as f32
}
pub fn cos(a: f32) -> f32 {
    f64::from(a).cos() as f32
}
pub fn exp(a: f32) -> f32 {
    f64::from(a).exp() as f32
}
/// Unlike `f32::clamp` this never panics, whatever the bounds are.
pub fn clamp(x: f32, low: f32, high: f32) -> f32 {
    x.min(high).max(low)
}
pub fn clamp01(x: f32) -> f32 {
    clamp(x, 0.0, 1.0)
}
/// Eases in and out between 0 and 1.
pub fn smooth(x: f32) -> f32 {
    let t = clamp01(x);
    t * t * (3.0 - 2.0 * t)
}
pub fn hypot(a: f64, b: f64) -> f64 {
    (a * a + b * b).sqrt()
}
/// The part after the point. Always 0 or more, unlike `f32::fract`.
pub fn frac(x: f32) -> f32 {
    x - x.floor()
}
/// The same angle between -PI and PI.
pub fn wrap_angle(a: f32) -> f32 {
    let x = a % (2.0 * PI);
    if x > PI {
        x - 2.0 * PI
    } else if x < -PI {
        x + 2.0 * PI
    } else {
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frac_is_never_negative() {
        assert_eq!(frac(1.25), 0.25);
        assert_eq!(frac(-0.25), 0.75);
    }

    #[test]
    fn angles_wrap_to_half_a_turn() {
        for i in -100..100 {
            let a = i as f32 * 0.37;
            let w = wrap_angle(a);
            assert!(w.abs() <= PI + 1e-5, "{a} became {w}");
            assert!((sin(a) - sin(w)).abs() < 1e-4 && (cos(a) - cos(w)).abs() < 1e-4);
        }
    }

    #[test]
    fn smooth_stays_between_its_ends() {
        assert_eq!([smooth(-1.0), smooth(0.5), smooth(2.0)], [0.0, 0.5, 1.0]);
    }

    #[test]
    fn cross_is_right_handed() {
        let (x, y) = (V3::new(1.0, 0.0, 0.0), V3::new(0.0, 1.0, 0.0));
        assert_eq!(x.cross(y), V3::new(0.0, 0.0, 1.0));
        assert_eq!(V3::new(0.0, 3.0, 4.0).unit(), V3::new(0.0, 0.6, 0.8));
        assert_eq!(x.mix(y, 0.5), V3::new(0.5, 0.5, 0.0));
    }
}
