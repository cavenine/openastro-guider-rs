//! PHD2 event server wire format. The caller owns timestamps and session state.
pub mod bridge;
mod setup;
mod telemetry;
use serde_json::{Value, json};
pub use setup::Setup;
use telemetry::Tracking;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const FORK: &str = "openastro-guider";
pub const MAX_LINE: usize = 1024;

#[derive(Clone, Copy)]
pub struct Snapshot {
    pub exposure_ms: u32,
    mount: &'static str,
    tracking: Option<Tracking>,
    settling: bool,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self {
            exposure_ms: 1000,
            mount: "Replay",
            tracking: None,
            settling: false,
        }
    }
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","error":{"code":code,"message":message},"id":id})
}

pub fn oversized() -> Value {
    error(&Value::Null, -32603, "too big")
}

pub fn event(name: &str, host: &str, ms: u64) -> Value {
    json!({"Event":name,"Host":host,"Inst":1,"Timestamp":ms as f64/1000.})
}

impl Snapshot {
    pub fn catch_up(&self, host: &str, ms: u64) -> Vec<Value> {
        let mut version = event("Version", host, ms);
        version["PHDVersion"] = VERSION.into();
        version["PHDSubver"] = "rs".into();
        version["OverlapSupport"] = true.into();
        version["MsgVersion"] = 1.into();
        version["Fork"] = FORK.into();
        let mut events = vec![version];
        if let Some(track) = self.tracking {
            events.extend(track.catch_up(host, ms, self.mount));
        }
        events.push(self.state_event(host, ms));
        events
    }
    /// One complete line without terminator. None means notification only.
    pub fn respond(&self, line: &[u8]) -> Option<Value> {
        self.dispatch(line, None)
    }
    pub fn dispatch(&self, line: &[u8], mut setup: Option<&mut Setup>) -> Option<Value> {
        let invalid = |message| Some(error(&Value::Null, -32600, message));
        match serde_json::from_slice::<Value>(line) {
            Ok(Value::Array(batch)) => {
                if batch.is_empty() {
                    return invalid("invalid request - empty batch");
                }
                if batch.len() > 100 {
                    return invalid("batch request exceeds 100 calls");
                }
                let replies: Vec<_> = batch
                    .iter()
                    .filter_map(|r| self.call(r, setup.as_deref_mut()))
                    .collect();
                (!replies.is_empty()).then_some(Value::Array(replies))
            }
            Ok(obj @ Value::Object(_)) => self.call(&obj, setup),
            _ => Some(error(&Value::Null, -32700, "invalid JSON request")),
        }
    }
    fn call(&self, req: &Value, mut setup: Option<&mut Setup>) -> Option<Value> {
        let id = &req["id"];
        if !req.is_object() {
            return Some(error(
                id,
                -32600,
                "invalid request - request must be an object",
            ));
        }
        let Some(method) = req["method"].as_str() else {
            return Some(error(id, -32600, "invalid request - missing method"));
        };
        if let Some(params) = req.get("params")
            && !matches!(params, Value::Array(_) | Value::Object(_))
        {
            return Some(error(
                id,
                -32602,
                "invalid params - params must be an array or object",
            ));
        }
        // Valid notifications still apply settings. Only their reply is suppressed.
        if let Some(result) = setup
            .as_deref_mut()
            .and_then(|s| s.handle(method, &req["params"], id))
        {
            return req.get("id").map(|_| result);
        }
        req.get("id")?;
        let result = match method {
            "get_version" => {
                json!({"version":format!("{VERSION}-rs"),"phd_version":VERSION,"phd_subver":"rs","msg_version":1,"overlap_support":true,"fork":FORK})
            }
            "get_app_state" => self.state().into(),
            "get_exposure" => self.exposure_ms.into(),
            "get_paused" => false.into(),
            "get_calibrated" => self.tracking.is_some().into(),
            "get_settling" => self.settling.into(),
            "get_lock_position" => json!(self.tracking.map(|t| t.lock)),
            "get_current_equipment" => json!({}),
            "get_connected" => match setup::connected(&req["params"], setup.as_deref()) {
                Ok(value) => value,
                Err(message) => return Some(error(id, -32602, message)),
            },
            _ => return Some(error(id, -32601, "method not found")),
        };
        Some(json!({"jsonrpc":"2.0","result":result,"id":id}))
    }
}
pub use telemetry::ReplaySample;
pub mod log;
