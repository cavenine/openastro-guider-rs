use guider_protocol::{MAX_LINE, Snapshot, oversized};
use serde_json::Value;
use std::{
    io,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{broadcast, oneshot},
    task::JoinSet,
};

fn port(args: &[String]) -> io::Result<u16> {
    let invalid = io::Error::new(
        io::ErrorKind::InvalidInput,
        "usage: guider-daemon [--replay | --simulator | --bridge-simulator] [--port PORT] [--guide-log NEW_PATH]",
    );
    match args {
        [] => Ok(4400),
        [flag, n] if flag == "--port" => n.parse().map_err(|_| invalid),
        _ => Err(invalid),
    }
}

mod bridge;
mod http;
mod replay;
fn utc_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

type Update = (Snapshot, Arc<Vec<Value>>);
struct Hub {
    images: Arc<http::Images>,
    host: Arc<str>,
    current: Mutex<Snapshot>,
    updates: broadcast::Sender<Update>,
}
impl Hub {
    fn new(host: Arc<str>) -> Self {
        Self {
            images: Arc::default(),
            host,
            current: Mutex::default(),
            updates: broadcast::channel(32).0,
        }
    }
    // Snapshot and subscription must cover the same point in the event stream.
    // No client code, I/O or serialization runs under this lock.
    fn subscribe(&self) -> (Snapshot, broadcast::Receiver<Update>) {
        let view = self.current.lock().unwrap();
        (*view, self.updates.subscribe())
    }
    fn publish(&self, next: Snapshot, events: Vec<Value>) {
        let mut view = self.current.lock().unwrap();
        *view = next;
        let _ = self.updates.send((next, Arc::new(events)));
    }
}

async fn bind_pair(port: u16) -> io::Result<(TcpListener, TcpListener)> {
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    let data_port = listener
        .local_addr()?
        .port()
        .checked_add(3680)
        .ok_or(io::ErrorKind::InvalidInput)?;
    let data = TcpListener::bind(("127.0.0.1", data_port)).await?;
    Ok((listener, data))
}

// The OS may select a free RPC port with an occupied HTTP companion.
async fn bind_ports(ports: &[u16]) -> io::Result<(TcpListener, TcpListener)> {
    let mut last = io::ErrorKind::AddrInUse.into();
    for &port in ports {
        match bind_pair(port).await {
            Ok(pair) => return Ok(pair),
            Err(error) => last = error,
        }
    }
    Err(last)
}

#[tokio::test]
async fn skip_unavailable_port_pairs() {
    let busy = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let data = busy.local_addr().unwrap().port();
    let base = data - 3680;
    assert!(bind_pair(base).await.is_err());
    let (rpc, _) = bind_ports(&[base, 0, 0, 0]).await.unwrap();
    assert_ne!(rpc.local_addr().unwrap().port(), base);
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let replay = args.first().is_some_and(|arg| arg == "--replay");
    let simulator = args.first().is_some_and(|s| s == "--simulator");
    let bridge = args.first().is_some_and(|s| s == "--bridge-simulator");
    let setup = simulator.then(|| Arc::new(Mutex::new(guider_protocol::Setup::default())));
    let flags = &args[usize::from(replay || simulator || bridge)..];
    let (flags, path) = match flags {
        [options @ .., flag, path] if flag == "--guide-log" && replay => (options, Some(path)),
        _ => (flags, None),
    };
    let port = port(flags)?;
    let attempts = if port == 0 { 16 } else { 1 };
    let (listener, data) = bind_ports(&vec![port; attempts]).await?;
    let mut transfers = JoinSet::new();
    let log = path.map(std::fs::File::create_new).transpose()?;
    let host: Arc<str> = std::env::var("HOSTNAME")
        .unwrap_or("localhost".into())
        .into();
    let hub = Arc::new(Hub::new(host));
    let (control, driver) = if bridge {
        let (handle, driver) = bridge::start(hub.clone())?;
        (Control::Bridge(handle), Some(driver))
    } else {
        (Control::Local(setup), None)
    };
    let mut clients = JoinSet::new();
    println!("Listening on {}", listener.local_addr()?);
    let (end, mut finished) = oneshot::channel();
    if replay {
        let hub = hub.clone();
        std::thread::spawn(move || {
            let _ = end.send(replay::run(hub, log));
        });
    }
    let stop = tokio::signal::ctrl_c();
    tokio::pin!(stop);
    let result = loop {
        let (socket, _) = tokio::select! {
            result = &mut stop => break result,
            result = &mut finished, if replay => break result.unwrap(),
            Some(_) = clients.join_next(), if !clients.is_empty() => continue,
            Some(_) = transfers.join_next(), if !transfers.is_empty() => continue,
            incoming = data.accept() => {
                let (socket,_)=incoming?;
                if transfers.len()<16{
                    let images=hub.images.clone();
                    transfers.spawn(async move {
                        let _=tokio::time::timeout(std::time::Duration::from_secs(3),http::serve(socket,images)).await;
                    });
                }
                continue;
            }
            accepted = listener.accept() => accepted?,
        };
        if clients.len() >= 32 {
            continue;
        }
        let (view, updates) = hub.subscribe();
        clients.spawn(client(
            socket,
            hub.host.clone(),
            view,
            updates,
            control.clone(),
        ));
    };
    // Stop admitting sockets. Closing the publication channel lets readers
    // finish their queued updates. A blocked writer cannot delay exit forever.
    drop(listener);
    drop(data);
    drop(control);
    if let Some(driver) = driver {
        clients.shutdown().await;
        driver.await.map_err(io::Error::other)?;
    }
    drop(hub);
    let _ = tokio::time::timeout(std::time::Duration::from_secs(3), async {
        tokio::join!(clients.join_all(), transfers.join_all());
    })
    .await;
    result
}

