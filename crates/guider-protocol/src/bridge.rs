//! Single-call RPC subset for the fixed Bridge simulator profile.
use super::*;
use guider_session::{Settle, Vec2};

pub const MOUNT: &str = "Bridge Simulator";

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

fn parse(method: &str, p: &Value) -> Option<Command> {
    let first = |name: &str| p.get(name).or_else(|| p.get(0));
    match method {
        "set_connected"
            if p.get(1)
                .or_else(|| p.get("device"))
                .is_none_or(|v| v == "all") =>
        {
            Some(Command::Connect(first("connected")?.as_bool()?))
        }
        "guide"
            if !p
                .get("recalibrate")
                .or_else(|| p.get(1))
                .is_some_and(|v| v != false)
                && p["roi"].is_null()
                && p[2].is_null() =>
        {
            Some(Command::Guide(settle(first("settle")?)?))
        }
        "dither" if p.get("raOnly").or_else(|| p.get(1))? == true => {
            let amount = first("amount")?
                .as_f64()
                .filter(|n| (0.0..=4.).contains(n) && *n > 0.)?;
            Some(Command::Dither(
                amount,
                settle(p.get("settle").or_else(|| p.get(2))?)?,
            ))
        }
        "stop_capture" => Some(Command::Stop),
        _ => None,
    }
}

impl Snapshot {
    pub fn bridge() -> Self {
        Self {
            mount: MOUNT,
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

    pub fn bridge_call(
        &self,
        line: &[u8],
        connected: bool,
        apply: &mut dyn FnMut(Command) -> Result<(), &'static str>,
    ) -> Option<Value> {
        let req = match serde_json::from_slice::<Value>(line) {
            Ok(Value::Array(_)) => {
                return Some(error(
                    &Value::Null,
                    -32600,
                    "single simulator call required",
                ));
            }
            Ok(obj) => obj,
            Err(_) => return self.respond(line),
        };
        if req
            .get("params")
            .is_some_and(|p| !matches!(p, Value::Object(_) | Value::Array(_)))
        {
            return self.call(&req, None);
        }
        let id = &req["id"];
        let p = &req["params"];
        let method = req["method"].as_str().unwrap_or_default();
        let result = match method {
            "guide" | "dither" | "stop_capture" | "set_connected" => {
                let Some(command) = parse(method, p) else {
                    return req
                        .get("id")
                        .map(|_| error(id, -32602, "unsupported simulator parameters"));
                };
                match apply(command) {
                    Ok(()) => 0.into(),
                    Err(message) => return req.get("id").map(|_| error(id, 1, message)),
                }
            }
            "get_connected" => match setup::device(p, 0) {
                Ok(Some(2)) => false.into(),
                Ok(_) => connected.into(),
                Err(()) => return self.call(&req, None),
            },
            "get_calibrated" => connected.into(),
            "get_current_equipment" => {
                json!({"camera":{"name":"Bridge Camera","connected":connected},"mount":{"name":MOUNT,"connected":connected}})
            }
            "get_camera_gain" => json!({"HasGainControl":false}),
            "set_camera_gain" => return req.get("id").map(|_| error(id, 1, "no gain control")),
            "set_exposure" if p[0] != 1000 => {
                return req
                    .get("id")
                    .map(|_| error(id, 1, "fixed 1000 ms exposure"));
            }
            "set_dec_guide_mode" if p["mode"] != "Auto" => {
                return req.get("id").map(|_| error(id, 1, "fixed Auto Dec mode"));
            }
            _ => return self.call(&req, Some(&mut Setup::default())),
        };
        req.get("id")
            .map(|_| json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
}
