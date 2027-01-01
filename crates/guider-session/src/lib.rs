//! One deterministic session. Inputs are serialized by the caller. Each issued
//! request needs one terminal reply, even on timeout or cancellation.
use Direction::*;
use Output::*;
use guider_calibration::run::{Action, Frame as Sample, Run};
pub use guider_calibration::run::{Direction, Reply, Settings as Calibration};
pub use guider_core::guidance::{
    Axes, DecMode, Frame, Plan, Policy, Profile, Search, Settle, Star, StarStatus, Vec2,
};
use guider_core::guidance::{Controllers, Observation, Primary, Progress, dither};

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
    /// Deterministic SESSION-001 fixture, not a hardware profile.
    pub fn reference() -> Self {
        Self {
            axes: Axes::new(0., std::f64::consts::FRAC_PI_2, 0.004, 0.005).unwrap(),
            seed: Vec2(16., 16.),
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
pub enum Output {
    Rejected,
    Capture(u64, u32),
    Cancel(u64),
    Pulse(u64, Direction, u32),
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
    Correction(Vec2, Plan),
    StepDone(Reply),
    CameraFailed,
    MountFailed,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pending {
    Capture,
    Walk,
    Guide(i32),
}
pub struct Session {
    config: Config,
    axes: Axes,
    lock: Vec2,
    offset: Vec2,
    size: (usize, usize),
    tracker: Primary,
    control: Controllers,
    settle: Option<Progress>,
    dithering: bool,
    average: Option<f64>,
    reverse: bool,
    missing_since: Option<u64>,
    run: Option<Run>,
    reply: Reply,
    frame: u64,
    active: bool,
    single: bool,
    guiding: bool,
    stopping: bool,
    pause: Pause,
    now: u64,
    last_good: Option<u64>,
    id: u64,
    pending: Option<Pending>,
    lost: bool,
    retries: u8,
    refilled: bool,
    failures: u8,
}
impl Session {
    /// The latest measurement includes unsuccessful detections for loss telemetry.
    pub fn measurement(&self) -> Option<Star> {
        self.tracker.measurement()
    }
    pub fn lock_position(&self) -> Vec2 {
        self.lock
    }
    pub fn average_distance(&self) -> Option<f64> {
        self.average
    }
    pub fn new(config: Config) -> Self {
        Self {
            config,
            axes: config.axes,
            lock: config.seed,
            offset: Vec2::default(),
            size: (0, 0),
            tracker: Primary::new(config.search, config.seed),
            control: config.profile.build(),
            settle: None,
            dithering: false,
            average: None,
            reverse: false,
            missing_since: None,
            run: None,
            reply: Reply::Observed,
            frame: 0,
            active: false,
            single: false,
            guiding: false,
            stopping: false,
            pause: Pause::Running,
            now: 0,
            last_good: None,
            id: 0,
            pending: None,
            lost: false,
            retries: 0,
            refilled: false,
            failures: 0,
        }
    }
    /// Events and requests share one ordering. Stale or duplicate replies have no effect.
    pub fn step(&mut self, now: u64, input: Input) -> Vec<Output> {
        let mut out = vec![];
        if now < self.now {
            return vec![Rejected];
        }
        self.now = now;
        match input {
            Input::Move(id, result) => {
                if id != self.id {
                    return out;
                }
                match self.pending {
                    Some(Pending::Guide(dec)) => {
                        self.pending = None;
                        if !self.stopping
                            && self.pause == Pause::Running
                            && result == Reply::Observed
                            && dec != 0
                        {
                            self.dec(dec, &mut out);
                        } else {
                            out.push(StepDone(result));
                            if result == Reply::Observed {
                                self.failures = 0;
                            } else {
                                self.failures += 1;
                            }
                            if self.failures >= 10 && !self.stopping {
                                out.push(MountFailed);
                                self.stop(&mut out);
                            }
                        }
                    }
                    Some(Pending::Walk) => {
                        self.pending = None;
                        self.reply = result;
                    }
                    _ => return out,
                }
            }
            Input::Image(id, image) => self.capture_done(id, Ok(image), &mut out),
            Input::FailedCapture(id, fault) => self.capture_done(id, Err(fault), &mut out),
            Input::Stop => {
                if self.active && !self.stopping {
                    self.stop(&mut out);
                }
            }

            Input::PauseAt(p) if self.active => {
                self.control.reset();
                if self.pause == Pause::Full {
                    self.average = None;
                }
                if let Some(Pending::Guide(_)) = self.pending {
                    self.pending = Some(Pending::Guide(0));
                }
                self.pause = p;
                out.push(Paused(p));
            }
            _ if self.stopping => return vec![Rejected],
            Input::Guide if self.ready() => self.begin_settle(&mut out),
            Input::Dither(step, amount) if self.ready() => {
                let step = if self.config.policy.mode == DecMode::Off {
                    Vec2(step.0, 0.)
                } else {
                    step
                };
                let Some((lock, applied)) =
                    dither(self.axes, self.lock, self.size, self.offset, step, amount)
                else {
                    return vec![Rejected];
                };
                self.lock = lock;
                self.offset = self.offset + applied;
                self.average = self.average.map(|v| v + applied.0.hypot(applied.1));
                self.control.reset();
                out.push(Dithered(applied));
                self.dithering = true;
                self.begin_settle(&mut out);
            }
            _ if self.active => return vec![Rejected],
            Input::PauseAt(_) | Input::Dither(..) => return vec![Rejected],
            command => {
                let mut next = Self::new(self.config);
                next.id = self.id;
                next.now = now;

                next.active = true;
                next.single = matches!(command, Input::Single);
                if let Input::Recalibrate(cfg) = command {
                    if self.config.policy.mode == DecMode::Off {
                        return vec![Rejected];
                    }
                    let Some(run) = Run::new(cfg) else {
                        return vec![Rejected];
                    };
                    next.run = Some(run);
                    out.push(CalibrationStarted);
                }
                *self = next;
            }
        }
        if self.pending.is_none() && self.active {
            if self.stopping {
                if self.guiding {
                    out.push(GuidingStopped);
                }
                self.active = false;
                self.stopping = false;
                self.guiding = false;
            } else if self.pause != Pause::Full {
                self.id += 1;
                self.pending = Some(Pending::Capture);
                out.push(Capture(self.id, self.config.exposure_ms));
            }
        }
        out
    }
    fn ready(&self) -> bool {
        self.guiding
            && self.settle.is_none()
            && self.pause == Pause::Running
            && self.pending == Some(Pending::Capture)
    }
    fn stop(&mut self, out: &mut Vec<Output>) {
        self.stopping = true;
        if self.pending.is_some() {
            out.push(Cancel(self.id));
        }
        if self.run.take().is_some() {
            out.push(CalibrationFailed);
        }
        if !self.guiding && !self.single {
            out.push(SettleDone(false, 0, 0));
        }
        self.finish_settle(false, out);
        if self.pending != Some(Pending::Capture) {
            out.push(LoopStopped);
        }
    }
    fn begin_settle(&mut self, out: &mut Vec<Output>) {
        self.reverse = !self.dithering;
        self.settle = Some(self.config.settle.begin(self.now));
        out.push(SettleBegin);
    }
    fn finish_settle(&mut self, ok: bool, out: &mut Vec<Output>) {
        if let Some(s) = self.settle.take() {
            let (frames, drops) = s.counts();
            self.dithering = false;
            self.reverse = false;
            out.push(SettleDone(ok, frames, drops));
        }
    }
    fn sample(&mut self, obs: Observation, out: &mut Vec<Output>) {
        if let Some(s) = self.settle.as_mut() {
            let locked = matches!(obs, Observation::Error(_));
            if let Some(ok) = s.observe(self.now, obs) {
                self.finish_settle(ok, out);
            } else {
                out.push(Settling(locked, s.in_range_ms(self.now)));
            }
        }
    }
    fn capture_done(&mut self, id: u64, result: Result<Frame, Fault>, out: &mut Vec<Output>) {
        if self.pending != Some(Pending::Capture) || self.id != id {
            return;
        }
        self.pending = None;
        if self.stopping {
            out.push(LoopStopped);
            return;
        }
        if self.single {
            out.push(if result.is_ok() {
                SingleFrameComplete
            } else {
                CameraFailed
            });
            self.stop(out);
            return;
        }
        if self.pause == Pause::Full {
            return;
        }
        let image = match result {
            Ok(img) => img,
            Err(fault) => {
                if fault == Fault::Reconnected && self.retries > 0 && !self.refilled {
                    self.retries = 0;
                    self.refilled = true;
                }
                if fault == Fault::Fatal
                    || self.retries >= 2
                    || !(self.guiding || self.run.is_some())
                {
                    out.push(CameraFailed);
                    self.stop(out);
                    return;
                }
                self.retries += 1;
                self.control.reset();
                if self.guiding {
                    out.push(StarLost);
                    self.sample(Observation::Drop, out);
                }
                return;
            }
        };
        self.retries = 0;
        self.refilled = false;
        self.frame += 1;
        self.size = (image.width(), image.height());
        let Some(pos) = self
            .tracker
            .measure(self.now, self.config.exposure_ms, &image)
        else {
            self.lost = true;
            self.control.reset();
            out.push(StarLost);
            self.sample(Observation::Lost, out);
            if !self.guiding
                && self.now - *self.missing_since.get_or_insert(self.now)
                    >= self.config.settle.timeout_ms
            {
                self.stop(out);
            }
            return;
        };
        self.missing_since = None;
        if self.lost {
            self.lost = false;
            out.push(Recovered);
        }
        if self.pause != Pause::Running && !self.guiding {
            return;
        }
        if let Some(run) = self.run.as_mut() {
            match run.advance(
                Sample {
                    number: self.frame,
                    time_ms: self.now,
                    pos,
                    reply: self.reply,
                },
                true,
            ) {
                Action::Pulse(dir, ms) => {
                    self.pulse(dir, ms, Pending::Walk, out);
                    return;
                }
                Action::Wait => return,
                Action::Complete(axes) => {
                    self.run = None;
                    self.axes = axes;
                    self.config.axes = axes;
                    self.lock = pos;
                    out.push(Calibrated(axes));
                }
                _ => {
                    self.stop(out);
                    return;
                }
            }
        }
        let error = pos - self.lock;
        let mount = self.axes.to_mount(error);
        let distance = if self.config.policy.mode == DecMode::Off {
            mount.0.abs()
        } else {
            error.0.hypot(error.1)
        };
        let avg = self.average.get_or_insert(distance);
        *avg += 0.3 * (distance - *avg);
        let reported = *avg;
        if !self.guiding {
            self.guiding = true;
            out.push(GuidingStarted);
            self.begin_settle(out);
            return;
        }

        if self.pause != Pause::Running {
            self.sample(Observation::Error(reported), out);
            return;
        }
        if let Some(t) = self.last_good.replace(self.now)
            && self.now - t > self.config.reset_gap_ms
        {
            self.control.reset();
        }

        let correction = self.control.correct(mount);
        let mut policy = self.config.policy;
        if (self.dithering || self.reverse) && policy.mode != DecMode::Off {
            policy.mode = DecMode::Auto;
        }
        self.sample(Observation::Error(reported), out);
        let plan = policy
            .plan(self.axes, correction)
            .expect("finite image coordinates and validated axes");
        out.push(Correction(mount, plan));
        let (ra, dec) = plan.limited;
        if ra != 0 {
            self.pulse(
                if ra > 0 { West } else { East },
                ra.unsigned_abs(),
                Pending::Guide(dec),
                out,
            );
        } else if dec != 0 {
            self.dec(dec, out);
        }
    }
    fn dec(&mut self, dec: i32, out: &mut Vec<Output>) {
        if matches!(
            (self.config.policy.mode, dec > 0),
            (DecMode::South, true) | (DecMode::North, false)
        ) {
            self.reverse = false;
        }
        self.pulse(
            if dec > 0 { South } else { North },
            dec.unsigned_abs(),
            Pending::Guide(0),
            out,
        );
    }
    fn pulse(&mut self, dir: Direction, ms: u32, work: Pending, out: &mut Vec<Output>) {
        self.id += 1;
        self.pending = Some(work);
        out.push(Pulse(self.id, dir, ms));
    }
}
#[cfg(feature = "worker")]
pub mod equipment;
