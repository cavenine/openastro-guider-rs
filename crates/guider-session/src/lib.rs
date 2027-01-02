//! One deterministic session. Inputs are serialized by the caller. Each issued
//! request needs one terminal reply, even on timeout or cancellation.
use Direction::*;
use Event::*;
#[cfg(feature = "worker")]
pub mod equipment;
mod guiding;
pub use guider_calibration::run::Settings as Calibration;
use guider_calibration::run::{Action, CalibrationFrame, Run};
pub use guider_core::guidance::{
    Axes, DecMode, Frame, Plan, Policy, Profile, Search, Settle, Star, StarStatus,
};
use guider_core::guidance::{Observation, Primary};
pub use guider_types::{Direction, Reply, Vec2};
use guiding::{Guiding, Target};

#[derive(Clone, Copy)]
pub struct Config {
    pub axes: Axes,
    pub seed: Vec2,
    pub search: Search,
    pub policy: Policy,
    pub profile: Profile,
    pub exposure_ms: u32,
    pub settle: Settle,
    /// Discard controller history after a gap between accepted frames.
    pub reset_gap_ms: u64,
}
impl Config {
    pub const REFERENCE_SIZE: (usize, usize) = (33, 33);
    pub const REFERENCE_SEED: Vec2 = Vec2(16., 16.);

