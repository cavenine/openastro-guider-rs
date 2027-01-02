//! Serialized Alpaca v1 HTTP operations. Configure a dedicated worker per device.
mod camera;
mod gear;

pub use camera::AlpacaCamera;
pub use gear::{AlpacaMount, AlpacaRotator};
use guider_equipment::{Clock, Error, Result};
use serde_json::Value;
use std::{net::SocketAddr, time::Duration};

struct Endpoint {
    url: String,
    client: u32,
    transaction: u32,
    online: bool,
}
impl Endpoint {
    fn new(addr: SocketAddr, device: &str, index: u32, client: u32) -> Self {
        Self {
            url: format!("http://{addr}/api/v1/{device}/{index}"),
            client,
            transaction: 0,
            online: false,
        }
    }
    fn request(&mut self, op: &str, fields: Option<&str>, timeout: u64) -> Result<Value> {
        self.transaction = self.transaction.wrapping_add(1).max(1);
        let ids = format!(
            "ClientID={}&ClientTransactionID={}",
            self.client, self.transaction
        );
        // Never proxy, redirect or replay an actuator request on a pooled connection.
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_millis(timeout)))
            .build()
            .into();
        let url = format!("{}/{op}", self.url);
        let mut response = match fields {
            None => agent
                .get(format!("{url}?{ids}"))
                .header("Accept", "application/json")
                .call(),
            Some(form) => agent
                .put(url)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(format!("{ids}{form}")),
        }
        .map_err(|e| match e {
            ureq::Error::StatusCode(n) => Error::Http(n),
            _ => Error::Transport,
        })?;
        if !response.status().is_success() {
            return Err(Error::Invalid);
        }
        let bytes = response
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_vec()
            .map_err(|_| Error::Transport)?;
        let mut reply: Value = serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)?;
        if reply["ClientTransactionID"] != self.transaction {
            return Err(Error::Stale);
        }
        match reply["ErrorNumber"].as_i64() {
            Some(0) => Ok(reply.get_mut("Value").map(Value::take).unwrap_or_default()),
            // ASCOM NotImplemented, DriverError and NotConnected. Preserve
            // unclassified codes for device-specific diagnostics.
            Some(1024) => Err(Error::Unsupported),
            Some(1280) => Err(Error::TransientDriver),
            Some(1031) => {
                self.online = false;
                Err(Error::Offline)
            }
            Some(code) => Err(Error::Driver(code)),
            None => Err(Error::Invalid),
        }
    }
    fn get(&mut self, op: &str) -> Result<Value> {
        self.request(op, None, 5000)
    }
    fn flag(&mut self, op: &str) -> Result<bool> {
        self.get(op)?.as_bool().ok_or(Error::Invalid)
    }
    fn put(&mut self, op: &str, fields: &str) -> Result<()> {
        self.request(op, Some(fields), 5000)?;
        Ok(())
    }
    fn connect(&mut self, time: &mut dyn Clock, wanted: bool) -> Result<()> {
        self.online = false;
        if self.flag("connected")? != wanted {
            self.put("connected", &format!("&Connected={wanted}"))?;
            for _ in 0..100 {
                if self.flag("connected")? == wanted {
                    self.online = wanted;
                    return Ok(());
                }
                wait(time, 100)?;
            }
            return Err(Error::Timeout);
        }
        self.online = wanted;
        Ok(())
    }
}
fn wait(time: &mut dyn Clock, ms: u64) -> Result<()> {
    time.wait(ms).then_some(()).ok_or(Error::Cancelled)
}

/// Check the dedicated Bridge test process before making any device requests.
/// This simulator marker is a guard against misconfiguration, not authentication.
pub fn verify_simulator(port: u16, kind: &str) -> Result<()> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .into();
    let bytes = agent
        .get(format!(
            "http://127.0.0.1:{port}/management/v1/configureddevices"
        ))
        .call()
        .map_err(|_| Error::Transport)?
        .body_mut()
        .with_config()
        .limit(65536)
        .read_to_vec()
        .map_err(|_| Error::Transport)?;
    let reply: Value = serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)?;
    let [device] = reply["Value"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
    else {
        return Err(Error::Invalid);
    };
    if reply["ErrorNumber"] != 0
        || device["Vendor"] != "remotealpaca-fake"
        || device["DeviceType"] != kind
        || device["DeviceNumber"] != 0
    {
        return Err(Error::Invalid);
    }
    Ok(())
}
