//! Single-star closed-loop decisions. The caller supplies monotonic milliseconds,
//! camera pixels, a selected seed and a validated calibration.
use guider_algorithms::{
    AxisController, Hysteresis, filters::Identity, resist_switch::ResistSwitch,
};
pub use guider_calibration::Axes;
pub use guider_image::Frame;
use guider_stars::tracking::{self, Decision, Tracker};
pub use guider_stars::{Search, Star, Status as StarStatus};
pub use guider_types::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DecMode {
    Auto,
    North,
    South,
    Off,
}
#[derive(Clone, Copy)]
pub struct Policy {
    pub ra_ms: u32,
    pub dec_ms: u32,
    pub mode: DecMode,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    /// Signed (RA, Dec) durations. Positive means West or South.
    pub requested: (i32, i32),
    pub limited: (i32, i32),
}
impl Policy {
    pub fn plan(self, axes: Axes, correction: Vec2) -> Option<Plan> {
        let requested = axes.correction_ms(correction)?;
        let limit = |v: i32, max: u32| {
            let cap = max.min(25000) as i32;
            v.clamp(-cap, cap)
        };
        let (x, y) = requested;
        let allowed = match self.mode {
            DecMode::Auto => y,
            DecMode::North => y.min(0),
            DecMode::South => y.max(0),
            DecMode::Off => 0,
        };
        Some(Plan {
            requested,
            limited: (limit(x, self.ra_ms), limit(allowed, self.dec_ms)),
        })
    }
}
#[derive(Clone, Copy)]
pub struct Settle {
    pub radius: f64,
    pub hold_ms: u64,
    pub timeout_ms: u64,
}
pub enum Observation {
    Error(f64),
    Lost,
    Drop,
}
pub struct Progress {
    spec: Settle,
    start: u64,
    since: Option<u64>,
    frames: u64,
    dropped: u64,
}
impl Settle {
    pub fn begin(self, now: u64) -> Progress {
        Progress {
            spec: self,
            start: now,
            since: None,
            frames: 0,
            dropped: 0,
        }
    }
}
impl Progress {
    pub fn counts(&self) -> (u64, u64) {
        (self.frames, self.dropped)
    }
    pub fn in_range_ms(&self, now: u64) -> u64 {
        now - self.since.unwrap_or(now)
    }
    pub fn observe(&mut self, now: u64, frame: Observation) -> Option<bool> {
        self.frames += 1;
        match frame {
            Observation::Error(distance) => {
                if distance <= self.spec.radius {
                    let start = self.since.get_or_insert(now);
                    if now - *start >= self.spec.hold_ms {
                        return Some(true);
                    }
                } else {
                    self.since = None;
                }
            }
            Observation::Lost => {
                self.dropped += 1;
                self.since = None;
            }
            Observation::Drop => self.dropped += 1,
        }
        (now - self.start >= self.spec.timeout_ms).then_some(false)
    }
}

#[derive(Clone, Copy)]
pub enum Profile {
    Identity,
    RedCat,
}
pub struct Controllers {
    ra: Box<dyn AxisController>,
    dec: Box<dyn AxisController>,
}
impl Profile {
    pub fn build(self) -> Controllers {
        match self {
            Self::Identity => Controllers::new(Identity, Identity),
            Self::RedCat => Controllers::new(
                Hysteresis::new(0.9, 0.1, 0.08),
                ResistSwitch::new(0.08, 0.75, true),
            ),
        }
    }
}
impl Controllers {
    pub fn new(ra: impl AxisController + 'static, dec: impl AxisController + 'static) -> Self {
        Self {
            ra: Box::new(ra),
            dec: Box::new(dec),
        }
    }
    pub fn reset(&mut self) {
        self.ra.reset();
        self.dec.reset();
    }
    pub fn correct(&mut self, d: Vec2) -> Vec2 {
        Vec2(self.ra.correct(d.0), self.dec.correct(d.1))
    }
}

/// The measured primary remains the next search seed even after a dither.
/// Only accepted detections can update that seed.
pub struct Primary {
    last: Option<Star>,
    search: Search,
    tracker: Tracker,
    seed: Vec2,
}
impl Primary {
    pub fn measurement(&self) -> Option<Star> {
        self.last
    }
    pub fn new(search: Search, seed: Vec2) -> Self {
        Self {
            search,
            seed,
            last: None,
            tracker: Tracker::default(),
        }
    }
    pub fn measure(&mut self, now: u64, exposure_ms: u32, frame: &Frame) -> Option<Vec2> {
        let star = self.search.measure(
            frame,
            None,
            self.seed.0.round() as i32,
            self.seed.1.round() as i32,
        );
        self.last = Some(star);
        let decision = self.tracker.update(tracking::Observation {
            star,
            time_ms: now,
            exposure_ms,
            auto: false,
            jump: None,
        });
        if decision == Decision::Accept {
            self.seed = Vec2(star.x, star.y);
            Some(self.seed)
        } else {
            None
        }
    }
}

/// Given an already sampled mount-axis step, keep a random walk bounded,
/// then try mirrored steps near an edge. Report the actual mount displacement.
pub fn dither(
    axes: Axes,
    lock: Vec2,
    size: (usize, usize),
    prior: Vec2,
    step: Vec2,
    amount: f64,
) -> Option<(Vec2, Vec2)> {
    let bound = |d: f64, total: f64| {
        let next = (total + d).abs();
        if next > 3. * amount && next > total.abs() {
            -d
        } else {
            d
        }
    };
    if !amount.is_finite() || amount < step.0.abs().max(step.1.abs()) {
        return None;
    }
    let x = bound(step.0, prior.0);
    let y = bound(step.1, prior.1);
    for delta in [Vec2(x, y), Vec2(-x, y), Vec2(x, -y), Vec2(-x, -y)] {
        let p = lock + axes.to_camera(delta);
        if (0. ..size.0 as f64).contains(&p.0) && (0. ..size.1 as f64).contains(&p.1) {
            return Some((p, delta));
        }
    }
    None
}
