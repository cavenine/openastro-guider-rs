use guider_protocol::{MAX_LINE, Snapshot, oversized};
use serde_json::Value;
use std::{
    io,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Semaphore,
};

fn port(args: &[String]) -> io::Result<u16> {
    let invalid = io::Error::new(
        io::ErrorKind::InvalidInput,
        "usage: guider-daemon [--port PORT]",
    );
    match args {
        [] => Ok(4400),
        [flag, n] if flag == "--port" => n.parse().map_err(|_| invalid),
        _ => Err(invalid),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let port = port(&std::env::args().skip(1).collect::<Vec<_>>())?;
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    let host: Arc<str> = std::env::var("HOSTNAME")
        .unwrap_or("localhost".into())
        .into();
    let slots = Arc::new(Semaphore::new(32));
    println!("Listening on {}", listener.local_addr()?);
    let stop = tokio::signal::ctrl_c();
    tokio::pin!(stop);
    loop {
        let (socket, _) = tokio::select! {
        result=&mut stop=>return result,
        accepted=listener.accept()=>accepted?,
        };
        let Ok(permit) = slots.clone().try_acquire_owned() else {
            continue;
        };
        let host = host.clone();
        tokio::spawn(async move {
            let _slot = permit;
            let _ = client(socket, &host).await;
        });
    }
}

async fn send(socket: &mut TcpStream, value: Value) -> io::Result<()> {
    let mut bytes = value.to_string();
    bytes.push_str("\r\n");
    socket.write_all(bytes.as_bytes()).await
}

async fn client(mut socket: TcpStream, host: &str) -> io::Result<()> {
    socket.set_nodelay(true)?;
    let view = Snapshot::default();
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    for message in view.catch_up(host, ms) {
        send(&mut socket, message).await?;
    }
    let mut buf = [0; MAX_LINE];
    let mut pending = Vec::with_capacity(MAX_LINE);
    let mut draining = false;
    loop {
        let n = socket.read(&mut buf).await?;
        if n == 0 {
            return Ok(());
        }
        for &byte in &buf[..n] {
            if byte == b'\n' {
                if !draining && let Some(response) = view.respond(&pending) {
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
#[test]
fn default_port() {
    assert_eq!(port(&[]).unwrap(), 4400)
}
