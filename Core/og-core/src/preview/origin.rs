//! One read-only HTTP origin per open document. The accept loop never waits
//! on partial headers or a video stream. In particular, speculative connections
//! opened by WebKit cannot starve the last deferred script in a page.
use super::{Asset, Slots, inputs};
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    path::Path,
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub(super) struct Origin {
    pub address: SocketAddr,
    stopped: Arc<AtomicBool>,
    accept: Option<thread::JoinHandle<()>>,
}

struct Routes {
    host: String,
    token: String,
    slots: Slots,
    policy: String,
    fonts: String,
}

impl Origin {
    pub fn start(token: String, slots: Slots) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let address = listener.local_addr()?;
        let host = address.to_string();
        let origin = format!("http://{host}");
        let policy = format!(
            "default-src 'none'; base-uri {origin}; img-src data: blob: {origin}; font-src data: {origin}; style-src 'unsafe-inline' {origin}; script-src 'unsafe-inline' {origin}; media-src data: blob: {origin}; connect-src {origin}; form-action 'none'; frame-src 'none'; object-src 'none'"
        );
        let fonts = policy.replace(
            "font-src data:",
            "font-src data: https://fonts.gstatic.com/s/",
        );
        let routes = Arc::new(Routes {
            host,
            token,
            slots,
            policy,
            fonts,
        });
        let stopped = Arc::new(AtomicBool::new(false));
        let done = Arc::clone(&stopped);
        let accept = thread::Builder::new()
            .name("og-preview".into())
            .spawn(move || {
                let mut active: Vec<Weak<TcpStream>> = Vec::new();
                for incoming in listener.incoming() {
                    if done.load(Ordering::Acquire) {
                        break;
                    }
                    let stream = match incoming {
                        Ok(v) => v,
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::Interrupted | io::ErrorKind::ConnectionAborted
                            ) =>
                        {
                            continue;
                        }
                        Err(_) => break,
                    };
                    active.retain(|v| v.strong_count() > 0);
                    if active.len() >= 32 {
                        continue;
                    }
                    let stream = Arc::new(stream);
                    active.push(Arc::downgrade(&stream));
                    let routes = Arc::clone(&routes);
                    let _ = thread::Builder::new()
                        .name("og-asset".into())
                        .stack_size(512 * 1024)
                        .spawn(move || {
                            let _ = routes.serve(&stream);
                        });
                }
                for stream in active.into_iter().filter_map(|s| s.upgrade()) {
                    let _ = stream.shutdown(Shutdown::Both);
                }
            })?;
        Ok(Self {
            address,
            stopped,
            accept: Some(accept),
        })
    }
}

impl Drop for Origin {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        // Wake accept without periodic polling in idle editors.
        if TcpStream::connect_timeout(&self.address, Duration::from_millis(150)).is_ok()
            && let Some(accept) = self.accept.take()
        {
            let _ = accept.join();
        }
    }
}

impl Routes {
    fn find(&self, url: &str) -> Option<(Asset, &'static str, &str)> {
        let (id, path) = url
            .split(['?', '#'])
            .next()?
            .strip_prefix(&self.token)?
            .split_once('/')?;
        // Compare the path with the captured names, including aliases such
        // as "(" and "%28". Never decode the capability or the revision.
        // A decoded byte cannot change the directory structure.
        let key = percent_encoding::percent_decode_str(path)
            .decode_utf8()
            .ok()?;
        if key.contains(['\\', '\0'])
            || key.split('/').any(|part| matches!(part, "" | "." | ".."))
            || key.matches('/').count() != path.matches('/').count()
        {
            return None;
        }
        let slots = self.slots.read().ok()?;
        let slot = slots.get(id)?;
        let file = slot.files.get(key.as_ref())?.clone();
        let csp = if slot.web_fonts {
            &self.fonts
        } else {
            &self.policy
        };
        Some((file, inputs::mime(Path::new(key.as_ref()))?, csp))
    }

