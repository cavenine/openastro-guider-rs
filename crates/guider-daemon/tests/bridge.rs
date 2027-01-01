#[allow(dead_code)]
#[path = "../../guider-alpaca/tests/support/mod.rs"]
mod support;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpStream,
    process::{Child, Command, Stdio},
    time::Duration,
};
use support::Fake;

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        if self.0.try_wait().unwrap().is_none() {
            let _ = Command::new("kill")
                .args(["-INT", &self.0.id().to_string()])
                .status();
        }
        assert!(self.0.wait().unwrap().success());
    }
}
struct Client(BufReader<TcpStream>, Vec<Value>);
impl Client {
    fn open(addr: &str) -> Self {
        let socket = TcpStream::connect(addr).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(6)))
            .unwrap();
        let mut c = Self(BufReader::new(socket), vec![]);
        c.event("Version");
        c
    }
    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.0.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }
    fn event(&mut self, name: &str) -> Value {
        for _ in 0..30 {
            if let Some(i) = self.1.iter().position(|v| v["Event"] == name) {
                return self.1.remove(i);
            }
            let v = self.read();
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
        loop {
            let v = self.read();
            if v["id"] == 7 {
                return v;
            }
            self.1.push(v);
        }
    }
    fn ok(&mut self, method: &str, params: Value) {
        assert_eq!(
            self.call(method, params),
            json!({"jsonrpc":"2.0","id":7,"result":0}),
            "{method}"
        );
    }
}
fn command(cam: &Fake, mount: &Fake) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_guider-daemon"));
    cmd.args(["--bridge-simulator", "--port", "0"])
        .env("BRIDGE_CAMERA", cam.addr.port().to_string())
        .env("BRIDGE_TELESCOPE", mount.addr.port().to_string())
        .stdout(Stdio::piped());
    cmd
}
fn launch(cam: &Fake, mount: &Fake) -> (Process, String, Client) {
    let mut process = Process(command(cam, mount).spawn().unwrap());
    let mut line = String::new();
    BufReader::new(process.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let addr = line
        .trim()
        .strip_prefix("Listening on ")
        .unwrap()
        .to_owned();
    let mut client = Client::open(&addr);
    assert_eq!(client.event("AppState")["State"], "Stopped");
    (process, addr, client)
}
fn guide() -> Value {
    json!({"settle":{"pixels":1.5,"time":0,"timeout":5},"recalibrate":false})
}
#[test]
fn first_frame_failure_and_early_stop() {
    let cam = Fake::at("camera", 33, 33, 0);
    let mount = Fake::at("telescope", 1, 1, 0);
    let (_process, _, mut c) = launch(&cam, &mount);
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
}
#[test]
fn wrong_server() {
    let cam = Fake::at("camera", 33, 33, 0);
    let mount = Fake::new("telescope", 1, 1);
    assert!(!command(&cam, &mount).status().unwrap().success());
    assert!(!command(&cam, &cam).status().unwrap().success());
    assert!(
        !command(&cam, &mount)
            .env_remove("BRIDGE_CAMERA")
            .status()
            .unwrap()
            .success()
    );
    assert!(cam.lock().calls.is_empty());
}
#[test]
fn bridge_session() {
    let cam = Fake::at("camera", 33, 33, 0);
    cam.lock().scene[16][16] = 2500;
    let mount = Fake::at("telescope", 1, 1, 0);
    let (mut process, addr, mut c) = launch(&cam, &mount);
    c.ok("set_connected", json!([true]));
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
    let mut c = Client::open(&addr);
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
    assert!(
        Command::new("kill")
            .args(["-INT", &process.0.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    assert!(process.0.wait().unwrap().success());
}

#[test]
fn reject_wrong_geometry() {
    let cam = Fake::at("camera", 8, 6, 0);
    let mount = Fake::at("telescope", 1, 1, 0);
    let (_process, _, mut c) = launch(&cam, &mount);
    assert!(c.call("set_connected", json!([true]))["error"].is_object());
    assert_eq!(c.call("get_connected", json!([]))["result"], false);
    assert_eq!(cam.lock().props["connected"], false);
    assert_eq!(mount.lock().props["connected"], false);
}

#[test]
fn stop_during_dither() {
    let cam = Fake::at("camera", 33, 33, 0);
    cam.lock().scene[16][16] = 2500;
    let mount = Fake::at("telescope", 1, 1, 0);
    let (_process, _, mut c) = launch(&cam, &mount);
    c.ok("set_connected", json!([true]));
    let settle = json!({"pixels":1.5,"time":1,"timeout":10});
    c.ok("guide", json!({"settle":settle}));
    assert_eq!(
        c.call("stop_capture", json!(false))["error"]["code"],
        -32602
    );
    assert_eq!(c.event("SettleDone")["Status"], 0);
    c.1.clear();
    c.ok("dither", json!({"amount":1,"raOnly":true,"settle":settle}));
    let end = std::time::Instant::now() + Duration::from_secs(6);
    while !mount.lock().calls.contains(&"pulse 3 250".to_owned()) {
        assert!(std::time::Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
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
}

#[test]
fn shutdown_with_listener_during_exposure() {
    let cam = Fake::at("camera", 33, 33, 0);
    let mount = Fake::at("telescope", 1, 1, 0);
    let (process, _, mut c) = launch(&cam, &mount);
    c.ok("set_connected", json!([true]));
    c.ok("guide", guide());
    let limit = std::time::Instant::now() + Duration::from_secs(3);
    while !cam.lock().calls.contains(&"PUT startexposure".into()) {
        assert!(std::time::Instant::now() < limit);
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(process);
    assert_eq!(cam.lock().props["connected"], false);
    assert_eq!(mount.lock().props["connected"], false);
    assert!(cam.lock().calls.contains(&"PUT abortexposure".into()));
    assert!(!mount.lock().calls.contains(&"PUT pulseguide".into()));
}
