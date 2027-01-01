//! Calibration is driven by measured frames. Only a definite refusal permits
//! retransmission. Every pulse is a request for the session to execute.
use crate::{
    Axes, Vec2,
    fit::{Sample, fit_ra},
    wrap,
};
use Action::*;
use Direction::*;
use std::f64::consts::FRAC_PI_2;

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
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub number: u64,
    pub time_ms: u64,
    pub pos: Vec2,
    pub reply: Reply,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failure {
    Cleared,
    RaStalled,
    DecStalled,
    Backlash,
    Refused,
    ModeChanged,
    InvalidFrame,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Pulse(Direction, u32),
    Wait,
    Complete(Axes),
    RaOnly { angle: f64, rate: f64 },
    Failed(Failure),
    Stopped,
}
#[derive(Clone, Copy)]
pub struct Settings {
    pub step_ms: u32,
    pub distance_px: f64,
    pub declination_rad: Option<f64>,
    pub dec_to_ra_speed: f64,
    pub fast: bool,
    pub square: bool,
    pub max_ra_ms: u32,
    pub max_dec_ms: u32,
    pub max_move_px: f64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            step_ms: 750,
            distance_px: 25.,
            declination_rad: None,
            dec_to_ra_speed: 1.,
            fast: true,
            square: false,
            max_ra_ms: 2500,
            max_dec_ms: 2500,
            max_move_px: 15.,
        }
    }
}
impl Settings {
    fn cos_dec(self) -> f64 {
        self.declination_rad
            .filter(|x| x.is_finite())
            .unwrap_or(0.)
            .cos()
            .abs()
    }
    pub fn ra_step_ms(self) -> u32 {
        ((self.step_ms as f64 / self.cos_dec().max(0.25)).ceil() as u32)
            .clamp(self.step_ms, 25000.max(self.step_ms))
    }
    pub fn clearing_px(self, rate: f64) -> f64 {
        rate / self.cos_dec().max(0.01) * self.step_ms as f64 * 0.6 * self.dec_to_ra_speed
    }
    fn return_step(self, dir: Direction, rate: f64, total: u32) -> u32 {
        let (base, limit, travel) = if dir == East {
            (
                self.ra_step_ms(),
                self.max_ra_ms.min(total.div_ceil(4)),
                self.max_move_px,
            )
        } else {
            (self.step_ms, self.max_dec_ms, 0.8 * self.max_move_px)
        };
        if self.fast {
            ((travel / rate).floor() as u32).min(limit).max(base)
        } else {
            base
        }
    }
}

#[derive(Clone, Copy)]
enum Phase {
    Cleared,
    Out(Direction),
    Return {
        dir: Direction,
        left: u32,
        step: u32,
        retry: bool,
    },
    Clearing,
    Nudge,
    Publish,
}
pub struct Run {
    cfg: Settings,
    phase: Option<Phase>,
    initial: Option<Vec2>,
    start: Option<Frame>,
    last: Option<Frame>,
    seen: Option<Frame>,
    pending: Option<Action>,
    refusals: u8,
    steps: u32,
    lost: u64,
    repeated: bool,
    accepted: u32,
    samples: Vec<Sample>,
    signed_ms: f64,
    ra: f64,
    rate: f64,
    drift: Vec2,
    axes: Option<Axes>,
    cleared_px: f64,
    north_end: Vec2,
    south_px: f64,
}
impl Run {
    pub fn new(cfg: Settings) -> Option<Self> {
        if !(1..=i32::MAX as u32 / 61).contains(&cfg.step_ms)
            || ![cfg.distance_px, cfg.dec_to_ra_speed, cfg.max_move_px]
                .into_iter()
                .all(|x| x.is_finite() && x > 0.)
        {
            return None;
        }
        Some(Self {
            cfg,
            phase: Some(Phase::Out(West)),
            initial: None,
            start: None,
            last: None,
            seen: None,
            pending: None,
            refusals: 0,
            steps: 0,
            lost: 0,
            repeated: false,
            accepted: 0,
            samples: vec![],
            signed_ms: 0.,
            ra: 0.,
            rate: 0.,
            drift: Vec2::default(),
            axes: None,
            cleared_px: 0.,
            north_end: Vec2::default(),
            south_px: 0.,
        })
    }
    pub fn clear(&mut self) {
        self.phase = Some(Phase::Cleared);
        self.pending = None;
    }