    fn serve(&self, mut stream: &TcpStream) -> io::Result<()> {
        // One bounded, bodyless request per socket. Never interpret a requested
        // path as a file name; it must match a key in the prepared snapshot.
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        stream.set_nodelay(true)?;
        let start = Instant::now();
        let mut buffer = [0; 16384];
        let mut length = 0;
        loop {
            if length == buffer.len() || start.elapsed() > Duration::from_secs(3) {
                return empty(stream, "400 Bad Request", "");
            }
            let n = stream.read(&mut buffer[length..])?;
            if n == 0 {
                return Ok(());
            }
            length += n;
            let mut headers = [httparse::EMPTY_HEADER; 64];
            let mut req = httparse::Request::new(&mut headers);
            match req.parse(&buffer[..length]) {
                Ok(httparse::Status::Partial) => continue,
                Ok(httparse::Status::Complete(consumed)) if consumed == length => {}
                _ => return empty(stream, "400 Bad Request", ""),
            }
            let mut host = None;
            let mut requested = None;
            for header in req.headers.iter() {
                if header.name.eq_ignore_ascii_case("host") {
                    if host.replace(header.value).is_some() {
                        return empty(stream, "400 Bad Request", "");
                    }
                } else if header.name.eq_ignore_ascii_case("range") {
                    requested = Some(std::str::from_utf8(header.value).unwrap_or(""));
                } else if header.name.eq_ignore_ascii_case("transfer-encoding")
                    || header.name.eq_ignore_ascii_case("content-length") && header.value != b"0"
                {
                    return empty(stream, "400 Bad Request", "");
                }
            }
            if !matches!(req.method, Some("GET" | "HEAD")) || host != Some(self.host.as_bytes()) {
                return empty(stream, "404 Not Found", "");
            }
            let Some((asset, mime, csp)) = self.find(req.path.unwrap_or_default()) else {
                return empty(stream, "404 Not Found", "");
            };
            let head = req.method == Some("HEAD");
            return match asset {
                Asset::Text(bytes) => {
                    reply(stream, "200 OK", mime, csp, bytes.len() as u64, "")?;
                    if !head {
                        stream.write_all(&bytes)?
                    }
                    Ok(())
                }
                Asset::Media {
                    path,
                    size,
                    modified,
                } => {
                    if !fs::canonicalize(&path).is_ok_and(|current| current == path) {
                        return empty(stream, "404 Not Found", "");
                    }
                    let Ok(mut file) = fs::File::open(path) else {
                        return empty(stream, "404 Not Found", "");
                    };
                    let meta = file.metadata()?;
                    if meta.len() != size || meta.modified()? != modified {
                        return empty(stream, "409 Conflict", "");
                    }
                    let mut extra = "Accept-Ranges: bytes\r\n".to_owned();
                    let (status, count) = if let Some(value) = requested {
                        let Some((from, to)) = range(value, size) else {
                            return empty(
                                stream,
                                "416 Range Not Satisfiable",
                                &format!("Content-Range: bytes */{size}\r\n"),
                            );
                        };
                        file.seek(SeekFrom::Start(from))?;
                        extra.push_str(&format!("Content-Range: bytes {from}-{to}/{size}\r\n"));
                        ("206 Partial Content", to - from + 1)
                    } else {
                        ("200 OK", size)
                    };
                    reply(stream, status, mime, csp, count, &extra)?;
                    if !head {
                        io::copy(&mut file.take(count), &mut stream)?;
                    }
                    Ok(())
                }
            };
        }
    }
}

fn range(value: &str, size: u64) -> Option<(u64, u64)> {
    let (lo, hi) = value.strip_prefix("bytes=")?.split_once('-')?;
    if size == 0 {
        return None;
    }
    let start = if lo.is_empty() {
        size.saturating_sub(hi.parse().ok()?)
    } else {
        lo.parse::<u64>().ok()?
    };
    let end = if hi.is_empty() || lo.is_empty() {
        size - 1
    } else {
        hi.parse::<u64>().ok()?.min(size - 1)
    };
    (start <= end).then_some((start, end))
}

fn empty(stream: &TcpStream, status: &str, extra: &str) -> io::Result<()> {
    reply(stream, status, "text/plain", "default-src 'none'", 0, extra)
}

fn reply(
    mut stream: &TcpStream,
    status: &str,
    mime: &str,
    policy: &str,
    len: u64,
    extra: &str,
) -> io::Result<()> {
    let headers = format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: {mime}\r\nContent-Length: {len}\r\n\
        Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nAccess-Control-Allow-Origin: *\r\n\
        Content-Security-Policy: {policy}\r\nX-Content-Type-Options: nosniff\r\n\
        Permissions-Policy: camera=(), microphone=(), geolocation=(), usb=(), payment=()\r\n{extra}\r\n"
    );
    stream.write_all(headers.as_bytes())
}
