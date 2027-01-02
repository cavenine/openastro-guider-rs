//! Single-call RPC subset for the fixed Bridge simulator profile.
use crate::{
    Snapshot, event,
    rpc::{RpcError, parameter},
};
use guider_session::{Settle, Vec2};
use serde_json::Value;

pub const MOUNT: &str = "Bridge Simulator";

pub(super) const EXPOSURE_MS: u32 = 1000;
pub(super) const DEC_MODE: &str = "Auto";

pub enum Command {
    Connect(bool),
    Guide(Settle),
    Dither(f64, Settle),
    Stop,
}
fn settle(p: &Value) -> Option<Settle> {
    let radius = p["pixels"].as_f64().filter(|r| *r > 0.)?;
    let seconds = |key: &str| p[key].as_u64()?.checked_mul(1000);
    let hold_ms = seconds("time")?;
    let timeout_ms = seconds("timeout")?;
    (timeout_ms > hold_ms).then_some(Settle {
        radius,
        hold_ms,
        timeout_ms,
    })
}

pub(super) fn parse(method: &str, p: &Value) -> Option<Command> {
    let first = |name| parameter(p, name, 0);
    match method {
        "set_connected" if parameter(p, "device", 1).is_none_or(|v| v == "all") => {
            Some(Command::Connect(first("connected")?.as_bool()?))
        }
        "guide"
            if !parameter(p, "recalibrate", 1).is_some_and(|v| v != false)
                && parameter(p, "roi", 2).is_none_or(Value::is_null) =>
        {
            Some(Command::Guide(settle(first("settle")?)?))
        }
        "dither" if parameter(p, "raOnly", 1)? == true => {
            let amount = first("amount")?
                .as_f64()
                .filter(|n| (0.0..=4.).contains(n) && *n > 0.)?;
            Some(Command::Dither(amount, settle(parameter(p, "settle", 2)?)?))
        }
        "stop_capture" => Some(Command::Stop),
        _ => None,
    }
}

impl Snapshot {
    pub fn bridge() -> Self {
        Self {
            mount: MOUNT,
            exposure_ms: EXPOSURE_MS,
            ..Self::default()
        }
    }

    pub fn shifted(&mut self, host: &str, ms: u64, lock: Vec2, step: Vec2) -> Value {
        self.tracking.as_mut().expect("dither while tracking").lock = [lock.0, lock.1];
        let mut e = event("GuidingDithered", host, ms);
        e["dx"] = step.0.into();
        e["dy"] = step.1.into();
        e
    }
}

pub(super) fn require_fixed(
    actual: Option<&Value>,
    expected: Value,
    message: &'static str,
) -> Result<Value, RpcError> {
    if actual == Some(&expected) {
        Ok(0.into())
    } else {
        Err(RpcError::rejected(message))
    }
}