    /// Deterministic SESSION-001 fixture, not a hardware profile.
    pub fn reference() -> Self {
        Self {
            axes: Axes::new(0., std::f64::consts::FRAC_PI_2, 0.004, 0.005).unwrap(),
            seed: Self::REFERENCE_SEED,
            search: Search {
                radius: 4,
                min_hfd: 0.,
                max_hfd: 99.,
                max_adu: 65535,
                ..Default::default()
            },
            policy: Policy {
                ra_ms: 300,
                dec_ms: 250,
                mode: DecMode::Auto,
            },
            profile: Profile::Identity,
            exposure_ms: 1000,
            settle: Settle {
                radius: 1.5,
                hold_ms: 2000,
                timeout_ms: 3000,
            },
            reset_gap_ms: 5000,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pause {
    Running,
    Corrections,
    Full,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    Transient,
    Reconnected,
    Fatal,
}
#[derive(Clone)]
pub enum Input {
    Guide,
    Recalibrate(Calibration),
    Single,
    Stop,
    PauseAt(Pause),
    Dither(Vec2, f64),
    Image(u64, Frame),
    FailedCapture(u64, Fault),
    Move(u64, Reply),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Rejected,
    SingleFrameComplete,
    LoopStopped,
    GuidingStarted,
    GuidingStopped,
    Paused(Pause),
    CalibrationStarted,
    Calibrated(Axes),
    CalibrationFailed,
    StarLost,
    Recovered,
    Dithered(Vec2),
    SettleBegin,
    Settling(bool, u64),
    SettleDone(bool, u64, u64),
    /// Requested and policy-limited durations before any equipment reply.
    Planned(Plan),
    /// Emitted only after observing completion of the dispatched axes.
    /// A zero move completes immediately. This is not a measure of sky motion.
    Correction(Vec2, Plan),
    CameraFailed,
    MountFailed,
}

/// The worker resolves Tracking to the configured crop, if there is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureArea {
    Full,
    Tracking,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    Capture(u64, u32, CaptureArea),
    Pulse(u64, Direction, u32),
}
impl Request {
    pub fn id(self) -> u64 {
        match self {
            Self::Capture(id, ..) | Self::Pulse(id, ..) => id,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Step {
    pub events: Vec<Event>,
    /// New work to dispatch once. A step can never queue a second request.
    pub request: Option<Request>,
    /// Signal a previously dispatched request. It still owes a terminal reply.
    pub cancel: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Axis {
    Ra,
    Dec,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pending {
    Capture,
    Walk,
    Guide { axis: Axis, delta: Vec2, plan: Plan },
}

struct CalibrationState {
    run: Run,
    frame: u64,
    reply: Reply,
}

enum Mode {
    Idle,
    Single,
    Acquiring,
    Calibrating(Box<CalibrationState>),
    Guiding(Guiding),
    Stopping { was_guiding: bool },
}

#[derive(Default)]
struct Retries {
    count: u8,
    refilled: bool,
}

impl Retries {
    fn allow(&mut self, fault: Fault) -> bool {
        if fault == Fault::Reconnected && self.count > 0 && !self.refilled {
            self.count = 0;
            self.refilled = true;
        }
        if fault == Fault::Fatal || self.count >= 2 {
            return false;
        }
        self.count += 1;
        true
    }
}

pub struct Session {
    config: Config,
    mode: Mode,
    pause: Pause,
    tracker: Primary,
    target: Target,
    missing_since: Option<u64>,
    retries: Retries,
    now: u64,
    id: u64,
    pending: Option<Pending>,
}
impl Session {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            mode: Mode::Idle,
            pause: Pause::Running,
            target: Target {
                lock: config.seed,
                average: None,
            },
            tracker: Primary::new(config.search, config.seed),
            missing_since: None,
            retries: Retries::default(),
            now: 0,
            id: 0,
            pending: None,
        }
    }
    /// The latest measurement includes unsuccessful detections for loss telemetry.
    pub fn measurement(&self) -> Option<Star> {
        self.tracker.measurement()
    }
    pub fn lock_position(&self) -> Vec2 {
        self.target.lock
    }
    pub fn average_distance(&self) -> Option<f64> {
        self.target.average
    }

    /// Stale or duplicate replies are ignored. An outstanding request remains
    /// owned by the caller while subsequent commands emit telemetry.
    pub fn step(&mut self, now: u64, input: Input) -> Step {
        let mut out = Step::default();
        if now < self.now {
            out.events.push(Rejected);
            return out;
        }
        self.now = now;
        match input {
            Input::Move(id, reply) => self.move_done(id, reply, &mut out),
            Input::Image(id, image) => self.capture_done(id, Ok(image), &mut out),
            Input::FailedCapture(id, fault) => self.capture_done(id, Err(fault), &mut out),
            Input::Stop => self.stop(&mut out),
            Input::PauseAt(p) => self.pause(p, &mut out.events),
            command => self.command(command, &mut out.events),
        }
        self.schedule(&mut out);
        out
    }

    fn command(&mut self, command: Input, events: &mut Vec<Event>) {
        if let Mode::Guiding(g) = &mut self.mode
            && self.pause == Pause::Running
            && self.pending == Some(Pending::Capture)
        {
            g.command(command, &self.config, self.now, &mut self.target, events);
            return;
        }
        let mode = match (&self.mode, command) {
            (Mode::Idle, Input::Guide) => Mode::Acquiring,
            (Mode::Idle, Input::Single) => Mode::Single,
            (Mode::Idle, Input::Recalibrate(cfg)) if self.config.policy.mode != DecMode::Off => {
                let Some(run) = Run::new(cfg) else {
                    events.push(Rejected);
                    return;
                };
                events.push(CalibrationStarted);
                Mode::Calibrating(Box::new(CalibrationState {
                    run,
                    frame: 0,
                    reply: Reply::Observed,
                }))
            }
            _ => {
                events.push(Rejected);
                return;
            }
        };
        *self = Self {
            mode,
            now: self.now,
            id: self.id,
            ..Self::new(self.config)
        };
    }

    fn pause(&mut self, pause: Pause, events: &mut Vec<Event>) {
        if matches!(self.mode, Mode::Idle) {
            events.push(Rejected);
            return;
        }
        if let Mode::Guiding(g) = &mut self.mode {
            g.control.reset();
        }
        if self.pause == Pause::Full {
            self.target.average = None;
        }
        self.cancel_deferred_dec();
        self.pause = pause;
        events.push(Paused(pause));
    }

    fn cancel_deferred_dec(&mut self) {
        if let Some(Pending::Guide {
            axis: Axis::Ra,
            plan,
            ..
        }) = &mut self.pending
            && plan.limited.1 != 0
        {
            // A suppressed pulse was never dispatched or limited by equipment.
            plan.requested.1 = 0;
            plan.limited.1 = 0;
        }
    }

    fn stop(&mut self, out: &mut Step) {
        let was_guiding = match &mut self.mode {
            Mode::Idle | Mode::Stopping { .. } => return,
            Mode::Single => false,
            Mode::Acquiring => {
                out.events.push(SettleDone(false, 0, 0));
                false
            }
            Mode::Calibrating(_) => {
                out.events.push(CalibrationFailed);
                out.events.push(SettleDone(false, 0, 0));
                false
            }
            Mode::Guiding(g) => {
                g.finish_settle(false, &mut out.events);
                true
            }
        };
        self.cancel_deferred_dec();
        self.mode = Mode::Stopping { was_guiding };
        out.cancel = self.pending.map(|_| self.id);
        if self.pending != Some(Pending::Capture) {
            out.events.push(LoopStopped);
        }
    }

    fn schedule(&mut self, out: &mut Step) {
        if self.pending.is_some() {
            return;
        }
        let area = match &self.mode {
            Mode::Idle => return,
            Mode::Stopping { was_guiding } => {
                if *was_guiding {
                    out.events.push(GuidingStopped);
                }
                self.mode = Mode::Idle;
                return;
            }
            _ if self.pause == Pause::Full => return,
            Mode::Guiding(g) => g.area,
            _ => CaptureArea::Full,
        };
        self.id += 1;
        self.pending = Some(Pending::Capture);
        out.request = Some(Request::Capture(self.id, self.config.exposure_ms, area));
    }

    fn move_done(&mut self, id: u64, reply: Reply, out: &mut Step) {
        if self.id != id {
            return;
        }
        match self.pending {
            Some(Pending::Walk) => {
                self.pending = None;
                if let Mode::Calibrating(walk) = &mut self.mode {
                    walk.reply = reply;
                }
            }
            Some(Pending::Guide { axis, delta, plan }) => {
                self.pending = None;
                if reply == Reply::Observed {
                    if let Mode::Guiding(g) = &mut self.mode
                        && axis == Axis::Ra
                        && plan.limited.1 != 0
                    {
                        g.direction(self.config.policy.mode, plan.limited.1);
                        self.dec(delta, plan, out);
                        return;
                    }
                    out.events.push(Correction(delta, plan));
                }
                if let Mode::Guiding(g) = &mut self.mode
                    && g.failed_move(reply)
                {
                    out.events.push(MountFailed);
                    self.stop(out);
                }
            }
            _ => {}
        }
    }

    fn capture_done(&mut self, id: u64, result: Result<Frame, Fault>, out: &mut Step) {
        if self.pending != Some(Pending::Capture) || self.id != id {
            return;
        }
        self.pending = None;
        match self.mode {
            Mode::Stopping { .. } => out.events.push(LoopStopped),
            Mode::Single => {
                out.events.push(if result.is_ok() {
                    SingleFrameComplete
                } else {
                    CameraFailed
                });
                self.stop(out);
            }
            _ if self.pause == Pause::Full => {}
            _ => match result {
                Ok(image) => self.measure(image, out),
                Err(fault) => self.failed_capture(fault, out),
            },
        }
    }

    fn failed_capture(&mut self, fault: Fault, out: &mut Step) {
        if !self.retries.allow(fault) || matches!(self.mode, Mode::Acquiring) {
            out.events.push(CameraFailed);
            self.stop(out);
        } else if let Mode::Guiding(g) = &mut self.mode {
            g.loss(self.now, Observation::Drop, &mut out.events);
        }
    }

    fn measure(&mut self, image: Frame, out: &mut Step) {
        self.retries = Retries::default();
        let size = (image.width(), image.height());
        let position = self
            .tracker
            .measure(self.now, self.config.exposure_ms, &image);
        if position.is_some() && self.missing_since.take().is_some() {
            out.events.push(Recovered);
        }
        match &mut self.mode {
            Mode::Guiding(g) => {
                g.size = size;
                let Some(pos) = position else {
                    self.missing_since.get_or_insert(self.now);
                    g.loss(self.now, Observation::Lost, &mut out.events);
                    return;
                };
                let (mount, average) = self.target.measure(&self.config, pos);
                if self.pause != Pause::Running {
                    g.sample(self.now, Observation::Error(average), &mut out.events);
                    return;
                }
                let plan = g.correct(&self.config, self.now, mount, average, &mut out.events);
                if plan.limited.0 == 0 && plan.limited.1 != 0 {
                    g.direction(self.config.policy.mode, plan.limited.1);
                }
                self.dispatch(mount, plan, out);
            }
            Mode::Calibrating(walk) => {
                walk.frame += 1;
                let Some(pos) = position else {
                    return self.searching(out);
                };
                if self.pause == Pause::Running {
                    let frame = CalibrationFrame {
                        number: walk.frame,
                        time_ms: self.now,
                        pos,
                        reply: walk.reply,
                    };
                    let action = walk
                        .run
                        .advance(frame, self.config.policy.mode != DecMode::Off);
                    self.calibrate(action, pos, size, out);
                }
            }
            _ => match position {
                None => self.searching(out),
                Some(pos) if self.pause == Pause::Running => self.start_guiding(pos, size, out),
                Some(_) => {}
            },
        }
    }

    fn searching(&mut self, out: &mut Step) {
        out.events.push(StarLost);
        let since = *self.missing_since.get_or_insert(self.now);
        if self.now - since >= self.config.settle.timeout_ms {
            self.stop(out);
        }
    }

    fn calibrate(&mut self, action: Action, pos: Vec2, size: (usize, usize), out: &mut Step) {
        match action {
            Action::Pulse(dir, ms) => self.pulse(dir, ms, Pending::Walk, out),
            Action::Wait => (),
            Action::Complete(axes) => {
                self.config.axes = axes;
                self.target.lock = pos;
                out.events.push(Calibrated(axes));
                self.start_guiding(pos, size, out);
            }
            _ => self.stop(out),
        }
    }

    fn start_guiding(&mut self, pos: Vec2, size: (usize, usize), out: &mut Step) {
        self.target.measure(&self.config, pos);
        self.mode = Mode::Guiding(Guiding::start(
            &self.config,
            self.now,
            size,
            &mut out.events,
        ));
    }

    fn dispatch(&mut self, mount: Vec2, plan: Plan, out: &mut Step) {
        out.events.push(Planned(plan));
        let (ra, dec) = plan.limited;
        if ra != 0 {
            self.pulse(
                if ra > 0 { West } else { East },
                ra.unsigned_abs(),
                Pending::Guide {
                    axis: Axis::Ra,
                    delta: mount,
                    plan,
                },
                out,
            );
        } else if dec != 0 {
            self.dec(mount, plan, out);
        } else {
            out.events.push(Correction(mount, plan));
        }
    }

    fn dec(&mut self, delta: Vec2, plan: Plan, out: &mut Step) {
        let dec = plan.limited.1;
        self.pulse(
            if dec > 0 { South } else { North },
            dec.unsigned_abs(),
            Pending::Guide {
                axis: Axis::Dec,
                delta,
                plan,
            },
            out,
        );
    }

    fn pulse(&mut self, dir: Direction, ms: u32, work: Pending, out: &mut Step) {
        self.id += 1;
        self.pending = Some(work);
        out.request = Some(Request::Pulse(self.id, dir, ms));
    }
}
