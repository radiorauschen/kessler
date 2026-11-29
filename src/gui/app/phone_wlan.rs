//! „aufs iphone" over the home network (beta): the tracks sent wait in a list
//! here, and while any wait, a small server offers them — straight from where
//! they lie, nothing copied — announced on the network by Bonjour as
//! `_kessler._tcp`. kessler on the iPhone, while it is open, finds it, fetches
//! each file and says when it has it; with nothing left waiting the server
//! stops and the announcement goes. It answers only addresses of the local
//! network, offers nothing but the files sent, and knows no accounts.
//!
//! Three requests, plain HTTP: `GET /list` (what waits, as JSON), `GET
//! /file/<id>` (one file), `GET /done/<id>` (the phone has it). The rules are
//! in `docs/sync.md`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The kind of service announced, for the phone to look for.
const SERVICE: &str = "_kessler._tcp";

/// How long the server stays after the last file was fetched, for a phone
/// that asks once more.
pub const LINGER: Duration = Duration::from_secs(20);

/// A file waiting for the phone.
#[derive(Debug, Clone)]
struct Waiting {
    id: u64,
    from: PathBuf,
    /// Where it goes in the phone's library: artist/record/file.
    path: String,
    size: u64,
    /// The file's mark (`phone::mark`), for the phone to leave what it has.
    key: String,
    stamp: String,
}

/// A file put on the shelf: where it lies here, where it goes on the phone,
/// and its mark.
pub struct Offered {
    pub from: PathBuf,
    pub path: String,
    pub key: String,
    pub stamp: String,
}

#[derive(Default)]
struct Shelf {
    waiting: Vec<Waiting>,
    next_id: u64,
    /// When the phone last asked for anything.
    touched: Option<Instant>,
}

/// The files waiting, and the server offering them while any do.
pub struct Wlan {
    shelf: Arc<Mutex<Shelf>>,
    running: Option<Running>,
}

struct Running {
    stop: Arc<AtomicBool>,
    port: u16,
    /// The announcement; dropped, it goes.
    _announced: announce::Announced,
}

impl Default for Wlan {
    fn default() -> Self {
        Self { shelf: Arc::new(Mutex::new(Shelf::default())), running: None }
    }
}

impl Wlan {
    /// Put files on the shelf — each with the place it is to take on the
    /// phone — and start offering them. A file already waiting under the same
    /// place is not put there twice. Returns how many were added.
    pub fn offer(&mut self, files: Vec<Offered>) -> std::io::Result<usize> {
        let added = {
            let mut shelf = self.shelf.lock().unwrap_or_else(|e| e.into_inner());
            let mut added = 0;
            for Offered { from, path, key, stamp } in files {
                if shelf.waiting.iter().any(|w| w.path == path) {
                    continue;
                }
                let size = std::fs::metadata(&from).map(|m| m.len()).unwrap_or(0);
                shelf.next_id += 1;
                let id = shelf.next_id;
                shelf.waiting.push(Waiting { id, from, path, size, key, stamp });
                added += 1;
            }
            shelf.touched = Some(Instant::now());
            added
        };
        if self.running.is_none() {
            self.start()?;
        }
        Ok(added)
    }

    /// How many files wait.
    pub fn waiting(&self) -> usize {
        self.shelf.lock().map(|s| s.waiting.len()).unwrap_or(0)
    }

    /// Whether the server is up.
    pub fn offering(&self) -> bool {
        self.running.is_some()
    }

    /// Nothing waits and the phone has not asked for a while: the server
    /// stops, the announcement goes.
    pub fn tend(&mut self) {
        let idle = {
            let shelf = self.shelf.lock().unwrap_or_else(|e| e.into_inner());
            shelf.waiting.is_empty() && shelf.touched.is_none_or(|at| at.elapsed() > LINGER)
        };
        if idle {
            self.stop();
        }
    }

    /// Take everything off the shelf and stop.
    pub fn clear(&mut self) {
        self.shelf.lock().unwrap_or_else(|e| e.into_inner()).waiting.clear();
        self.stop();
    }

    fn start(&mut self) -> std::io::Result<()> {
        let listener = TcpListener::bind(("0.0.0.0", 0))?;
        let port = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let announced = announce::announce(port)?;

        let shelf = Arc::clone(&self.shelf);
        let stopping = Arc::clone(&stop);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stopping.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let shelf = Arc::clone(&shelf);
                std::thread::spawn(move || answer(stream, &shelf));
            }
        });
        tracing::info!("aufs iphone: im wlan auf port {port}");
        self.running = Some(Running { stop, port, _announced: announced });
        Ok(())
    }

    fn stop(&mut self) {
        let Some(running) = self.running.take() else { return };
        running.stop.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect_timeout(&([127, 0, 0, 1], running.port).into(), Duration::from_millis(200));
        drop(running);
        tracing::info!("aufs iphone: im wlan beendet");
    }
}

