//! Guide target measurements and the active guide loop.
use crate::{CaptureArea, Config, DecMode, Event, Event::*, Input, Plan, Reply, Vec2};
use guider_core::guidance::{Controllers, Observation, Progress, dither};

/// The last measured distance and lock remain visible to telemetry after Stop.
pub(super) struct Target {
    pub lock: Vec2,
    pub average: Option<f64>,
}

impl Target {
    pub fn measure(&mut self, config: &Config, position: Vec2) -> (Vec2, f64) {
        let error = position - self.lock;
        let mount = config.axes.to_mount(error);
        let distance = if config.policy.mode == DecMode::Off {
            mount.0.abs()
        } else {
            error.length()
        };
        let avg = self.average.get_or_insert(distance);
        *avg += 0.3 * (distance - *avg);
        (mount, *avg)
    }
}

enum Override {
    Dither,
    UntilFirstNormalMove,
    None,
}

pub(super) struct Guiding {
    pub control: Controllers,
    pub size: (usize, usize),
    pub area: CaptureArea,
    offset: Vec2,
    settle: Option<(Progress, Override)>,
    failures: u8,
    last_good: Option<u64>,
}

impl Guiding {
    pub fn start(config: &Config, now: u64, size: (usize, usize), events: &mut Vec<Event>) -> Self {
        events.extend([GuidingStarted, SettleBegin]);
        Self {
            size,
            offset: Vec2::default(),
            area: CaptureArea::Tracking,
            control: config.profile.build(),
            settle: Some((config.settle.begin(now), Override::UntilFirstNormalMove)),
            failures: 0,
            last_good: None,
        }
    }

    pub fn command(
        &mut self,
        command: Input,
        config: &Config,
        now: u64,
        target: &mut Target,
        events: &mut Vec<Event>,
    ) {
        if self.settle.is_some() {
            events.push(Rejected);
            return;
        }
        let policy = match command {
            Input::Guide => Override::UntilFirstNormalMove,
            Input::Dither(mut step, amount) => {
                if config.policy.mode == DecMode::Off {
                    step.1 = 0.;
                }
                let Some((next, applied)) = dither(
                    config.axes,
                    target.lock,
                    self.size,
                    self.offset,
                    step,
                    amount,
                ) else {
                    events.push(Rejected);
                    return;
                };
                target.lock = next;
                self.offset = self.offset + applied;
                target.average = target.average.map(|v| v + applied.length());
                self.control.reset();
                events.push(Dithered(applied));
                Override::Dither
            }
            _ => {
                events.push(Rejected);
                return;
            }
        };
        self.settle = Some((config.settle.begin(now), policy));
        events.push(SettleBegin);
    }

    pub fn finish_settle(&mut self, ok: bool, events: &mut Vec<Event>) {
        if let Some((s, _)) = self.settle.take() {
            let (frames, drops) = s.counts();
            events.push(SettleDone(ok, frames, drops));
        }
    }
    pub fn sample(&mut self, now: u64, obs: Observation, events: &mut Vec<Event>) {
        if let Some((s, _)) = &mut self.settle {
            let locked = matches!(obs, Observation::Error(_));
            if let Some(ok) = s.observe(now, obs) {
                self.finish_settle(ok, events);
            } else {
                events.push(Settling(locked, s.in_range_ms(now)));
            }
        }
    }

    pub fn loss(&mut self, now: u64, obs: Observation, events: &mut Vec<Event>) {
        // A reacquired star may lie outside the old ROI. Only a new guide
        // run can select that original crop again.
        self.area = CaptureArea::Full;
        self.control.reset();
        events.push(StarLost);
        self.sample(now, obs, events);
    }

    pub fn correct(
        &mut self,
        config: &Config,
        now: u64,
        mount: Vec2,
        average: f64,
        events: &mut Vec<Event>,
    ) -> Plan {
        if let Some(t) = self.last_good.replace(now)
            && now - t > config.reset_gap_ms
        {
            self.control.reset();
        }
        let correction = self.control.correct(mount);
        let mut policy = config.policy;
        if matches!(
            self.settle,
            Some((_, Override::Dither | Override::UntilFirstNormalMove))
        ) && policy.mode != DecMode::Off
        {
            policy.mode = DecMode::Auto;
        }
        self.sample(now, Observation::Error(average), events);
        policy
            .plan(config.axes, correction)
            .expect("finite image coordinates and validated axes")
    }

    pub fn direction(&mut self, mode: DecMode, dec: i32) {
        if let Some((_, policy @ Override::UntilFirstNormalMove)) = &mut self.settle
            && matches!(
                (mode, dec > 0),
                (DecMode::South, true) | (DecMode::North, false)
            )
        {
            *policy = Override::None;
        }
    }

    pub fn failed_move(&mut self, reply: Reply) -> bool {
        if reply == Reply::Observed {
            self.failures = 0;
        } else {
            self.failures += 1;
        }
        self.failures >= 10
    }
}
