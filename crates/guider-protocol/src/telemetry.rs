use crate::{Snapshot, event, log};
use guider_session::{Event, Star, Vec2};
use serde_json::Value;

#[derive(Clone, Copy)]
pub(super) struct Tracking {
    pub lock: [f64; 2],
    star: Option<Vec2>,
}
impl Tracking {
    pub fn catch_up(self, host: &str, ms: u64, mount: &str) -> Vec<Value> {
        let position = |name, x: f64, y: f64| {
            let mut e = event(name, host, ms);
            e["X"] = x.into();
            e["Y"] = y.into();
            e
        };
        let mut events = vec![position("LockPositionSet", self.lock[0], self.lock[1])];
        if let Some(Vec2(x, y)) = self.star {
            events.push(position("StarSelected", x, y))
        }
        let mut calibrated = event("CalibrationComplete", host, ms);
        calibrated["Mount"] = mount.into();
        events.push(calibrated);
        if self.star.is_some() {
            events.push(event("StartGuiding", host, ms))
        }
        events
    }
}
impl Snapshot {
    pub fn state(&self) -> &'static str {
        match self.tracking {
            None => "Stopped",
            Some(Tracking { star: None, .. }) => "LostLock",
            _ => "Guiding",
        }
    }
    pub(super) fn state_event(&self, host: &str, ms: u64) -> Value {
        let mut e = event("AppState", host, ms);
        e["State"] = self.state().into();
        e
    }
    pub fn settle_done(&mut self, host: &str, ms: u64, ok: bool, total: u64, drops: u64) -> Value {
        self.settling = false;
        let mut e = event("SettleDone", host, ms);
        e["Status"] = u8::from(!ok).into();
        e["TotalFrames"] = total.into();
        e["DroppedFrames"] = drops.into();
        if !ok {
            e["Error"] = "settling failed".into()
        }
        e
    }
    /// Reference replay has perpendicular camera axes and Identity control.
    /// The replay never sends a real pulse or claims a measured move time.
    pub fn replay(
        &mut self,
        host: &str,
        utc_ms: u64,
        sample: ReplaySample,
        outputs: &[Event],
    ) -> Vec<Value> {
        let ReplaySample {
            frame,
            elapsed_ms,
            lock,
            star,
            average,
            hold_ms,
        } = sample;
        let position = Vec2(star.x, star.y);
        let distance = (average * 100.).round() / 100.;
        let make = |name| event(name, host, utc_ms);
        let step = |name| {
            let mut e = make(name);
            e["Frame"] = frame.into();
            e["StarMass"] = star.mass.round().into();
            e["HFD"] = ((star.hfd * 100.).round() / 100.).into();
            e["SNR"] = ((star.snr * 100.).round() / 100.).into();
            e["AvgDist"] = distance.into();
            e["Time"] = (elapsed_ms as f64 / 1000.).into();
            e
        };
        let mut events = vec![];
        for output in outputs {
            match *output {
                Event::GuidingStarted => {
                    self.tracking = Some(Tracking {
                        lock: [lock.0, lock.1],
                        star: Some(position),
                    });
                    events.push(make("StartGuiding"));
                    events.push(self.state_event(host, utc_ms));
                }
                Event::StarLost => {
                    if let Some(t) = &mut self.tracking {
                        t.star = None
                    }
                    let mut loss = step("StarLost");
                    loss["ErrorCode"] = log::error_code(star.status, true).into();
                    events.push(loss);
                    events.push(self.state_event(host, utc_ms));
                }
                Event::Recovered => {
                    if let Some(t) = &mut self.tracking {
                        t.star = Some(position)
                    }
                    events.push(self.state_event(host, utc_ms));
                }
                Event::SettleBegin => {
                    self.settling = true;
                    events.push(make("SettleBegin"))
                }
                Event::Settling(locked, ms) => {
                    let mut e = make("Settling");
                    e["StarLocked"] = locked.into();
                    e["Time"] = (ms as f64 / 1000.).into();
                    e["SettleTime"] = (hold_ms as f64 / 1000.).into();
                    e["Distance"] = distance.into();
                    events.push(e)
                }
                Event::SettleDone(ok, total, drops) => {
                    let e = self.settle_done(host, utc_ms, ok, total, drops);
                    events.push(e)
                }
                Event::Correction(Vec2(x, y), plan) => {
                    self.tracking = Some(Tracking {
                        lock: [lock.0, lock.1],
                        star: Some(position),
                    });
                    let mut e = step("GuideStep");
                    e["Mount"] = self.mount.into();
                    if plan.requested.0 != plan.limited.0 {
                        e["RALimited"] = true.into()
                    }
                    if plan.requested.1 != plan.limited.1 {
                        e["DecLimited"] = true.into()
                    }
                    for (axis, delta, ms, negative, positive, raw) in [
                        ("RA", x, plan.limited.0, "East", "West", "dx"),
                        ("DEC", y, plan.limited.1, "North", "South", "dy"),
                    ] {
                        let delta = (delta * 1000.).round() / 1000.;
                        e[raw] = delta.into();
                        e[format!("{axis}DistanceRaw")] = delta.into();
                        e[format!("{axis}DistanceGuide")] = delta.into();
                        if ms != 0 {
                            e[format!("{axis}Duration")] = ms.unsigned_abs().into();
                            e[format!("{axis}Direction")] =
                                if ms > 0 { positive } else { negative }.into();
                        }
                    }
                    events.push(e)
                }
                Event::GuidingStopped => {
                    self.tracking = None;
                    events.push(make("GuidingStopped"));
                    events.push(self.state_event(host, utc_ms))
                }
                _ => {}
            }
        }
        events
    }
}
pub struct ReplaySample {
    pub frame: u64,
    pub elapsed_ms: u64,
    pub lock: Vec2,
    pub star: Star,
    pub average: f64,
    pub hold_ms: u64,
}
