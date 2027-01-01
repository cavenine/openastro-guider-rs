use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    process::{Command, Stdio},
    time::Duration,
};

fn get(port: u16, request: &str, status: u16) -> (String, Vec<u8>) {
    let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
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

#[test]
fn data_port() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_guider-daemon"))
        .args(["--replay", "--port", "0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap()).lines();
    let port = out
        .next()
        .unwrap()
        .unwrap()
        .split(':')
        .next_back()
        .unwrap()
        .parse::<u16>()
        .unwrap()
        + 3680;
    let frame = "GET /api/frame.jpg HTTP/1.1";
    let cached = "GET /api/frame.jpg HTTP/1.1\r\nif-none-match: \"f1\"";
    let fits = "GET /api/capture/replay-1.fits HTTP/1.1";
    get(port, frame, 404);
    get(port, fits, 404);
    get(port, "NOT HTTP", 400);
    let mut partial = TcpStream::connect(("127.0.0.1", port)).unwrap();
    partial
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    partial.write_all(b"GET /api/frame").unwrap();
    partial.shutdown(std::net::Shutdown::Write).unwrap();
    let mut refusal = String::new();
    partial.read_to_string(&mut refusal).unwrap();
    assert!(refusal.starts_with("HTTP/1.1 400"));
    let mut stdin = child.stdin.take().unwrap();
    let mut pixels = vec!["0"; 1089];
    pixels[17 * 33 + 15] = "65535";
    pixels[5] = "32768";
    writeln!(stdin, "1000 {}", pixels.join(" ")).unwrap();
    out.next().unwrap().unwrap();
    let (h, jpeg) = get(port, frame, 200);
    assert!(h.contains("Content-Type: image/jpeg"));
    assert!(h.contains("ETag: \"f1\""));
    assert!(jpeg.starts_with(&[255, 216]));
    assert!(jpeg.ends_with(&[255, 217]));
    assert!(get(port, cached, 304).1.is_empty());
    let (h, raw) = get(port, fits, 200);
    assert!(h.contains("Content-Type: application/fits"));
    assert_eq!(raw.len(), 5760);
    assert_eq!(&raw[2880..2882], &[128, 0]);
    assert_eq!(&raw[2890..2892], &[0, 0]);
    assert_eq!(&raw[4032..4034], &[127, 255]);
    get(port, "POST /api/frame.jpg HTTP/1.1", 404);
    get(port, "GET /api/capture/%2e%2e%2fsecret HTTP/1.1", 404);
    writeln!(stdin, "2000 {}", pixels.join(" ")).unwrap();
    out.next().unwrap().unwrap();
    assert!(get(port, cached, 200).0.contains("ETag: \"f2\""));
    get(port, fits, 404);
    let blocked: Vec<_> = (0..16)
        .map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap())
        .collect();
    let mut extra = TcpStream::connect(("127.0.0.1", port)).unwrap();
    extra
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    assert_eq!(extra.read(&mut [0]).unwrap(), 0);
    let mut rpc = BufReader::new(TcpStream::connect(("127.0.0.1", port - 3680)).unwrap());
    let mut version = String::new();
    rpc.read_line(&mut version).unwrap();
    assert!(version.contains("Version"));
    drop(blocked);
    drop(stdin);
    assert!(child.wait().unwrap().success());
}
