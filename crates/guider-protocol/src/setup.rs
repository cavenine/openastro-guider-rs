//! Volatile configuration of one isolated simulator. There are no network
//! addresses, physical equipment handles or persisted user profiles here.
use super::*;

pub struct Setup {
    exposure: u32,
    mode: &'static str,
    gain: u8,
    connected: [bool; 3],
}
const DEVICES: [&str; 3] = ["camera", "mount", "rotator"];
const DEVICE_ERROR: &str = r#"device must be "all", "camera", "mount" or "rotator""#;
impl Default for Setup {
    fn default() -> Self {
        Self {
            exposure: 1000,
            mode: "Auto",
            gain: 0,
            connected: [false; 3],
        }
    }
}
fn parameter<'a>(params: &'a Value, name: &str, index: usize) -> Option<&'a Value> {
    params.get(name).or_else(|| params.get(index))
}
pub(super) fn device(params: &Value, index: usize) -> Result<Option<usize>, ()> {
    let Some(v) = parameter(params, "device", index) else {
        return Ok(None);
    };
    let name = v.as_str().unwrap_or_default();
    if name.eq_ignore_ascii_case("all") {
        return Ok(None);
    }
    DEVICES
        .iter()
        .position(|d| d.eq_ignore_ascii_case(name))
        .map(Some)
        .ok_or(())
}

pub(super) fn connected(params: &Value, setup: Option<&Setup>) -> Result<Value, &'static str> {
    let flags = setup.map(|s| s.connected).unwrap_or_default();
    Ok(match device(params, 0).map_err(|_| DEVICE_ERROR)? {
        None => flags.into_iter().all(|v| v),
        Some(i) => flags[i],
    }
    .into())
}

impl Setup {
    pub(super) fn handle(&mut self, method: &str, params: &Value, id: &Value) -> Option<Value> {
        let invalid = |message| Some(error(id, -32602, message));
        let rejected = |message| Some(error(id, 1, message));
        let first = |name| parameter(params, name, 0);
        let result = match method {
            "get_profile" => json!({"id":1,"name":"Simulator"}),
            "get_profiles" => json!([{"id":1,"name":"Simulator","selected":true}]),
            "get_pixel_scale" => json!(1.5),
            "get_lock_shift_params" => json!({"enabled":false}),
            "get_current_equipment" => {
                let mut devices = json!({});
                for (name, connected) in DEVICES.into_iter().zip(self.connected) {
                    devices[name] =
                        json!({"name":format!("Simulator {name}"),"connected":connected});
                }
                devices
            }
            "set_connected" => {
                let Some(wanted) = first("connected").and_then(Value::as_bool) else {
                    return invalid("expected connected boolean param");
                };
                match device(params, 1) {
                    Ok(None) => self.connected.fill(wanted),
                    Ok(Some(i)) => self.connected[i] = wanted,
                    Err(()) => return invalid(DEVICE_ERROR),
                }
                0.into()
            }
            "get_exposure" => self.exposure.into(),
            "set_exposure" => {
                let Some(ms) = first("exposure").and_then(Value::as_i64) else {
                    return invalid("expected exposure param");
                };
                if !(1..=60000).contains(&ms) {
                    return rejected("could not set exposure duration");
                }
                self.exposure = ms as u32;
                0.into()
            }
            "get_camera_gain" => json!({"Gain":self.gain,"HasGainControl":true}),
            "set_camera_gain" => {
                let Some(value) = first("gain")
                    .and_then(Value::as_f64)
                    .filter(|v| (0.0..=100.).contains(v))
                else {
                    return invalid("expected gain param in range 0..100");
                };
                self.gain = value.round() as u8;
                0.into()
            }
            "get_dec_guide_mode" => self.mode.into(),
            "set_dec_guide_mode" => {
                let Some(mode) = first("mode").and_then(Value::as_str) else {
                    return rejected("expected mode param");
                };
                let Some(canonical) = ["Off", "Auto", "North", "South"]
                    .into_iter()
                    .find(|m| m.eq_ignore_ascii_case(mode))
                else {
                    return rejected("invalid dec guide mode param");
                };
                self.mode = canonical;
                0.into()
            }
            _ => return None,
        };
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
}
