//! Calibration is driven by measured frames. Only a definite refusal permits
//! retransmission. Every pulse is a request for the session to execute.
use crate::{
    Axes, Vec2,
    fit::{Sample, fit_ra},
    wrap,
};
use Direction::*;
use Transition::*;
use std::f64::consts::FRAC_PI_2;

pub use guider_types::{Direction, Reply};
#[derive(Clone, Copy, Debug)]
pub struct CalibrationFrame {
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
    fn return_step(self, base: u32, limit: u32, travel: f64, rate: f64) -> u32 {
        if self.fast {
            ((travel / rate).floor() as u32).min(limit).max(base)
        } else {
            base
        }
    }
}

struct WestLeg {
    initial: Vec2,
    origin: Vec2,
    steps: u32,
    repeated: bool,
    samples: Vec<Sample>,
}

struct RaSolution {
    initial: Vec2,
    angle: f64,
    rate: f64,
    drift: Vec2,
}

struct Clearing {
    ra: RaSolution,
    origin: Vec2,
    previous: CalibrationFrame,
    steps: u32,
    accepted: u32,
    repeated: bool,
}

struct NorthLeg {
    ra: RaSolution,
    origin: CalibrationFrame,
    cleared_px: f64,
    steps: u32,
    repeated: bool,
}

struct Measured {
    initial: Vec2,
    axes: Axes,
    north_end: Vec2,
    cleared_px: f64,
}

// A return after lost frames has no solution to publish. Its only valid
// continuation is a second attempt at the same axis.
enum Return {
    RetryWest(Vec2),
    East {
        ra: RaSolution,
        samples: Vec<Sample>,
        repeated: bool,
    },
    RetryNorth(RaSolution),
    South(Measured),
}

enum Phase {
    Start,
    RestartWest(Vec2),
    West(WestLeg),
    Returning {
        leg: Return,
        left: u32,
        step: u32,
    },
    Clearing(Clearing),
    North(NorthLeg),
    Nudge {
        measured: Measured,
        south_px: f64,
        count: u8,
    },
    Publish(RaSolution),
    Cleared,
}

// An unfinished calibration always specifies how to resume on the next frame.
enum Transition {
    Pulse(Direction, u32, Phase),
    Wait(Phase),
    Complete(Axes),
    RaOnly(RaSolution),
    Failed(Failure),
}

