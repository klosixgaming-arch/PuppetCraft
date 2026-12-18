use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const STREAM_INDEX_HTML: &[u8] = b"<!doctype html><html><body style='margin:0;background:#111;display:grid;place-items:center;height:100vh'>\
<img id='f' src='/frame.png' style='max-width:100%;max-height:100%'/>\
<script>setInterval(()=>{document.getElementById('f').src='/frame.png?t='+Date.now()},66);</script>\
</body></html>";

/// Zero-dependency loopback HTTP live-stage preview server for OBS Browser Source.
pub struct StreamPreviewServer {
    pub addr: SocketAddr,
    latest_png: Arc<Mutex<Vec<u8>>>,
    running: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl StreamPreviewServer {
    /// Start listening on `127.0.0.1:<port>` (pass `0` for an ephemeral OS port).
    pub fn start(port: u16, initial_png: Vec<u8>) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let latest_png = Arc::new(Mutex::new(initial_png));
        let running = Arc::new(AtomicBool::new(true));

        let png_ref = Arc::clone(&latest_png);
        let run_ref = Arc::clone(&running);
        let handle = thread::spawn(move || {
            while run_ref.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                        let mut req = [0_u8; 512];
                        let n = stream.read(&mut req).unwrap_or(0);
                        let req_str = String::from_utf8_lossy(&req[..n]);
                        if req_str.starts_with("GET /frame.png") {
                            let body = png_ref.lock().map(|g| g.clone()).unwrap_or_default();
                            let hdr = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len()
                            );
                            let _ = stream.write_all(hdr.as_bytes());
                            let _ = stream.write_all(&body);
                        } else {
                            let hdr = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                STREAM_INDEX_HTML.len()
                            );
                            let _ = stream.write_all(hdr.as_bytes());
                            let _ = stream.write_all(STREAM_INDEX_HTML);
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self { addr, latest_png, running, handle: Some(handle) })
    }

    pub fn update_frame(&self, png_bytes: Vec<u8>) {
        if let Ok(mut guard) = self.latest_png.lock() {
            *guard = png_bytes;
        }
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for StreamPreviewServer {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpStream;

    use puppetcraft_render::{FrameBuffer, encode_png};

    use super::*;

    #[test]
    fn loopback_stream_server_serves_png_frame() {
        let png = encode_png(&FrameBuffer::filled(4, 4, [10, 20, 30, 255]));
        let mut srv = StreamPreviewServer::start(0, png.clone()).expect("bind loopback");
        let mut client = TcpStream::connect(srv.addr).expect("connect");
        client.write_all(b"GET /frame.png HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        let mut resp = Vec::new();
        client.read_to_end(&mut resp).unwrap();
        assert!(resp.starts_with(b"HTTP/1.1 200 OK"));
        assert!(resp.ends_with(&png));
        srv.stop();
    }
}