impl Drop for Wlan {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The announcement on the network. On a Mac the system's own Bonjour is
/// asked — a second responder beside it is not heard.
#[cfg(target_os = "macos")]
mod announce {
    use std::ffi::{c_char, c_void, CString};

    type ServiceRef = *mut c_void;

    extern "C" {
        fn DNSServiceRegister(
            sd_ref: *mut ServiceRef,
            flags: u32,
            interface_index: u32,
            name: *const c_char,
            regtype: *const c_char,
            domain: *const c_char,
            host: *const c_char,
            port: u16,
            txt_len: u16,
            txt: *const c_void,
            callback: *const c_void,
            context: *mut c_void,
        ) -> i32;
        fn DNSServiceRefDeallocate(sd_ref: ServiceRef);
    }

    pub struct Announced(ServiceRef);

    unsafe impl Send for Announced {}

    pub fn announce(port: u16) -> std::io::Result<Announced> {
        let name = CString::new("kessler").unwrap_or_default();
        let kind = CString::new(super::SERVICE).unwrap_or_default();
        let txt = b"\x03v=1";
        let mut reference: ServiceRef = std::ptr::null_mut();
        let error = unsafe {
            DNSServiceRegister(
                &mut reference,
                0,
                0,
                name.as_ptr(),
                kind.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                port.to_be(),
                txt.len() as u16,
                txt.as_ptr().cast(),
                std::ptr::null(),
                std::ptr::null_mut(),
            )
        };
        if error != 0 || reference.is_null() {
            return Err(std::io::Error::other(format!("bonjour {error}")));
        }
        Ok(Announced(reference))
    }

    impl Drop for Announced {
        fn drop(&mut self) {
            unsafe { DNSServiceRefDeallocate(self.0) }
        }
    }
}

/// The announcement on the network, by a responder of kessler's own.
#[cfg(not(target_os = "macos"))]
mod announce {
    pub struct Announced {
        daemon: mdns_sd::ServiceDaemon,
        fullname: String,
    }

    pub fn announce(port: u16) -> std::io::Result<Announced> {
        let daemon = mdns_sd::ServiceDaemon::new().map_err(std::io::Error::other)?;
        let host = format!("{}.local.", super::host_name());
        let info = mdns_sd::ServiceInfo::new(
            &format!("{}.local.", super::SERVICE),
            "kessler",
            &host,
            "",
            port,
            [("v", "1")].as_slice(),
        )
        .map_err(std::io::Error::other)?
        .enable_addr_auto();
        let fullname = info.get_fullname().to_string();
        daemon.register(info).map_err(std::io::Error::other)?;
        Ok(Announced { daemon, fullname })
    }

    impl Drop for Announced {
        fn drop(&mut self) {
            let _ = self.daemon.unregister(&self.fullname);
            let _ = self.daemon.shutdown();
        }
    }
}

/// The machine's own name, for the announcement.
#[cfg(not(target_os = "macos"))]
fn host_name() -> String {
    let mut buffer = [0u8; 256];
    let ok = unsafe { libc::gethostname(buffer.as_mut_ptr().cast(), buffer.len()) } == 0;
    let name = if ok {
        let end = buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len());
        String::from_utf8_lossy(&buffer[..end]).into_owned()
    } else {
        String::new()
    };
    let name = name.trim_end_matches(".local").split('.').next().unwrap_or("").to_string();
    if name.is_empty() { "kessler".into() } else { name }
}

/// Whether an address is of the local network: a home network's private
/// ranges, link-local, or this machine. Anything else is not answered.
fn nearby(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return v4.is_private() || v4.is_link_local() || v4.is_loopback();
            }
            let first = v6.segments()[0];
            v6.is_loopback() || (first & 0xffc0) == 0xfe80 || (first & 0xfe00) == 0xfc00
        }
    }
}

