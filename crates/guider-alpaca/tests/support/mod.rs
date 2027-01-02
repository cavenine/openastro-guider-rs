use guider_equipment::Clock;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    thread,
};
use tiny_http::{Response, Server};

#[derive(Default)]
pub struct Time {
    pub ms: u64,
    pub cancel: Option<u64>,
}
impl Clock for Time {
    fn now(&self) -> u64 {
        self.ms
    }
    fn wait(&mut self, ms: u64) -> bool {
        self.ms += ms;
        self.cancel.is_none_or(|end| self.ms < end)
    }
}

pub struct State {
    pub props: HashMap<String, Value>,
    pub calls: Vec<String>,
    pub faults: Vec<(&'static str, Value)>,
    pending: Option<Vec<Vec<u16>>>,
    pub scene: Vec<Vec<u16>>,
}
impl State {
    pub fn inject(&mut self, key: &'static str, value: Value) {
        self.faults.push((key, value))
    }
    fn handle(&mut self, key: &str, id: u32, fields: HashMap<&str, &str>) -> Value {
        self.calls.push(key.into());
        let mut reply = json!({"ErrorNumber":0,"ErrorMessage":"","ClientTransactionID":id,"ServerTransactionID":self.calls.len()});
        if self.faults.first().is_some_and(|p| p.0 == key) {
            let change = self.faults.remove(0).1;
            for (k, v) in change.as_object().unwrap() {
                reply[k] = v.clone()
            }
            return reply;
        }
        let (method, op) = key.split_once(' ').unwrap();
        if op == "imageready" && self.props["imageready"] == true {
            self.props.insert("camerastate".into(), json!(0));
        }
        let prop = |n: &str| self.props[n].as_u64().unwrap() as usize;
        if method == "GET" {
            reply["Value"] = if op == "imagearray" {
                let (x, y, w, h) = (prop("startx"), prop("starty"), prop("numx"), prop("numy"));
                json!(
                    self.pending.take().unwrap()[x..x + w]
                        .iter()
                        .map(|col| &col[y..y + h])
                        .collect::<Vec<_>>()
                )
            } else {
                self.props[op].clone()
            };
        } else {
            match op {
                "startexposure" => {
                    self.pending = Some(self.scene.clone());
                    self.props.insert("camerastate".into(), json!(2));
                }
                "abortexposure" => {
                    self.pending = None;
                    self.props.insert("camerastate".into(), json!(0));
                }
                "pulseguide" => self.calls.push(format!(
                    "pulse {} {}",
                    fields["Direction"], fields["Duration"]
                )),
                _ => {
                    let (_, val) = fields.iter().next().unwrap();
                    self.props
                        .insert(op.into(), serde_json::from_str(val).unwrap());
                }
            }
        }
        reply
    }
}
pub struct Fake {
    pub addr: SocketAddr,
    state: Arc<Mutex<State>>,
    server: Arc<Server>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Fake {
    pub fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        // Preserve the log after a server panic. Drop propagates the original failure.
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    pub fn new(device: &'static str, w: usize, h: usize) -> Self {
        Self::at(device, w, h, 2)
    }
    pub fn at(device: &'static str, w: usize, h: usize, index: u32) -> Self {
        let server = Arc::new(Server::http("127.0.0.1:0").unwrap());
        let addr = server.server_addr().to_ip().unwrap();
        let props=serde_json::from_value(json!({"connected":false,"cameraxsize":w,"cameraysize":h,"binx":1,"biny":1,"startx":0,"starty":0,"numx":w,"numy":h,"camerastate":0,"imageready":true,"slewing":false,"canpulseguide":true,"ispulseguiding":false,"mechanicalposition":12.5,"reverse":true,"position":44.0,"interfaceversion":3})).unwrap();
        let state = Arc::new(Mutex::new(State {
            props,
            calls: vec![],
            faults: vec![],
            pending: None,
            scene: vec![vec![0; h]; w],
        }));
        let (s, data) = (server.clone(), state.clone());
        let worker = thread::spawn(move || {
            while let Ok(mut req) = s.recv() {
                let mut body = String::new();
                req.as_reader().read_to_string(&mut body).unwrap();
                if req.url() == "/management/v1/configureddevices" {
                    let kind = if device == "camera" {
                        "Camera"
                    } else {
                        "Telescope"
                    };
                    let response = json!({"ErrorNumber":0,"Value":[{"DeviceType":kind,"DeviceNumber":index,"Vendor":"remotealpaca-fake"}]});
                    req.respond(Response::from_string(response.to_string()))
                        .unwrap();
                    continue;
                }
                let url = req
                    .url()
                    .strip_prefix(&format!("/api/v1/{device}/{index}/"))
                    .unwrap();
                let (op, form) = if req.method().as_str() == "GET" {
                    url.split_once('?').unwrap()
                } else {
                    assert!(req.headers().iter().any(|h| h.field.equiv("Content-Type")
                        && h.value.as_str() == "application/x-www-form-urlencoded"));
                    (url, body.as_str())
                };
                let key = format!("{} {op}", req.method());
                // Check wire invariants outside the mutex. A failed expectation
                // must not poison state or trigger another panic during Drop.
                let mut fields: HashMap<_, _> = form
                    .split('&')
                    .map(|p| p.split_once('=').unwrap())
                    .collect();
                let id: u32 = fields
                    .remove("ClientTransactionID")
                    .unwrap()
                    .parse()
                    .unwrap();
                assert_ne!(id, 0);
                assert_eq!(fields.remove("ClientID"), Some("17"));
                if req.method().as_str() == "PUT" {
                    match op {
                        "startexposure" => {
                            assert_eq!(fields["Light"], "true");
                            assert_eq!(fields["Duration"], "1.000");
                        }
                        "abortexposure" => assert!(fields.is_empty()),
                        "pulseguide" => assert!(
                            fields.contains_key("Direction") && fields.contains_key("Duration")
                        ),
                        _ => assert_eq!(fields.keys().next().unwrap().to_lowercase(), op),
                    }
                }
                let mut val = data.lock().unwrap().handle(&key, id, fields);
                let status = val["status"].as_u64().unwrap_or(200);
                let raw = val["raw"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| val.take().to_string());
                req.respond(Response::from_string(raw).with_status_code(status as u16))
                    .unwrap();
            }
        });
        Self {
            addr,
            state,
            server,
            worker: Some(worker),
        }
    }
}
impl Drop for Fake {
    fn drop(&mut self) {
        self.server.unblock();
        if let Some(worker) = self.worker.take()
            && let Err(panic) = worker.join()
            && !thread::panicking()
        {
            std::panic::resume_unwind(panic);
        }
    }
}
