//! One framing and method table for all three daemon profiles.
use crate::{FORK, Setup, Snapshot, VERSION, bridge, setup};
use serde_json::{Value, json};

/// The daemon holds shared handles between calls and borrows the state for
/// one dispatch. Both forms have the same three profiles.
#[derive(Clone)]
pub enum Target<S, B> {
    ReadOnly,
    Simulator(S),
    Bridge(B),
}

pub struct Bridge<'a> {
    pub connected: bool,
    pub apply: &'a mut dyn FnMut(bridge::Command) -> Result<(), &'static str>,
}

pub(super) struct RpcError(i32, &'static str);
impl RpcError {
    pub(super) fn invalid(message: &'static str) -> Self {
        Self(-32602, message)
    }
    pub(super) fn rejected(message: &'static str) -> Self {
        Self(1, message)
    }
    fn reply(self, id: &Value) -> Value {
        json!({"jsonrpc":"2.0","error":{"code":self.0,"message":self.1},"id":id})
    }
}
pub fn oversized() -> Value {
    RpcError(-32603, "too big").reply(&Value::Null)
}

pub(super) fn parameter<'a>(params: &'a Value, name: &str, index: usize) -> Option<&'a Value> {
    params.get(name).or_else(|| params.get(index))
}

impl Target<&mut Setup, Bridge<'_>> {
    /// One complete line without terminator. None means notification only.
    pub fn dispatch(&mut self, view: &Snapshot, line: &[u8]) -> Option<Value> {
        let invalid = |message| Some(RpcError(-32600, message).reply(&Value::Null));
        match serde_json::from_slice::<Value>(line) {
            Ok(Value::Array(batch)) => {
                if matches!(self, Self::Bridge(_)) {
                    return invalid("single simulator call required");
                }
                if batch.is_empty() {
                    return invalid("invalid request - empty batch");
                }
                if batch.len() > 100 {
                    return invalid("batch request exceeds 100 calls");
                }
                let replies: Vec<_> = batch
                    .iter()
                    .filter_map(|req| self.call(view, req))
                    .collect();
                (!replies.is_empty()).then_some(Value::Array(replies))
            }
            Ok(obj @ Value::Object(_)) => self.call(view, &obj),
            _ => Some(RpcError(-32700, "invalid JSON request").reply(&Value::Null)),
        }
    }

    fn call(&mut self, view: &Snapshot, req: &Value) -> Option<Value> {
        let id = &req["id"];
        if !req.is_object() {
            return Some(RpcError(-32600, "invalid request - request must be an object").reply(id));
        }
        let Some(method) = req["method"].as_str() else {
            return Some(RpcError(-32600, "invalid request - missing method").reply(id));
        };
        if req
            .get("params")
            .is_some_and(|p| !matches!(p, Value::Array(_) | Value::Object(_)))
        {
            return Some(
                RpcError::invalid("invalid params - params must be an array or object").reply(id),
            );
        }
        // Validate the envelope before invoking a command, then suppress valid notifications.
        let result = self.invoke(view, method, &req["params"]);
        req.get("id")?;
        Some(match result {
            Ok(value) => json!({"jsonrpc":"2.0","result":value,"id":id}),
            Err(e) => e.reply(id),
        })
    }

    fn invoke(&mut self, view: &Snapshot, method: &str, p: &Value) -> Result<Value, RpcError> {
        use Target::{Bridge, ReadOnly, Simulator};
        let first = |name| parameter(p, name, 0);
        let ok = |()| Value::from(0);
        match (method, self) {
            ("get_version", _) => Ok(
                json!({"version":format!("{VERSION}-rs"),"phd_version":VERSION,"phd_subver":"rs","msg_version":1,"overlap_support":true,"fork":FORK}),
            ),
            ("get_app_state", _) => Ok(view.state().into()),
            ("get_paused", _) => Ok(false.into()),
            ("get_settling", _) => Ok(view.settling.into()),
            ("get_lock_position", _) => Ok(json!(view.tracking.map(|t| t.lock))),
            ("get_calibrated", Bridge(state)) => Ok(state.connected.into()),
            ("get_calibrated", ReadOnly | Simulator(_)) => Ok(view.tracking.is_some().into()),
            ("get_connected", target) => {
                let device = setup::device(p, 0)?;
                let connected = match target {
                    ReadOnly => false,
                    Simulator(s) => s.connected(device),
                    Bridge(state) => state.connected && device != Some(setup::Device::Rotator),
                };
                Ok(connected.into())
            }
            ("get_exposure", ReadOnly) => Ok(view.exposure_ms.into()),
            ("get_exposure", Simulator(s)) => Ok(s.exposure.into()),
            ("get_exposure", Bridge(_)) => Ok(bridge::EXPOSURE_MS.into()),
            ("get_current_equipment", ReadOnly) => Ok(json!({})),
            ("get_current_equipment", Simulator(s)) => Ok(s.equipment()),
            ("get_current_equipment", Bridge(state)) => Ok(
                json!({"camera":{"name":"Bridge Camera","connected":state.connected},"mount":{"name":bridge::MOUNT,"connected":state.connected}}),
            ),
            ("get_profile", Simulator(_) | Bridge(_)) => Ok(json!({"id":1,"name":"Simulator"})),
            ("get_profiles", Simulator(_) | Bridge(_)) => {
                Ok(json!([{"id":1,"name":"Simulator","selected":true}]))
            }
            ("get_pixel_scale", Simulator(_) | Bridge(_)) => Ok(json!(1.5)),
            ("get_lock_shift_params", Simulator(_) | Bridge(_)) => Ok(json!({"enabled":false})),
            ("get_camera_gain", Simulator(s)) => Ok(json!({"Gain":s.gain,"HasGainControl":true})),
            ("get_camera_gain", Bridge(_)) => Ok(json!({"HasGainControl":false})),
            ("get_dec_guide_mode", Simulator(s)) => Ok(s.mode.into()),
            ("get_dec_guide_mode", Bridge(_)) => Ok(bridge::DEC_MODE.into()),
            ("set_connected", Simulator(s)) => s.connect(p).map(ok),
            ("set_exposure", Simulator(s)) => s.set_exposure(first("exposure")).map(ok),
            ("set_camera_gain", Simulator(s)) => s.set_gain(first("gain")).map(ok),
            ("set_dec_guide_mode", Simulator(s)) => s.set_mode(first("mode")).map(ok),
            ("set_camera_gain", Bridge(_)) => Err(RpcError::rejected("no gain control")),
            ("set_exposure", Bridge(_)) => bridge::require_fixed(
                first("exposure"),
                bridge::EXPOSURE_MS.into(),
                "fixed 1000 ms exposure",
            ),
            ("set_dec_guide_mode", Bridge(_)) => bridge::require_fixed(
                first("mode"),
                bridge::DEC_MODE.into(),
                "fixed Auto Dec mode",
            ),
            ("guide" | "dither" | "stop_capture" | "set_connected", Bridge(state)) => {
                let cmd = bridge::parse(method, p)
                    .ok_or(RpcError::invalid("unsupported simulator parameters"))?;
                (state.apply)(cmd).map_err(RpcError::rejected).map(ok)
            }
            _ => Err(RpcError(-32601, "method not found")),
        }
    }
}
