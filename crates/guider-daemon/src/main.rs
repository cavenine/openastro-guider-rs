use guider_daemon::{DATA_PORT_OFFSET, Hub, Update, bridge, http, replay, utc_ms};
use guider_protocol::{MAX_LINE, Setup, Snapshot, Target, oversized};
use serde_json::Value;
use std::{
    io,
    sync::{Arc, Mutex},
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

async fn bind_pair(port: u16) -> io::Result<(TcpListener, TcpListener)> {
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    let data_port = listener
        .local_addr()?
        .port()
        .checked_add(DATA_PORT_OFFSET)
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

#[derive(PartialEq)]
enum Mode {
    Idle,
    Replay,
    Simulator,
    Bridge,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let (mode, flags) = match args.as_slice() {
        [arg, rest @ ..] if arg == "--replay" => (Mode::Replay, rest),
        [arg, rest @ ..] if arg == "--simulator" => (Mode::Simulator, rest),
        [arg, rest @ ..] if arg == "--bridge-simulator" => (Mode::Bridge, rest),
        flags => (Mode::Idle, flags),
    };
    let (flags, path) = match flags {
        [options @ .., flag, path] if flag == "--guide-log" && mode == Mode::Replay => {
            (options, Some(path))
        }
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
    let (control, driver) = match mode {
        Mode::Bridge => {
            let (handle, driver) = bridge::start(hub.clone())?;
            (Control::Bridge(handle), Some(driver))
        }
        Mode::Simulator => (Control::Simulator(Arc::default()), None),
        Mode::Idle | Mode::Replay => (Control::ReadOnly, None),
    };
    let mut clients = JoinSet::new();
    println!("Listening on {}", listener.local_addr()?);
    let (end, mut finished) = oneshot::channel();
    if mode == Mode::Replay {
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
            result = &mut finished, if mode == Mode::Replay => break result.unwrap(),
            Some(_) = clients.join_next(), if !clients.is_empty() => continue,
            Some(_) = transfers.join_next(), if !transfers.is_empty() => continue,
            incoming = data.accept() => {
                transfer(&mut transfers, incoming?.0, &hub);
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

fn transfer(tasks: &mut JoinSet<()>, socket: TcpStream, hub: &Hub) {
    if tasks.len() < 16 {
        let images = hub.images.clone();
        tasks.spawn(async move {
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(3),
                http::serve(socket, images),
            )
            .await;
        });
    }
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
    ReadOnly,
    Simulator(Arc<Mutex<Setup>>),
    Bridge(bridge::Handle),
}

async fn reply(control: &Control, view: &Snapshot, line: &[u8]) -> io::Result<Option<Value>> {
    Ok(match control {
        Control::ReadOnly => Target::ReadOnly.dispatch(view, line),
        Control::Simulator(setup) => {
            Target::Simulator(&mut setup.lock().unwrap()).dispatch(view, line)
        }
        Control::Bridge(handle) => return handle.call(line).await,
    })
}

async fn publish(socket: &mut TcpStream, update: Update) -> io::Result<Snapshot> {
    let (state, events) = update;
    for message in events.iter() {
        send(socket, message.clone()).await?;
    }
    Ok(state)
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
                let Ok(update) = update else { return Ok(()) };
                view = publish(&mut socket, update).await?;
                continue;
            }
            n = socket.read(&mut buf) => n?,
        };
        if n == 0 {
            return Ok(());
        }
        for &byte in &buf[..n] {
            if byte == b'\n' {
                if !draining && let Some(response) = reply(&control, &view, &pending).await? {
                    send(&mut socket, response).await?;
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

#[cfg(test)]
mod tests {
    use super::{
        Arc, Control, DATA_PORT_OFFSET, Hub, Snapshot, TcpListener, TcpStream, Value, bind_pair,
        bind_ports, client, port,
    };
    #[tokio::test]
    async fn skip_unavailable_port_pairs() {
        let busy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let data = busy.local_addr().unwrap().port();
        let base = data - DATA_PORT_OFFSET;
        assert!(bind_pair(base).await.is_err());
        let (rpc, _) = bind_ports(&[base, 0, 0, 0]).await.unwrap();
        assert_ne!(rpc.local_addr().unwrap().port(), base);
    }

    #[test]
    fn default_port() {
        assert_eq!(port(&[]).unwrap(), 4400)
    }
    #[tokio::test]
    async fn lagged_client_releases_socket() {
        use tokio::io::{AsyncBufReadExt, BufReader};
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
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
                Control::ReadOnly,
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
        })
        .await
        .expect("lagged client did not release socket");
    }
}
