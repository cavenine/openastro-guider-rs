pub mod harness;
#[allow(dead_code)]
#[path = "../../guider-alpaca/tests/support/mod.rs"]
mod support;
use guider_session::Config;
use harness::{DEADLINE, Daemon, connect, line};
use serde_json::{Value, json};
use std::{
    io::{BufReader, Write},
    net::{SocketAddr, TcpStream},
    process::Command,
    time::{Duration, Instant},
};
use support::Fake;

struct Client(BufReader<TcpStream>, Vec<Value>);
impl Client {
    fn open(addr: SocketAddr) -> Self {
        let mut c = Self(connect(addr), vec![]);
        c.event("Version");
        c
    }
    fn event(&mut self, name: &str) -> Value {
        for _ in 0..30 {
            if let Some(i) = self.1.iter().position(|v| v["Event"] == name) {
                return self.1.remove(i);
            }
            let v = line(&mut self.0);
            self.1.push(v);
        }
        panic!("missing {name}");
    }
    fn call(&mut self, method: &str, params: Value) -> Value {
        writeln!(
            self.0.get_mut(),
            "{}",
            json!({"method":method,"params":params,"id":7})
        )
        .unwrap();
        // Continuous telemetry must not hide a missing command response.
        let deadline = Instant::now() + DEADLINE;
        while Instant::now() < deadline {
            let v = line(&mut self.0);
            if v["id"] == 7 {
                return v;
            }
            self.1.push(v);
        }
        panic!("missing response to {method}");
    }
    fn ok(&mut self, method: &str, params: Value) {
        assert_eq!(
            self.call(method, params),
            json!({"jsonrpc":"2.0","id":7,"result":0}),
            "{method}"
        );
    }
}
fn camera(star: bool) -> Fake {
    let (w, h) = Config::REFERENCE_SIZE;
    let cam = Fake::at("camera", w, h, 0);
    if star {
        cam.lock().scene[w / 2][h / 2] = 2500;
    }
    cam
}

fn rig(star: bool) -> (Fake, Fake) {
    (camera(star), Fake::at("telescope", 1, 1, 0))
}

