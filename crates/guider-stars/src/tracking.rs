//! Primary-star rejection and recovery. The caller supplies ordered frames,
//! monotonic milliseconds and positive exposure times.
use crate::Star;
use std::collections::VecDeque;

#[derive(Clone, Copy)]
pub struct Jump {
    pub distance: f64,
    pub average: f64,
    pub tolerance: f64,
}
#[derive(Clone, Copy)]
pub struct Observation {
    pub time_ms: u64,
    pub star: Star,
    pub exposure_ms: u32,
    pub auto: bool,
    /// Only supply when guiding with ten or more frames, outside pause and settle.
    pub jump: Option<Jump>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Accept,
    Lost,
    MassChange,
    Jump,
}

#[derive(Default)]
struct Mass {
    samples: VecDeque<(u64, f64)>,
    high: f64,
    low: Option<f64>,
    exposure: u32,
    auto_ms: Option<u32>,
    brighter: bool,
}
impl Mass {
    fn rejected(&mut self, raw: f64, threshold: f64, near: bool) -> bool {
        if self.samples.len() < 5 {
            self.brighter = false;
            return false;
        }
        let mut values: Vec<_> = self.samples.iter().map(|p| p.1).collect();
        let middle = values.len() / 2;
        let med = *values.select_nth_unstable_by(middle, f64::total_cmp).1;
        self.high = self.high.max(med);
        let low = self.low.unwrap_or(med).min(med);
        let low = low + 0.05 * (med - low);
        self.low = Some(low);
        let upper = self.high * (1. + threshold);
        let scale = f64::from(self.auto_ms.unwrap_or(1));
        let value = raw / scale;
        let changed =
            value < low * (1. - threshold) || value > upper || value > med * (1. + 2. * threshold);
        let bright = changed && raw > med * scale && near;
        let confirmed = bright && (raw <= upper * scale || self.brighter);
        self.brighter = bright;
        changed && !confirmed
    }
    fn append(&mut self, now: u64, value: f64) {
        let oldest = now.saturating_sub(45000);
        while self.samples.front().is_some_and(|p| p.0 < oldest) {
            self.samples.pop_front();
        }
        self.samples
            .push_back((now, value / f64::from(self.auto_ms.unwrap_or(1))));
    }
}

struct Wait {
    until: u64,
    forced: bool,
}

pub struct Tracker {
    pub mass_tolerance: Option<f64>,
    last: Option<Star>,
    mass: Mass,
    wait: Option<Wait>,
}
impl Default for Tracker {
    fn default() -> Self {
        Self {
            mass_tolerance: Some(0.5),
            last: None,
            mass: Mass::default(),
            wait: None,
        }
    }
}

impl Tracker {
    pub fn last(&self) -> Option<Star> {
        self.last
    }

    fn wait(&mut self, now: u64, forced: bool) -> &Wait {
        self.wait.get_or_insert(Wait {
            until: now.saturating_add(5000),
            forced,
        })
    }

    /// Evaluate one detection. A rejected measurement never moves the search seed.
    pub fn update(&mut self, obs: Observation) -> Decision {
        let now = obs.time_ms;
        let star = obs.star;
        if !star.found() {
            self.mass.brighter = false;
            self.wait(now, true);
            return Decision::Lost;
        }
        if let Some(t) = self.mass_tolerance {
            let exposure = if obs.auto { 0 } else { obs.exposure_ms };
            if self.mass.auto_ms.is_some() != obs.auto || self.mass.exposure != exposure {
                self.mass = Mass {
                    exposure,
                    ..Mass::default()
                };
            }
            self.mass.auto_ms = obs.auto.then_some(obs.exposure_ms);
            let near = self
                .last
                .is_some_and(|p| (p.x - star.x).hypot(p.y - star.y) <= 3.);
            if self.mass.rejected(star.mass, t, near) {
                self.mass.append(now, star.mass);
                self.wait(now, true);
                return Decision::MassChange;
            }
        } else {
            self.mass.brighter = false;
        }
        let large = obs.jump.is_some_and(|j| {
            let tolerance = if self.wait.as_ref().is_some_and(|s| s.forced) {
                2.
            } else {
                j.tolerance
            };
            j.distance > tolerance * j.average
        });
        if large {
            if now < self.wait(now, false).until {
                return Decision::Jump;
            }
        } else {
            self.wait = None;
        }
        self.mass.append(now, star.mass);
        self.last = Some(star);
        Decision::Accept
    }
}