pub struct Run {
    cfg: Settings,
    phase: Option<Phase>,
    seen: Option<CalibrationFrame>,
    pending: Option<(Direction, u32)>,
    refusals: u8,
    lost: u64,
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
            phase: Some(Phase::Start),
            seen: None,
            pending: None,
            refusals: 0,
            lost: 0,
        })
    }
    pub fn clear(&mut self) {
        self.phase = Some(Phase::Cleared);
        self.pending = None;
    }

    /// Dec can change between the final RA return and publication. Recheck
    /// the live mode before publishing a single-axis result.
    pub fn advance(&mut self, f: CalibrationFrame, dec_enabled: bool) -> Action {
        let Some(phase) = self.phase.take() else {
            return Action::Stopped;
        };
        let pending = self.pending.take();
        if !f.pos.finite()
            || self
                .seen
                .is_some_and(|prev| f.number <= prev.number || f.time_ms < prev.time_ms)
        {
            return Action::Failed(Failure::InvalidFrame);
        }
        if let Some(prev) = self.seen.replace(f) {
            self.lost += f.number - prev.number - 1;
        }
        let transition = if let Some((dir, ms)) = pending
            && f.reply == Reply::Refused
        {
            self.refusals += 1;
            if self.refusals >= 10 {
                return Action::Failed(Failure::Refused);
            }
            Pulse(dir, ms, phase)
        } else {
            self.refusals = 0;
            self.transition(phase, f, dec_enabled)
        };
        match transition {
            Pulse(dir, ms, phase) => {
                self.phase = Some(phase);
                self.pending = Some((dir, ms));
                Action::Pulse(dir, ms)
            }
            Wait(phase) => {
                self.phase = Some(phase);
                Action::Wait
            }
            Complete(axes) => Action::Complete(axes),
            RaOnly(ra) => Action::RaOnly {
                angle: ra.angle,
                rate: ra.rate,
            },
            Failed(failure) => Action::Failed(failure),
        }
    }

    fn transition(&mut self, phase: Phase, f: CalibrationFrame, dec_enabled: bool) -> Transition {
        match phase {
            Phase::Start => self.start_west(f, f.pos, false),
            Phase::RestartWest(initial) => self.start_west(f, initial, true),
            Phase::West(leg) => self.west(f, leg),
            Phase::Returning { leg, left, step } => self.returning(f, leg, left, step, dec_enabled),
            Phase::Clearing(state) => self.clearing(f, state),
            Phase::North(leg) => self.north(f, leg),
            Phase::Nudge {
                measured,
                south_px,
                count,
            } => self.nudge(f, measured, south_px, count),
            Phase::Publish(_) if dec_enabled => Failed(Failure::ModeChanged),
            Phase::Publish(ra) => RaOnly(ra),
            Phase::Cleared => Failed(Failure::Cleared),
        }
    }

    fn start_west(&self, f: CalibrationFrame, initial: Vec2, repeated: bool) -> Transition {
        self.west(
            f,
            WestLeg {
                initial,
                origin: f.pos,
                steps: 0,
                repeated,
                samples: vec![],
            },
        )
    }

    fn west(&self, f: CalibrationFrame, mut leg: WestLeg) -> Transition {
        let step = self.cfg.ra_step_ms();
        let total = leg.steps * step;
        if self.lost > 10 && !leg.repeated {
            return Wait(Phase::Returning {
                leg: Return::RetryWest(leg.initial),
                left: total,
                step,
            });
        }
        leg.samples.push(f.sample(total));
        let delta = leg.origin - f.pos;
        let distance = delta.length();
        if distance < self.cfg.distance_px {
            if leg.steps > 60 {
                return Failed(Failure::RaStalled);
            }
            leg.steps += 1;
            return Pulse(West, step, Phase::West(leg));
        }
        let rate = distance / total as f64;
        let ra = RaSolution {
            initial: leg.initial,
            angle: delta.angle(),
            rate,
            drift: Vec2::default(),
        };
        let step = self.cfg.return_step(
            step,
            self.cfg.max_ra_ms.min(total.div_ceil(4)),
            self.cfg.max_move_px,
            rate,
        );
        Self::send_back(
            Return::East {
                ra,
                samples: leg.samples,
                repeated: leg.repeated,
            },
            total,
            step,
        )
    }

    fn north(&self, f: CalibrationFrame, mut leg: NorthLeg) -> Transition {
        let step = self.cfg.step_ms;
        let total = leg.steps * step;
        if self.lost > 10 && !leg.repeated {
            return Wait(Phase::Returning {
                leg: Return::RetryNorth(leg.ra),
                left: total,
                step,
            });
        }
        let delta = f.pos - leg.origin.pos;
        if delta.length() < self.cfg.distance_px {
            if leg.steps > 60 {
                return Failed(Failure::DecStalled);
            }
            leg.steps += 1;
            return Pulse(North, step, Phase::North(leg));
        }
        let Some(axes) = measure_north(
            leg.ra.angle,
            leg.ra.rate,
            delta,
            leg.ra.drift * ((f.time_ms - leg.origin.time_ms) as f64),
            total,
            self.cfg.square,
        ) else {
            return Failed(Failure::DecStalled);
        };
        let step = self.cfg.return_step(
            step,
            self.cfg.max_dec_ms,
            0.8 * self.cfg.max_move_px,
            axes.px_per_ms().1,
        );
        Self::send_back(
            Return::South(Measured {
                initial: leg.ra.initial,
                axes,
                north_end: f.pos,
                cleared_px: leg.cleared_px,
            }),
            total,
            step,
        )
    }

    fn send_back(leg: Return, left: u32, step: u32) -> Transition {
        let duration = step.min(left);
        let direction = match leg {
            Return::RetryWest(_) | Return::East { .. } => East,
            Return::RetryNorth(_) | Return::South(_) => South,
        };
        Pulse(
            direction,
            duration,
            Phase::Returning {
                leg,
                left: left - duration,
                step,
            },
        )
    }

    fn returning(
        &mut self,
        f: CalibrationFrame,
        mut leg: Return,
        left: u32,
        step: u32,
        dec_enabled: bool,
    ) -> Transition {
        // The remaining East travel equals the net West pulse time.
        if let Return::East { samples, .. } = &mut leg {
            samples.push(f.sample(left));
        }
        if left > 0 {
            return Self::send_back(leg, left, step);
        }
        match leg {
            Return::RetryWest(initial) => self.restart_west(initial),
            Return::RetryNorth(ra) => Wait(Phase::Clearing(Clearing::new(ra, f, true))),
            Return::East {
                mut ra,
                samples,
                repeated,
            } => {
                if self.lost > 10 && !repeated {
                    return self.restart_west(ra.initial);
                }
                if let Some(fit) = fit_ra(&samples, repeated) {
                    ra.angle = (Vec2::default() - fit.motion).angle();
                    ra.rate = fit.motion.length();
                    ra.drift = fit.drift;
                }
                if !dec_enabled {
                    return Wait(Phase::Publish(ra));
                }
                self.clearing(f, Clearing::new(ra, f, false))
            }
            Return::South(measured) => {
                let south_px = measured.axes.to_mount(measured.north_end - f.pos).1;
                self.nudge(f, measured, south_px, 0)
            }
        }
    }

    fn restart_west(&mut self, initial: Vec2) -> Transition {
        self.lost = 0;
        Wait(Phase::RestartWest(initial))
    }

    fn clearing(&mut self, f: CalibrationFrame, mut state: Clearing) -> Transition {
        let step = self.cfg.step_ms;
        let dist = (f.pos - state.origin).length();
        let last = (state.previous.pos - state.origin).length();
        if state.steps > 0 {
            if (f.pos - state.previous.pos).length() >= self.cfg.clearing_px(state.ra.rate) {
                if state.accepted == 0 || dist > last {
                    state.accepted += 1;
                } else {
                    state.accepted = 0;
                }
            } else if dist < last {
                state.accepted = 0;
            }
        }
        let (origin, steps) = if state.accepted >= 3 {
            (state.previous, 1)
        } else if state.steps < (60000 / step).max(8) && dist < self.cfg.distance_px {
            state.steps += 1;
            state.previous = f;
            return Pulse(North, step, Phase::Clearing(state));
        } else if dist >= 3. {
            (f, 0)
        } else {
            return Failed(Failure::Backlash);
        };
        let cleared_px = (state.previous.pos - state.ra.initial).length();
        self.lost = 0;
        self.north(
            f,
            NorthLeg {
                ra: state.ra,
                origin,
                steps,
                cleared_px,
                repeated: state.repeated,
            },
        )
    }

    fn nudge(
        &self,
        f: CalibrationFrame,
        measured: Measured,
        south_px: f64,
        count: u8,
    ) -> Transition {
        let axes = measured.axes;
        let v = f.pos - measured.initial;
        let north = measured.north_end - measured.initial;
        let distance = v.length();
        let cosine = (v.0 * north.0 + v.1 * north.1) / (distance * north.length());
        let dec = axes.to_mount(v).1;
        if cosine > 40_f64.to_radians().cos()
            && count <= 3
            && distance > 2.
            && distance < self.cfg.distance_px + measured.cleared_px
            && dec * south_px > 0.
        {
            let next = Phase::Nudge {
                measured,
                south_px,
                count: count + 1,
            };
            let ms = (dec.abs().min(self.cfg.max_move_px) / axes.px_per_ms().1).floor() as u32;
            return Pulse(South, ms.min(self.cfg.step_ms), next);
        }
        Complete(axes)
    }
}

impl Clearing {
    fn new(ra: RaSolution, first: CalibrationFrame, repeated: bool) -> Self {
        Self {
            ra,
            origin: first.pos,
            previous: first,
            steps: 0,
            accepted: 0,
            repeated,
        }
    }
}

impl CalibrationFrame {
    fn sample(self, pulse_ms: u32) -> Sample {
        Sample {
            pulse_ms: f64::from(pulse_ms),
            time_ms: self.time_ms as f64,
            position: self.pos,
        }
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
