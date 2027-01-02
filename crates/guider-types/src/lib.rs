//! Shared coordinate arithmetic and equipment observations. No device access.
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
    pub fn squared(self) -> f64 {
        self.0 * self.0 + self.1 * self.1
    }
    pub fn length(self) -> f64 {
        self.0.hypot(self.1)
    }
    pub fn angle(self) -> f64 {
        self.1.atan2(self.0)
    }
    pub fn finite(self) -> bool {
        [self.0, self.1].into_iter().all(f64::is_finite)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Direction {
    West,
    East,
    North,
    South,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reply {
    Observed,
    Unknown,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rotation {
    Absent,
    ReadFailed,
    SkyOnly(f64),
    Mechanical {
        deg: f64,
        driver_reverse: bool,
        profile_reverse: bool,
    },
}
impl Rotation {
    /// Use None only for unsupported mechanical position. A transient failure
    /// is ReadFailed and must not switch coordinate systems.
    pub fn reading(
        mechanical: Option<f64>,
        sky: f64,
        driver_reverse: bool,
        profile_reverse: bool,
    ) -> Self {
        match mechanical {
            Some(deg) => Self::Mechanical {
                deg,
                driver_reverse,
                profile_reverse,
            },
            None => Self::SkyOnly(sky),
        }
    }
}