fn wait_for_call(fake: &Fake, op: &str) {
    let end = Instant::now() + DEADLINE;
    while !fake.lock().calls.iter().any(|call| call == op) {
        assert!(Instant::now() < end, "missing {op}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn command(cam: &Fake, mount: &Fake) -> Command {
    let mut cmd = harness::command(&["--bridge-simulator"]);
    cmd.env("BRIDGE_CAMERA", cam.addr.port().to_string())
        .env("BRIDGE_TELESCOPE", mount.addr.port().to_string());
    cmd
}
fn launch(cam: &Fake, mount: &Fake) -> (Daemon, SocketAddr, Client) {
    let (process, addr) = Daemon::launch(command(cam, mount));
    let mut client = Client::open(addr);
    assert_eq!(client.event("AppState")["State"], "Stopped");
    (process, addr, client)
}
fn connected(cam: &Fake, mount: &Fake) -> (Daemon, SocketAddr, Client) {
    let (process, addr, mut client) = launch(cam, mount);
    client.ok("set_connected", json!([true]));
    (process, addr, client)
}

fn guide() -> Value {
    json!({"settle":{"pixels":1.5,"time":0,"timeout":5},"recalibrate":false})
}
#[test]
fn first_frame_failure_and_early_stop() {
    let (cam, mount) = rig(false);
    let (process, _, mut c) = launch(&cam, &mount);
    assert!(c.call("guide", guide())["error"].is_object());
    assert_eq!(
        c.call("guide", json!({"recalibrate":true}))["error"]["code"],
        -32602
    );
    cam.lock()
        .inject("GET connected", json!({"ErrorNumber":1280}));
    assert!(c.call("set_connected", json!([true]))["error"].is_object());
    c.ok("set_connected", json!([true]));
    cam.lock()
        .inject("GET camerastate", json!({"ErrorNumber":1024}));
    c.ok("guide", guide());
    assert_eq!(c.event("SettleDone")["Status"], 1);
    c.ok("guide", guide());
    c.ok("stop_capture", json!([]));
    assert_eq!(c.event("SettleDone")["Status"], 1);
    process.shutdown();
}
#[test]
fn wrong_server() {
    let cam = camera(false);
    let mount = Fake::new("telescope", 1, 1);
    harness::fails(&mut command(&cam, &mount));
    harness::fails(&mut command(&cam, &cam));
    harness::fails(command(&cam, &mount).env_remove("BRIDGE_CAMERA"));
    assert!(cam.lock().calls.is_empty());
}
#[test]
fn bridge_session() {
    let (cam, mount) = rig(true);
    let (process, addr, mut c) = connected(&cam, &mount);
    let dither = json!([1, true, guide()["settle"]]);
    assert!(c.call("dither", dither.clone())["error"].is_object());
    c.ok("guide", guide());
    assert!(c.call("set_connected", json!([false]))["error"].is_object());
    assert!(c.call("dither", dither.clone())["error"].is_object());
    c.event("StartGuiding");
    assert_eq!(c.event("SettleDone")["Status"], 0);
    c.ok("dither", dither);
    assert_eq!(c.event("GuidingDithered")["dx"], -1.);
    drop(c);
    let mut c = Client::open(addr);
    assert_eq!(c.event("LockPositionSet")["X"], 15.);
    assert_eq!(c.event("CalibrationComplete")["Mount"], "Bridge Simulator");
    assert_eq!(c.event("AppState")["State"], "Guiding");
    let step = c.event("GuideStep");
    assert_eq!(step["RADuration"], 250);
    assert_eq!(step["RADirection"], "West");
    assert_eq!(step["Mount"], "Bridge Simulator");
    assert!(mount.lock().calls.contains(&"pulse 3 250".into()));
    c.ok("stop_capture", json!([]));
    c.event("GuidingStopped");
    c.ok("set_connected", json!([false]));
    assert_eq!(cam.lock().props["connected"], false);
    assert_eq!(mount.lock().props["connected"], false);
    drop(c);
    process.shutdown();
}
#[test]
fn reject_wrong_geometry() {
    let cam = Fake::at("camera", 8, 6, 0);
    let mount = Fake::at("telescope", 1, 1, 0);
    let (process, _, mut c) = launch(&cam, &mount);
    assert!(c.call("set_connected", json!([true]))["error"].is_object());
    assert_eq!(c.call("get_connected", json!([]))["result"], false);
    assert_eq!(cam.lock().props["connected"], false);
    assert_eq!(mount.lock().props["connected"], false);
    process.shutdown();
}

#[test]
fn stop_during_dither() {
    let (cam, mount) = rig(true);
    let (process, _, mut c) = connected(&cam, &mount);
    let settle = json!({"pixels":1.5,"time":1,"timeout":10});
    c.ok("guide", json!({"settle":settle}));
    assert_eq!(
        c.call("stop_capture", json!(false))["error"]["code"],
        -32602
    );
    assert_eq!(c.event("SettleDone")["Status"], 0);
    c.1.clear();
    c.ok("dither", json!({"amount":1,"raOnly":true,"settle":settle}));
    wait_for_call(&mount, "pulse 3 250");
    c.ok("stop_capture", json!([]));
    c.event("GuidingStopped");
    let sequence: Vec<_> =
        c.1.iter()
            .filter_map(|v| v["Event"].as_str())
            .filter(|e| e.starts_with("Settl"))
            .collect();
    assert_eq!(sequence, ["SettleBegin", "Settling", "SettleDone"]);
    assert_eq!(c.event("SettleDone")["Status"], 1);
    assert!(
        !c.1.iter()
            .any(|e| e["Event"] == "GuideStep" && e.get("RADuration").is_some())
    );
    assert_eq!(c.call("get_settling", json!([]))["result"], false);
    process.shutdown();
}

#[test]
fn shutdown_with_listener_during_exposure() {
    let (cam, mount) = rig(false);
    let (process, _, mut c) = connected(&cam, &mount);
    c.ok("guide", guide());
    wait_for_call(&cam, "PUT startexposure");
    process.shutdown();
    assert_eq!(cam.lock().props["connected"], false);
    assert_eq!(mount.lock().props["connected"], false);
    assert!(cam.lock().calls.contains(&"PUT abortexposure".into()));
    assert!(!mount.lock().calls.contains(&"PUT pulseguide".into()));
}

#[test]
fn recovery_requires_the_original_simulator_geometry() {
    let width = Config::REFERENCE_SIZE.0;
    for reply in [
        json!({"Value":width - 1}),
        json!({"ErrorNumber":1280}),
        json!({"Value":width}),
    ] {
        let (cam, mount) = rig(false);
        let (process, _, mut c) = connected(&cam, &mount);
        cam.lock()
            .inject("GET camerastate", json!({"ErrorNumber":1031}));
        let valid = reply["Value"] == width;
        cam.lock().inject("GET cameraxsize", reply);
        c.ok("guide", guide());
        assert_eq!(c.event("SettleDone")["Status"], 1);
        assert!(cam.lock().faults.is_empty());
        assert_eq!(c.call("get_connected", json!([]))["result"], valid);
        assert_eq!(cam.lock().props["connected"], valid);
        assert_eq!(mount.lock().props["connected"], valid);
        if !valid {
            assert!(c.call("guide", guide())["error"].is_object());
            assert!(!cam.lock().calls.contains(&"PUT startexposure".into()));
            c.ok("set_connected", json!([true]));
        }
        process.shutdown();
    }
}

#[test]
fn failed_abort_after_acquisition_stops_both_devices() {
    let (cam, mount) = rig(true);
    let (process, _, mut c) = connected(&cam, &mount);
    c.ok("guide", guide());
    c.event("StartGuiding");
    {
        let mut camera = cam.lock();
        camera.inject("PUT startexposure", json!({"ErrorNumber":1280}));
        camera.inject("PUT abortexposure", json!({"ErrorNumber":1024}));
    }
    c.event("GuidingStopped");
    assert_eq!(c.call("get_connected", json!([]))["result"], false);
    assert!(c.call("guide", guide())["error"].is_object());
    assert_eq!(cam.lock().props["connected"], false);
    assert_eq!(mount.lock().props["connected"], false);
    let calls = cam.lock().calls.clone();
    let abort = calls
        .iter()
        .position(|op| op == "PUT abortexposure")
        .unwrap();
    assert!(!calls[abort..].iter().any(|op| op == "PUT startexposure"));
    process.shutdown();
}