async fn send(socket: &mut TcpStream, value: Value) -> io::Result<()> {
    let mut bytes = value.to_string();
    bytes.push_str("\r\n");
    tokio::time::timeout(
        std::time::Duration::from_secs(3),
        socket.write_all(bytes.as_bytes()),
    )
    .await?
}

#[derive(Clone)]
enum Control {
    Local(Option<Arc<Mutex<guider_protocol::Setup>>>),
    Bridge(bridge::Handle),
}

async fn client(
    mut socket: TcpStream,
    host: Arc<str>,
    mut view: Snapshot,
    mut updates: broadcast::Receiver<Update>,
    control: Control,
) -> io::Result<()> {
    socket.set_nodelay(true)?;

    for message in view.catch_up(&host, utc_ms()) {
        send(&mut socket, message).await?;
    }
    let mut buf = [0; MAX_LINE];
    let mut pending = Vec::with_capacity(MAX_LINE);
    let mut draining = false;
    loop {
        let n = tokio::select! {
            biased;
            update = updates.recv() => {
                let Ok((state,events))=update else{return Ok(())};
                view=state;
                for message in events.iter(){
                    send(&mut socket,message.clone()).await?;
                }
                continue;
            }
            n=socket.read(&mut buf)=>n?,
        };
        if n == 0 {
            return Ok(());
        }
        for &byte in &buf[..n] {
            if byte == b'\n' {
                if !draining {
                    let reply = match &control {
                        Control::Local(setup) => {
                            let mut state = setup.as_ref().map(|s| s.lock().unwrap());
                            view.dispatch(&pending, state.as_deref_mut())
                        }
                        Control::Bridge(handle) => handle.call(&pending).await?,
                    };
                    if let Some(response) = reply {
                        send(&mut socket, response).await?;
                    }
                }
                pending.clear();
                draining = false;
            } else if !draining {
                pending.push(byte);
                if pending.len() == MAX_LINE {
                    draining = true;
                    send(&mut socket, oversized()).await?;
                }
            }
        }
    }
}
#[test]
fn default_port() {
    assert_eq!(port(&[]).unwrap(), 4400)
}
#[tokio::test]
async fn lagged_client_releases_socket() {
    use tokio::io::{AsyncBufReadExt, BufReader};
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let peer = TcpStream::connect(listener.local_addr().unwrap())
        .await
        .unwrap();
    let (stream, _) = listener.accept().await.unwrap();
    let hub = Arc::new(Hub::new("test".into()));
    let (view, updates) = hub.subscribe();
    let task = tokio::spawn(client(
        stream,
        hub.host.clone(),
        view,
        updates,
        Control::Local(None),
    ));
    let mut lines = BufReader::new(peer).lines();
    for expected in ["Version", "AppState"] {
        let line = lines.next_line().await.unwrap().unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap()["Event"],
            expected
        );
    }
    // Do not yield. Even an infinitely slow consumer cannot hold up the producer.
    for _ in 0..33 {
        hub.publish(
            Snapshot::default(),
            vec![serde_json::json!({"Event":"AppState"})],
        );
    }
    tokio::time::timeout(std::time::Duration::from_secs(1), task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(lines.next_line().await.unwrap().is_none());
}
