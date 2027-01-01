//! Saved calibration changes and restore decisions. Equipment reads and
//! execution of the resulting decisions belong to the session layer.
use crate::{Axes, wrap};
use std::f64::consts::PI;

pub fn sidereal_multiple(deg_per_sec: f64) -> f64 {
    deg_per_sec * 3600. / (360. * 3600. / 86164.0905)
}
/// Compare positive guide speeds in the same units. A change advises recalibration.
pub fn speeds_changed(saved: [f64; 2], now: [f64; 2]) -> bool {
    saved
        .into_iter()
        .zip(now)
        .any(|(a, b)| (1. - b / a).abs() > 0.05)
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    East,
    West,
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
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saved {
    pub axes: Axes,
    pub side: Option<Side>,
    /// (RA even, Dec even). None when either parity was unavailable.
    pub parity: Option<(bool, bool)>,
    pub rotation: Rotation,
    pub declination_deg: Option<f64>,
    pub bin: u16,
}
pub struct Pointing {
    pub side: Option<Side>,
    pub flip_dec: bool,
    pub rotation: Rotation,
    pub declination_deg: Option<f64>,
    pub compensate: bool,
    pub bin: u16,
    /// Saved and current pixel pitch in micrometres, if both are known.
    pub pitch_um: Option<(f64, f64)>,
}
impl Default for Pointing {
    fn default() -> Self {
        Self {
            side: None,
            flip_dec: false,
            rotation: Rotation::Absent,
            declination_deg: None,
            compensate: true,
            bin: 1,
            pitch_um: None,
        }
    }
}
#[derive(Debug, PartialEq)]
pub enum Invalid {
    Scale,
    UnknownTurn,
}
#[derive(Debug)]
pub struct Adjusted {
    pub saved: Saved,
    pub effective: Axes,
    pub high_dec_warning: bool,
    pub read_failed: bool,
    pub missing_side: bool,
}
impl Saved {
    fn rotate(&mut self, now: Rotation) -> Result<(), Invalid> {
        use Rotation::*;
        let (a, b, reverse, profile) = match (self.rotation, now) {
            (_, Absent | ReadFailed) => return Ok(()),
            (
                Mechanical {
                    deg: a,
                    driver_reverse: x,
                    profile_reverse: p,
                },
                Mechanical {
                    deg: b,
                    driver_reverse: y,
                    profile_reverse: q,
                },
            ) if (x, p) == (y, q) => (a, b, x, p),
            _ => return Err(Invalid::UnknownTurn),
        };
        let mut delta = (b - a) % 360.;
        if !delta.is_finite() {
            return Err(Invalid::UnknownTurn);
        }
        if delta.abs() > 180. {
            delta -= delta.signum() * 360.;
        }
        if reverse {
            return if delta.abs() > 2. {
                Err(Invalid::UnknownTurn)
            } else {
                Ok(())
            };
        }
        if delta.abs() > 0.05 {
            let mirrored = self
                .parity
                .is_none_or(|(ra, dec)| self.axes.mirrored() == (ra == dec));
            let turn = if mirrored == profile {
                delta.to_radians()
            } else {
                -delta.to_radians()
            };
            self.axes.ra = wrap(self.axes.ra + turn);
            self.axes.dec = wrap(self.axes.dec + turn);
            self.rotation = now;
        }
        Ok(())
    }
    pub fn adjust(mut self, p: Pointing) -> Result<Adjusted, Invalid> {
        if self.bin == 0 || p.bin == 0 {
            return Err(Invalid::Scale);
        }
        let bin_ratio = p.bin as f64 / self.bin as f64;
        let mut scale = bin_ratio;
        if let Some((old, new)) = p.pitch_um {
            if ![old, new].into_iter().all(|v| v > 0. && v.is_finite()) {
                return Err(Invalid::Scale);
            }
            if (old - new).abs() >= 1. {
                scale *= new / old;
            }
        }
        if (scale - 1.).abs() >= 0.01 {
            return Err(Invalid::Scale);
        }
        self.axes.rates = self.axes.rates * (self.bin as f64 / p.bin as f64);
        self.bin = p.bin;
        if let (Some(from), Some(to)) = (self.side, p.side)
            && from != to
        {
            self.axes.ra = wrap(self.axes.ra + PI);
            if p.flip_dec {
                self.axes.dec = wrap(self.axes.dec + PI);
            } else {
                self.parity = self.parity.map(|(ra, dec)| (ra, !dec));
            }
            self.side = p.side;
        }
        self.rotate(p.rotation)?;
        let mut effective = self.axes;
        let mut high_dec_warning = false;
        if let (Some(cal), Some(now)) = (self.declination_deg, p.declination_deg)
            && [cal, now].into_iter().all(f64::is_finite)
            && (now - cal).abs() > 0.02
        {
            let c = cal.to_radians().cos();
            high_dec_warning =
                cal.abs() > 60. && (now.to_radians().cos().abs() - c.abs()).abs() > 0.05 * c.abs();
            if p.compensate && cal.abs() <= 85. {
                effective.rates.0 = self.axes.rates.0 / c * now.clamp(-89., 89.).to_radians().cos();
            }
        }
        Ok(Adjusted {
            saved: self,
            effective,
            high_dec_warning,
            read_failed: p.rotation == Rotation::ReadFailed,
            missing_side: p.side.is_some() && self.side.is_none(),
        })
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Activity {
    Calibrating,
    Idle,
    Stale,
    Busy,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Device {
    Offline,
    Empty,
    Saved,
}
#[derive(Debug, PartialEq)]
pub enum Restore {
    Refuse,
    Missing,
    AbortThenApply,
    Apply,
}
pub fn restore(activity: Activity, primary: Device, secondary: Option<Device>) -> Restore {
    let devices = [primary, secondary.unwrap_or(Device::Saved)];
    if matches!(activity, Activity::Busy | Activity::Calibrating)
        || devices.contains(&Device::Offline)
    {
        Restore::Refuse
    } else if devices.contains(&Device::Empty) {
        Restore::Missing
    } else if activity == Activity::Stale {
        Restore::AbortThenApply
    } else {
        Restore::Apply
    }
}
impl Activity {
    /// Refuse client clear requests while a calibration run owns the record.
    /// An explicit run cancellation is handled by Run::clear.
    pub fn can_clear(self) -> bool {
        self != Self::Calibrating
    }
}
