//! Session publication shared by replay, the equipment bridge and network clients.
pub mod bridge;
pub mod http;
pub mod replay;

use guider_protocol::Snapshot;
use serde_json::Value;
use std::{
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::broadcast;

/// PHD2 uses HTTP port 8080 for the default RPC listener on 4400.
pub const DATA_PORT_OFFSET: u16 = 8080 - 4400;

pub fn utc_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub type Update = (Snapshot, Arc<Vec<Value>>);
pub struct Hub {
    pub images: Arc<http::Images>,
    pub host: Arc<str>,
    current: Mutex<Snapshot>,
    updates: broadcast::Sender<Update>,
}
impl Hub {
    pub fn new(host: Arc<str>) -> Self {
        Self {
            images: Arc::default(),
            host,
            current: Mutex::default(),
            updates: broadcast::channel(32).0,
        }
    }
    // Snapshot and subscription must cover the same point in the event stream.
    // No client code, I/O or serialization runs under this lock.
    pub fn subscribe(&self) -> (Snapshot, broadcast::Receiver<Update>) {
        let view = self.current.lock().unwrap();
        (*view, self.updates.subscribe())
    }
    pub fn publish(&self, next: Snapshot, events: Vec<Value>) {
        let mut view = self.current.lock().unwrap();
        *view = next;
        let _ = self.updates.send((next, Arc::new(events)));
    }
}
