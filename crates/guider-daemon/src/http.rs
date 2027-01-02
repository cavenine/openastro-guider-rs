//! Replay data port. A capture name identifies only the most recently published
//! in-memory frame. No HTTP request can open a file or change a session.
use guider_session::Frame;
use jpeg_encoder::{ColorType, Encoder};
use std::{
    io,
    sync::{Arc, Mutex, OnceLock},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

#[derive(Default)]
pub struct Images(Mutex<Option<Arc<Image>>>);
struct Image {
    id: u64,
    frame: Frame,
    jpeg: OnceLock<Vec<u8>>,
}
impl Images {
    pub fn replace(&self, id: u64, frame: Frame) {
        let image = Image {
            id,
            frame,
            jpeg: OnceLock::new(),
        };
        *self.0.lock().unwrap() = Some(Arc::new(image));
    }
}
impl Image {
    fn jpeg(&self) -> Option<&[u8]> {
        let width = u16::try_from(self.frame.width()).ok()?;
        let height = u16::try_from(self.frame.height()).ok()?;
        Some(self.jpeg.get_or_init(|| {
            let max = (*self.frame.pixels().iter().max().unwrap()).max(1) as u32;
            let gray: Vec<_> = self
                .frame
                .pixels()
                .iter()
                .map(|n| (u32::from(*n) * 255 / max) as u8)
                .collect();
            let mut data = vec![];
            Encoder::new(&mut data, 85)
                .encode(&gray, width, height, ColorType::Luma)
                .expect("validated monochrome frame into memory");
            data
        }))
    }
    fn fits(&self) -> Vec<u8> {
        // FITS primary image. BZERO maps signed big-endian words to unsigned ADU.
        const BLOCK: usize = 2880;
        let width = self.frame.width().to_string();
        let height = self.frame.height().to_string();
        let length = BLOCK + (self.frame.pixels().len() * 2).next_multiple_of(BLOCK);
        let mut data = Vec::with_capacity(length);
        for (keyword, value) in [
            ("SIMPLE", "T"),
            ("BITPIX", "16"),
            ("NAXIS", "2"),
            ("NAXIS1", width.as_str()),
            ("NAXIS2", height.as_str()),
            ("BSCALE", "1"),
            ("BZERO", "32768"),
        ] {
            data.extend(format!("{keyword:<8}= {value:>20}{:50}", "").bytes());
        }
        data.extend(b"END");
        data.resize(BLOCK, b' ');
        for pixel in self.frame.pixels() {
            data.extend((pixel ^ 0x8000).to_be_bytes());
        }
        data.resize(length, 0);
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
    let image = images.0.lock().unwrap().clone();
    let Some(image) = image else { return missing() };
    if path == "/api/frame.jpg" {
        let Some(preview) = image.jpeg() else {
            return response(
                "413 Content Too Large",
                "text/plain",
                "",
                b"JPEG dimensions exceed 65535",
            );
        };
        let tag = format!("\"f{}\"", image.id);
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
        return response("200 OK", "image/jpeg", &format!("ETag: {tag}\r\n"), preview);
    }
    if path == format!("/api/capture/replay-{}.fits", image.id) {
        return response("200 OK", "application/fits", "", &image.fits());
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
