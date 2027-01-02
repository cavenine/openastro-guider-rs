//! Volatile configuration of one isolated simulator. There are no network
//! addresses, physical equipment handles or persisted user profiles here.
use crate::rpc::{RpcError, parameter};
use serde_json::{Value, json};

pub struct Setup {
    pub(super) exposure: u32,
    pub(super) mode: &'static str,
    pub(super) gain: u8,
    connected: [bool; DEVICES.len()],
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Device {
    Camera,
    Mount,
    Rotator,
}
const DEVICES: [(&str, Device); 3] = [
    ("camera", Device::Camera),
    ("mount", Device::Mount),
    ("rotator", Device::Rotator),
];
const DEVICE_ERROR: &str = r#"device must be "all", "camera", "mount" or "rotator""#;
impl Default for Setup {
    fn default() -> Self {
        Self {
            exposure: 1000,
            mode: "Auto",
            gain: 0,
            connected: [false; DEVICES.len()],
        }
    }
}
pub(super) fn device(params: &Value, index: usize) -> Result<Option<Device>, RpcError> {
    let Some(v) = parameter(params, "device", index) else {
        return Ok(None);
    };
    let name = v.as_str().unwrap_or_default();
    if name.eq_ignore_ascii_case("all") {
        return Ok(None);
    }
    DEVICES
        .into_iter()
        .find(|(label, _)| label.eq_ignore_ascii_case(name))
        .map(|(_, device)| Some(device))
        .ok_or(RpcError::invalid(DEVICE_ERROR))
}

impl Setup {
    pub(super) fn connected(&self, device: Option<Device>) -> bool {
        match device {
            None => self.connected.iter().all(|&v| v),
            Some(device) => self.connected[device as usize],
        }
    }

    pub(super) fn equipment(&self) -> Value {
        let mut devices = json!({});
        for (name, device) in DEVICES {
            let connected = self.connected[device as usize];
            devices[name] = json!({"name":format!("Simulator {name}"),"connected":connected});
        }
        devices
    }

    pub(super) fn connect(&mut self, params: &Value) -> Result<(), RpcError> {
        let wanted = parameter(params, "connected", 0)
            .and_then(Value::as_bool)
            .ok_or(RpcError::invalid("expected connected boolean param"))?;
        match device(params, 1)? {
            None => self.connected.fill(wanted),
            Some(device) => self.connected[device as usize] = wanted,
        }
        Ok(())
    }

    pub(super) fn set_exposure(&mut self, value: Option<&Value>) -> Result<(), RpcError> {
        let ms = value
            .and_then(Value::as_i64)
            .ok_or(RpcError::invalid("expected exposure param"))?;
        if !(1..=60000).contains(&ms) {
            return Err(RpcError::rejected("could not set exposure duration"));
        }
        self.exposure = ms as u32;
        Ok(())
    }

    pub(super) fn set_gain(&mut self, value: Option<&Value>) -> Result<(), RpcError> {
        let gain = value
            .and_then(Value::as_f64)
            .filter(|v| (0.0..=100.).contains(v))
            .ok_or(RpcError::invalid("expected gain param in range 0..100"))?;
        self.gain = gain.round() as u8;
        Ok(())
    }

    pub(super) fn set_mode(&mut self, value: Option<&Value>) -> Result<(), RpcError> {
        let mode = value
            .and_then(Value::as_str)
            .ok_or(RpcError::rejected("expected mode param"))?;
        self.mode = ["Off", "Auto", "North", "South"]
            .into_iter()
            .find(|m| m.eq_ignore_ascii_case(mode))
            .ok_or(RpcError::rejected("invalid dec guide mode param"))?;
        Ok(())
    }
}
