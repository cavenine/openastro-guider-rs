//! PHD2 event server wire format. The caller owns timestamps and session state.
pub mod bridge;
pub mod log;
mod rpc;
mod setup;
mod telemetry;
use serde_json::{Value, json};
pub use setup::Setup;
pub use telemetry::ReplaySample;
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
}
pub use rpc::{Bridge, Target, oversized};
