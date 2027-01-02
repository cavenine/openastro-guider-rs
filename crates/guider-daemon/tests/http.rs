pub mod harness;
use guider_daemon::DATA_PORT_OFFSET;
use guider_daemon::http::{Images, serve};
use guider_session::{Config, Frame};
use harness::{Daemon, command, connect, event};
use std::{
    io::{Read, Write},
    net::SocketAddr,
    sync::Arc,
    time::Duration,
};
use tokio::net::TcpListener;

fn get(port: u16, request: &str, status: u16) -> (String, Vec<u8>) {
    let mut c = connect(([127, 0, 0, 1], port).into()).into_inner();
    c.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    c.write_all(request.as_bytes()).unwrap();
    c.write_all(b"\r\nHost: localhost\r\n\r\n").unwrap();
    let mut bytes = vec![];
    c.read_to_end(&mut bytes).unwrap();
    let split = bytes.windows(4).position(|b| b == b"\r\n\r\n").unwrap();
    let header = String::from_utf8(bytes[..split].to_vec()).unwrap();
    assert!(
        header.starts_with(&format!("HTTP/1.1 {status} ")),
        "{header}"
    );
    let body = bytes.split_off(split + 4);
    if status != 304 {
        assert!(header.contains(&format!("Content-Length: {}", body.len())));
    }
    (header, body)
}

const FRAME: &str = "GET /api/frame.jpg HTTP/1.1";
const CACHED: &str = "GET /api/frame.jpg HTTP/1.1\r\nif-none-match: \"f1\"";
const FITS: &str = "GET /api/capture/replay-1.fits HTTP/1.1";

fn replay() -> (Daemon, SocketAddr, u16) {
    let (daemon, addr) = Daemon::launch(command(&["--replay"]));
    (daemon, addr, addr.port() + DATA_PORT_OFFSET)
}

fn capture(daemon: &mut Daemon, elapsed_ms: u64) {
    let (w, h) = Config::REFERENCE_SIZE;
    let mut pixels = vec!["0"; w * h];
    pixels[17 * w + 15] = "65535";
    pixels[5] = "32768";
    daemon.send(&format!("{elapsed_ms} {}", pixels.join(" ")));
    assert_eq!(daemon.decision()["elapsed_ms"], elapsed_ms);
}

#[test]
fn no_capture_or_unsupported_path() {
    let (daemon, _, port) = replay();
    get(port, FRAME, 404);
    get(port, FITS, 404);
    get(port, "POST /api/frame.jpg HTTP/1.1", 404);
    get(port, "GET /api/capture/%2e%2e%2fsecret HTTP/1.1", 404);
    assert!(daemon.finish().success());
}

#[test]
fn malformed_and_truncated_requests() {
    let (daemon, _, port) = replay();
    get(port, "NOT HTTP", 400);
    let mut partial = connect(([127, 0, 0, 1], port).into()).into_inner();
    partial
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    partial.write_all(b"GET /api/frame").unwrap();
    partial.shutdown(std::net::Shutdown::Write).unwrap();
    let mut refusal = String::new();
    partial.read_to_string(&mut refusal).unwrap();
    assert!(refusal.starts_with("HTTP/1.1 400"));

    assert!(daemon.finish().success());
}

#[test]
fn preview_cache_expires_on_next_capture() {
    let (mut daemon, _, port) = replay();
    capture(&mut daemon, 1000);
    let (h, jpeg) = get(port, FRAME, 200);
    assert!(h.contains("Content-Type: image/jpeg"));
    assert!(h.contains("ETag: \"f1\""));
    assert!(jpeg.starts_with(&[255, 216]));
    assert!(jpeg.ends_with(&[255, 217]));
    assert!(get(port, CACHED, 304).1.is_empty());

    capture(&mut daemon, 2000);
    assert!(get(port, CACHED, 200).0.contains("ETag: \"f2\""));
    assert!(daemon.finish().success());
}

#[test]
fn fits_preserves_unsigned_counts_until_replaced() {
    let (mut daemon, _, port) = replay();
    capture(&mut daemon, 1000);
    let (h, raw) = get(port, FITS, 200);
    assert!(h.contains("Content-Type: application/fits"));
    assert_eq!(raw.len(), 5760);
    assert_eq!(&raw[2880..2882], &[128, 0]);
    assert_eq!(&raw[2890..2892], &[0, 0]);
    assert_eq!(&raw[4032..4034], &[127, 255]);

    capture(&mut daemon, 2000);
    get(port, FITS, 404);
    assert!(daemon.finish().success());
}

#[test]
fn saturated_data_port_keeps_rpc_responsive() {
    let (daemon, addr, port) = replay();
    let blocked: Vec<_> = (0..16)
        .map(|_| connect(([127, 0, 0, 1], port).into()).into_inner())
        .collect();
    let mut extra = connect(([127, 0, 0, 1], port).into()).into_inner();
    extra
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    assert_eq!(extra.read(&mut [0]).unwrap(), 0);
    event(&mut connect(addr), "Version");
    drop(blocked);
    assert!(daemon.finish().success());
}

async fn serve_frame(path: &str, images: &Arc<Images>, status: u16) -> Vec<u8> {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let request = format!("GET {path} HTTP/1.1");
    let client = tokio::task::spawn_blocking(move || get(port, &request, status));
    tokio::time::timeout(harness::DEADLINE, async {
        let (socket, _) = listener.accept().await.unwrap();
        serve(socket, images.clone()).await.unwrap();
        client.await.unwrap().1
    })
    .await
    .expect("HTTP frame deadline")
}

#[tokio::test(flavor = "current_thread")]
async fn preserves_non_square_geometry_and_second_fits_block() {
    // 48 x 32 x 2 = 3072 bytes. The last ADU follows the first 2880-byte block.
    let images = Arc::new(Images::default());
    let mut pixels = vec![0; 48 * 32];
    pixels[1535] = 65535;
    images.replace(7, Frame::new(48, 32, pixels, 65535).unwrap());
    let jpeg = serve_frame("/api/frame.jpg", &images, 200).await;
    let marker = jpeg.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
    assert_eq!(&jpeg[marker + 5..marker + 9], &[0, 32, 0, 48]);
    let raw = serve_frame("/api/capture/replay-7.fits", &images, 200).await;
    assert_eq!(raw.len(), 3 * 2880);
    assert!(raw[240..320].starts_with(b"NAXIS1  =                   48"));
    assert!(raw[320..400].starts_with(b"NAXIS2  =                   32"));
    assert_eq!(&raw[5950..5952], &[0x7f, 0xff]);
    assert!(raw[5952..].iter().all(|v| *v == 0));
}
#[tokio::test(flavor = "current_thread")]
async fn jpeg_dimension_limits_do_not_truncate_fits() {
    for (width, height) in [(65536, 1), (1, 65536)] {
        let images = Arc::new(Images::default());
        images.replace(3, Frame::new(width, height, vec![1; 65536], 0).unwrap());
        serve_frame("/api/frame.jpg", &images, 413).await;
        let fits = serve_frame("/api/capture/replay-3.fits", &images, 200).await;
        assert_eq!(&fits[2880 + 131070..2880 + 131072], &[0x80, 0x01]);
    }
}
