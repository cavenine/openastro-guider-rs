//! Calibration state machine and transformations.
pub mod adjust;
pub mod backlash;
pub mod fit;
pub mod run;
pub use guider_types::Vec2;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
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