/// One request, answered and closed.
fn answer(stream: TcpStream, shelf: &Mutex<Shelf>) {
    let Ok(peer) = stream.peer_addr() else { return };
    if !nearby(peer.ip()) {
        return;
    }
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut reader = BufReader::new(&stream);
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() {
        return;
    }
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) if line.trim().is_empty() => break,
            Ok(_) => {}
        }
    }
    let mut out = &stream;
    let mut parts = first.split_whitespace();
    let (Some("GET"), Some(path)) = (parts.next(), parts.next()) else {
        let _ = out.write_all(b"HTTP/1.0 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n");
        return;
    };
    if let Ok(mut s) = shelf.lock() {
        s.touched = Some(Instant::now());
    }
    let id = |prefix: &str| path.strip_prefix(prefix).and_then(|n| n.parse::<u64>().ok());
    if path == "/list" {
        let body = list(&shelf.lock().unwrap_or_else(|e| e.into_inner()).waiting);
        let head = format!(
            "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = out.write_all(head.as_bytes()).and_then(|_| out.write_all(body.as_bytes()));
    } else if let Some(id) = id("/file/") {
        let from = shelf.lock().ok().and_then(|s| s.waiting.iter().find(|w| w.id == id).map(|w| w.from.clone()));
        match from.and_then(|from| std::fs::File::open(from).ok()) {
            Some(mut file) => {
                let size = file.metadata().map(|m| m.len()).unwrap_or(0);
                let head = format!(
                    "HTTP/1.0 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {size}\r\n\r\n"
                );
                if out.write_all(head.as_bytes()).is_ok() {
                    let mut buffer = vec![0u8; 256 * 1024];
                    while let Ok(n) = file.read(&mut buffer) {
                        if n == 0 || out.write_all(&buffer[..n]).is_err() {
                            break;
                        }
                    }
                }
            }
            None => {
                let _ = out.write_all(b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            }
        }
    } else if let Some(id) = id("/done/") {
        if let Ok(mut s) = shelf.lock() {
            s.waiting.retain(|w| w.id != id);
        }
        let _ = out.write_all(b"HTTP/1.0 204 No Content\r\nContent-Length: 0\r\n\r\n");
    } else {
        let _ = out.write_all(b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\n\r\n");
    }
}

/// What waits, as the phone reads it.
fn list(waiting: &[Waiting]) -> String {
    let files: Vec<String> = waiting
        .iter()
        .map(|w| {
            format!(
                "{{\"id\":{},\"path\":\"{}\",\"size\":{},\"key\":\"{}\",\"stamp\":\"{}\"}}",
                w.id,
                escape(&w.path),
                w.size,
                escape(&w.key),
                escape(&w.stamp)
            )
        })
        .collect();
    format!("{{\"files\":[{}]}}", files.join(","))
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_local_network_is_answered() {
        assert!(nearby("192.168.1.20".parse().unwrap()));
        assert!(nearby("10.0.0.3".parse().unwrap()));
        assert!(nearby("fe80::1".parse().unwrap()));
        assert!(nearby("::ffff:192.168.0.4".parse().unwrap()));
        assert!(!nearby("8.8.8.8".parse().unwrap()));
        assert!(!nearby("2001:db8::1".parse().unwrap()));
    }

    #[test]
    fn the_list_is_json_with_names_escaped() {
        let waiting = vec![Waiting {
            id: 3,
            from: PathBuf::from("/x"),
            path: "a \"b\"/c.mp3".into(),
            size: 9,
            key: "k".into(),
            stamp: "9-1".into(),
        }];
        assert_eq!(list(&waiting), r#"{"files":[{"id":3,"path":"a \"b\"/c.mp3","size":9,"key":"k","stamp":"9-1"}]}"#);
    }

    /// Offered, listed, fetched and taken off, over a real socket — without
    /// the announcement, which needs a network to speak on.
    #[test]
    fn a_file_goes_round() {
        let dir = std::env::temp_dir().join(format!("kessler-wlan-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.mp3");
        std::fs::write(&file, b"sound").unwrap();
        let shelf = Arc::new(Mutex::new(Shelf::default()));
        shelf.lock().unwrap().waiting.push(Waiting {
            id: 1,
            from: file,
            path: "a/b/t.mp3".into(),
            size: 5,
            key: "k".into(),
            stamp: "5-1".into(),
        });
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let serving = Arc::clone(&shelf);
        std::thread::spawn(move || {
            for stream in listener.incoming().take(3).flatten() {
                answer(stream, &serving);
            }
        });
        let ask = |path: &str| {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.write_all(format!("GET {path} HTTP/1.0\r\n\r\n").as_bytes()).unwrap();
            let mut said = String::new();
            s.read_to_string(&mut said).unwrap();
            said
        };
        assert!(ask("/list").ends_with(r#"{"files":[{"id":1,"path":"a/b/t.mp3","size":5,"key":"k","stamp":"5-1"}]}"#));
        assert!(ask("/file/1").ends_with("\r\n\r\nsound"));
        assert!(ask("/done/1").starts_with("HTTP/1.0 204"));
        assert!(shelf.lock().unwrap().waiting.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// By hand, with a phone or the simulator in the same network: offers
    /// the file named in `KESSLER_WLAN_FILE` for a minute, announced.
    /// `cargo test phone_wlan::tests::offers_for_a_minute -- --ignored`
    #[test]
    #[ignore]
    fn offers_for_a_minute() {
        let file = PathBuf::from(std::env::var("KESSLER_WLAN_FILE").expect("KESSLER_WLAN_FILE"));
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        let mut wlan = Wlan::default();
        let (key, stamp) = super::super::phone::mark(&file).unwrap_or_default();
        wlan.offer(vec![Offered { from: file, path: format!("wlan test/probe/{name}"), key, stamp }]).unwrap();
        let until = Instant::now() + Duration::from_secs(60);
        while Instant::now() < until && wlan.waiting() > 0 {
            std::thread::sleep(Duration::from_millis(500));
        }
        assert_eq!(wlan.waiting(), 0, "the phone did not fetch it");
    }
}
