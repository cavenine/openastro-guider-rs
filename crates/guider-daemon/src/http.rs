//! Replay data port. A capture name identifies only the most recently published
//! in-memory frame. No HTTP request can open a file or change a session.
use super::*;
use jpeg_encoder::{ColorType, Encoder};
use std::sync::OnceLock;

#[derive(Default)]
pub struct Images(Mutex<Option<Arc<Image>>>);
struct Image {
    id: u64,
    pixels: Vec<u16>,
    jpeg: OnceLock<Vec<u8>>,
}
impl Images {
    pub fn replace(&self, id: u64, pixels: Vec<u16>) {
        let frame = Image {
            id,
            pixels,
            jpeg: OnceLock::new(),
        };
        *self.0.lock().unwrap() = Some(Arc::new(frame));
    }
}
impl Image {
    fn jpeg(&self) -> &[u8] {
        self.jpeg.get_or_init(|| {
            let max = (*self.pixels.iter().max().unwrap()).max(1) as u32;
            let gray: Vec<_> = self
                .pixels
                .iter()
                .map(|n| (u32::from(*n) * 255 / max) as u8)
                .collect();
            let mut data = vec![];
            Encoder::new(&mut data, 85)
                .encode(&gray, 33, 33, ColorType::Luma)
                .expect("fixed 33x33 replay raster into memory");
            data
        })
    }
    fn fits(&self) -> Vec<u8> {
        // FITS primary image. BZERO maps signed big-endian words to unsigned ADU.
        let mut data = Vec::with_capacity(5760);
        for (keyword, value) in [
            ("SIMPLE", "T"),
            ("BITPIX", "16"),
            ("NAXIS", "2"),
            ("NAXIS1", "33"),
            ("NAXIS2", "33"),
            ("BSCALE", "1"),
            ("BZERO", "32768"),
        ] {
            data.extend(format!("{keyword:<8}= {value:>20}{:50}", "").bytes());
        }
        data.extend(b"END");
        data.resize(2880, b' ');
        for pixel in &self.pixels {
            data.extend((pixel ^ 0x8000).to_be_bytes());
        }
        data.resize(5760, 0);
        data
    }
}

fn response(status: &str, kind: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let mut data=format!("HTTP/1.1 {status}\r\nConnection: close\r\nCache-Control: no-store\r\n{headers}Content-Type: {kind}\r\nContent-Length: {}\r\n\r\n",body.len()).into_bytes();
    data.extend_from_slice(body);
    data
}
fn bad() -> Vec<u8> {
    response("400 Bad Request", "text/plain", "", b"Bad request")
}
fn route(req: &httparse::Request<'_, '_>, images: &Images) -> Vec<u8> {
    let missing = || response("404 Not Found", "text/plain", "", b"Not found");
    if req.method != Some("GET") {
        return missing();
    }
    let path = req.path.unwrap();
    let frame = images.0.lock().unwrap().clone();
    let Some(frame) = frame else { return missing() };
    if path == "/api/frame.jpg" {
        let tag = format!("\"f{}\"", frame.id);
        if req
            .headers
            .iter()
            .any(|h| h.name.eq_ignore_ascii_case("If-None-Match") && h.value == tag.as_bytes())
        {
            return format!(
                "HTTP/1.1 304 Not Modified\r\nConnection: close\r\nETag: {tag}\r\n\r\n"
            )
            .into_bytes();
        }
        return response(
            "200 OK",
            "image/jpeg",
            &format!("ETag: {tag}\r\n"),
            frame.jpeg(),
        );
    }
    if path == format!("/api/capture/replay-{}.fits", frame.id) {
        return response("200 OK", "application/fits", "", &frame.fits());
    }
    missing()
}

pub async fn serve(mut socket: TcpStream, images: Arc<Images>) -> io::Result<()> {
    let mut buffer = [0; 8192];
    let mut used = 0;
    let bytes = loop {
        let n = socket.read(&mut buffer[used..]).await?;
        if n == 0 {
            break bad();
        }
        used += n;
        let mut headers = [httparse::EMPTY_HEADER; 64];
        let mut req = httparse::Request::new(&mut headers);
        match req.parse(&buffer[..used]) {
            Ok(httparse::Status::Complete(_)) => break route(&req, &images),
            Ok(httparse::Status::Partial) => continue,
            Err(_) => break bad(),
        }
    };
    socket.write_all(&bytes).await
}
