//! Calibration state machine and transformations.
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::ops::{Add, Mul, Sub};
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Vec2(pub f64, pub f64);
impl Add for Vec2 {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1)
    }
}
impl Sub for Vec2 {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1)
    }
}
impl Mul<f64> for Vec2 {
    type Output = Self;
    fn mul(self, s: f64) -> Self {
        Self(self.0 * s, self.1 * s)
    }
}
impl Vec2 {
    fn length(self) -> f64 {
        self.0.hypot(self.1)
    }
    fn angle(self) -> f64 {
        self.1.atan2(self.0)
    }
    fn finite(self) -> bool {
        [self.0, self.1].into_iter().all(f64::is_finite)
    }
}
fn wrap(angle: f64) -> f64 {
    angle - ((angle + PI) / TAU).floor() * TAU
}

/// Measured angles in camera radians and positive rates in pixels per ms.
/// The transform follows the fork's square model. A stored axis pair alone
/// cannot prove the calibration had sufficient cross-axis movement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axes {
    ra: f64,
    dec: f64,
    rates: Vec2,
}
impl Axes {
    pub fn new(ra: f64, dec: f64, ra_rate: f64, dec_rate: f64) -> Option<Self> {
        let rates = Vec2(ra_rate, dec_rate);
        ([ra, dec, ra_rate, dec_rate].into_iter().all(f64::is_finite)
            && ra_rate > 0.
            && dec_rate > 0.)
            .then_some(Self { ra, dec, rates })
    }
    pub fn radians(self) -> Vec2 {
        Vec2(self.ra, self.dec)
    }
    pub fn px_per_ms(self) -> Vec2 {
        self.rates
    }
    pub fn mirrored(self) -> bool {
        wrap(self.ra - self.dec + FRAC_PI_2).abs() > FRAC_PI_2
    }
    pub fn to_mount(self, camera: Vec2) -> Vec2 {
        let theta = camera.angle() - self.ra;
        let dec = if self.mirrored() { theta - PI } else { theta };
        Vec2(theta.cos(), dec.sin()) * camera.length()
    }
    pub fn to_camera(self, mount: Vec2) -> Vec2 {
        let theta = if self.mirrored() {
            -mount.angle()
        } else {
            mount.angle()
        } + self.ra;
        Vec2(theta.cos(), theta.sin()) * mount.length()
    }
    /// Signed demand before session limits. Positive means West and South.
    pub fn correction_ms(self, mount: Vec2) -> Option<(i32, i32)> {
        let ms = |d: f64, r: f64| {
            let magnitude = ((d / r).abs() + 0.5).floor() as i32;
            if d > 0. { magnitude } else { -magnitude }
        };
        mount
            .finite()
            .then(|| (ms(mount.0, self.rates.0), ms(mount.1, self.rates.1)))
    }
}
pub mod adjust;
pub mod backlash;
pub mod fit;
pub mod run;