    pub fn advance(&mut self, f: Frame, dec_enabled: bool) -> Action {
        let Some(phase) = self.phase else {
            return Stopped;
        };
        let result = self.observe(phase, f, dec_enabled);
        match result {
            Pulse(..) => self.pending = Some(result),
            Wait => {}
            _ => self.phase = None,
        }
        result
    }
    fn observe(&mut self, phase: Phase, f: Frame, dec_enabled: bool) -> Action {
        if !f.pos.finite() {
            return Failed(Failure::InvalidFrame);
        }
        if let Some(prev) = self.seen.replace(f) {
            if f.number <= prev.number || f.time_ms < prev.time_ms {
                return Failed(Failure::InvalidFrame);
            }
            self.lost += f.number - prev.number - 1;
        }
        if let Some(pulse) = self.pending.take()
            && f.reply == Reply::Refused
        {
            self.refusals += 1;

            return if self.refusals >= 10 {
                Failed(Failure::Refused)
            } else {
                pulse
            };
        }
        self.refusals = 0;
        let prev = self.last.replace(f).unwrap_or(f);
        self.initial.get_or_insert(f.pos);
        let origin = *self.start.get_or_insert(f);
        if matches!(
            phase,
            Phase::Out(West)
                | Phase::Return {
                    dir: East,
                    retry: false,
                    ..
                }
        ) {
            self.samples.push(Sample {
                pulse_ms: self.signed_ms,
                time_ms: f.time_ms as f64,
                position: f.pos,
            });
        }
        match phase {
            Phase::Cleared => Failed(Failure::Cleared),
            Phase::Out(dir) => self.outward(f, origin, dir),
            Phase::Return {
                dir,
                left,
                step,
                retry,
            } => self.back(f, dir, left, step, retry, dec_enabled),
            Phase::Clearing => self.clearing(f, prev, origin),
            Phase::Nudge => self.nudge(f),
            Phase::Publish => {
                if dec_enabled {
                    Failed(Failure::ModeChanged)
                } else {
                    RaOnly {
                        angle: self.ra,
                        rate: self.rate,
                    }
                }
            }
        }
    }
    fn outward(&mut self, f: Frame, origin: Frame, dir: Direction) -> Action {
        let ra = dir == West;
        let step = if ra {
            self.cfg.ra_step_ms()
        } else {
            self.cfg.step_ms
        };
        let back = if ra { East } else { South };
        let total = self.steps * step;
        if self.lost > 10 && !self.repeated {
            self.phase = Some(Phase::Return {
                dir: back,
                left: total,
                step,
                retry: true,
            });
            return Wait;
        }
        let delta = f.pos - origin.pos;
        let distance = delta.length();
        if distance < self.cfg.distance_px {
            if self.steps > 60 {
                return Failed(if ra {
                    Failure::RaStalled
                } else {
                    Failure::DecStalled
                });
            }
            self.steps += 1;
            if ra {
                self.signed_ms += step as f64;
            }
            return Pulse(dir, step);
        }
        let rate = if ra {
            self.ra = (origin.pos - f.pos).angle();
            self.rate = distance / total as f64;
            self.rate
        } else {
            let Some(axes) = measure_north(
                self.ra,
                self.rate,
                delta,
                self.drift * ((f.time_ms - origin.time_ms) as f64),
                total,
                self.cfg.square,
            ) else {
                return Failed(Failure::DecStalled);
            };
            self.axes = Some(axes);
            self.north_end = f.pos;
            axes.px_per_ms().1
        };
        let step = self.cfg.return_step(back, rate, total);
        self.send_back(back, total, step, false)
    }
    fn send_back(&mut self, dir: Direction, left: u32, step: u32, retry: bool) -> Action {
        let duration = step.min(left);
        self.phase = Some(Phase::Return {
            dir,
            left: left - duration,
            step,
            retry,
        });
        if dir == East {
            self.signed_ms -= duration as f64;
        }
        Pulse(dir, duration)
    }
    fn back(
        &mut self,
        f: Frame,
        dir: Direction,
        left: u32,
        step: u32,
        retry: bool,
        dec_enabled: bool,
    ) -> Action {
        if left > 0 {
            return self.send_back(dir, left, step, retry);
        }
        self.steps = 0;
        if retry || (dir == East && self.lost > 10 && !self.repeated) {
            self.repeated = true;
            self.lost = 0;
            if dir == East {
                self.phase = Some(Phase::Out(West));
                self.samples.clear();
                self.start = None;
            } else {
                self.start_clearing(f);
            }
            return Wait;
        }
        if dir == East {
            if let Some(fit) = fit_ra(&self.samples, self.repeated) {
                self.ra = (Vec2::default() - fit.motion).angle();
                self.rate = fit.motion.length();
                self.drift = fit.drift;
            }
            self.repeated = false;
            if !dec_enabled {
                self.phase = Some(Phase::Publish);
                return Wait;
            }
            self.start_clearing(f);
            return self.clearing(f, f, f);
        }
        self.south_px = self.axes.unwrap().to_mount(self.north_end - f.pos).1;
        self.phase = Some(Phase::Nudge);
        self.nudge(f)
    }
    fn start_clearing(&mut self, f: Frame) {
        self.start = Some(f);
        self.phase = Some(Phase::Clearing);
        self.accepted = 0;
    }
    fn clearing(&mut self, f: Frame, prev: Frame, origin: Frame) -> Action {
        let step = self.cfg.step_ms;
        let dist = (f.pos - origin.pos).length();
        let last = (prev.pos - origin.pos).length();
        if self.steps > 0 {
            if (f.pos - prev.pos).length() >= self.cfg.clearing_px(self.rate) {
                if self.accepted == 0 || dist > last {
                    self.accepted += 1;
                } else {
                    self.accepted = 0;
                }
            } else if dist < last {
                self.accepted = 0;
            }
        }
        if self.accepted >= 3 {
            self.steps = 1;
            self.start = Some(prev);
        } else if self.steps < (60000 / step).max(8) && dist < self.cfg.distance_px {
            self.steps += 1;
            return Pulse(North, step);
        } else if dist >= 3. {
            self.steps = 0;
            self.start = Some(f);
        } else {
            return Failed(Failure::Backlash);
        }
        self.cleared_px = (prev.pos - self.initial.unwrap()).length();
        self.phase = Some(Phase::Out(North));
        self.lost = 0;
        self.outward(f, self.start.unwrap(), North)
    }
    fn nudge(&mut self, f: Frame) -> Action {
        let axes = self.axes.unwrap();
        let origin = self.initial.unwrap();
        let v = f.pos - origin;
        let north = self.north_end - origin;
        let distance = v.length();
        let cosine = (v.0 * north.0 + v.1 * north.1) / (distance * north.length());
        let dec = axes.to_mount(v).1;
        if cosine > 40_f64.to_radians().cos()
            && self.steps <= 3
            && distance > 2.
            && distance < self.cfg.distance_px + self.cleared_px
            && dec * self.south_px > 0.
        {
            self.steps += 1;
            let ms = (dec.abs().min(self.cfg.max_move_px) / axes.px_per_ms().1).floor() as u32;
            return Pulse(South, ms.min(self.cfg.step_ms));
        }
        Complete(axes)
    }
}
/// Remove drift before measuring North. Only the perpendicular component
/// determines the rate, even when retaining the observed angle.
pub fn measure_north(
    ra: f64,
    rate: f64,
    raw: Vec2,
    drift: Vec2,
    ms: u32,
    square: bool,
) -> Option<Axes> {
    let delta = raw - drift;
    let y = delta.angle();
    let a = wrap(ra + FRAC_PI_2);
    let b = wrap(ra - FRAC_PI_2);
    let perpendicular = if wrap(a - y).abs() < wrap(b - y).abs() {
        a
    } else {
        b
    };
    let projected = delta.length() * (y - perpendicular).cos();
    if projected < 0.5 * raw.length() {
        return None;
    }
    Axes::new(
        ra,
        if square { perpendicular } else { y },
        rate,
        projected / ms as f64,
    )
}
