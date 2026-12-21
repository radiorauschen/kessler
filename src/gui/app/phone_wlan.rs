//! „aufs iphone" over the home network (beta): the tracks sent wait in a list
//! here, and while any wait, a small server offers them — straight from where
//! they lie, nothing copied — announced on the network by Bonjour as
//! `_kessler._tcp`. kessler on the iPhone, while it is open, finds it, fetches
//! each file and says when it has it; with nothing left waiting the server
//! stops and the announcement goes. It answers only addresses of the local
//! network, offers nothing but the files sent, and knows no accounts.
//!
//! Every connection is TLS 1.3 with `kessler/3` chosen by ALPN, under this
//! machine's lasting identity ([`identity`]): the phone believes the machine
//! by the fingerprint of its key alone, so nobody in the network listens in
//! or stands in for it. Anything on the port that is not TLS gets no word.
//!
//! Inside, plain HTTP/1.0, one request per connection: `GET /list` (what
//! waits, as JSON), `GET /file/<id>` (one file), `GET /done/<id>` (the phone
//! has it), `GET /forget` (a paired phone lets go), `GET /pair` (see
//! [`pair`]). The rules are in `docs/sync.md`.
//!
//! The phone shows who it is by a key: the one kept in the abgleich folder
//! beside the sync file (`kessler-wlan.json`, which only the folder's own
//! keeping-alike carries to the phone), or the secret of a phone paired here
//! ([`phones`]). Every request carries an HMAC of itself under its key and a
//! number used once; it carries no name, so every key known is tried, all of
//! them, in constant time. One that none fits, or one seen before, is
//! answered with nothing but `401`. The list is answered with an HMAC of its
//! own under the same key and a SHA-256 of each file, so the phone knows the
//! files are the ones listed.

pub mod identity;
pub mod pair;
pub mod phones;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use subtle::{ConditionallySelectable, ConstantTimeEq};

use identity::{Fingerprint, Identity};

/// The kind of service announced, for the phone to look for.
const SERVICE: &str = "_kessler._tcp";

/// The version of the protocol, announced as `v` in the TXT record.
const VERSION: &str = "3";

/// The key file, beside the sync file.
pub const KEY_FILE: &str = "kessler-wlan.json";

/// The key file's format written and understood.
const KEY_FORMAT: f64 = 2.0;

/// The most fingerprints the key file holds.
const MOST_MACS: usize = 16;

/// The header a request is signed in, and the one the list's answer is.
const AUTH: &str = "x-kessler-auth";
const PROOF: &str = "X-Kessler-Proof";

/// How long a number once used is remembered, and refused again.
const REMEMBERED: Duration = Duration::from_secs(10 * 60);

/// The longest request head read: a request line and a few headers.
const LONGEST_HEAD: usize = 8 * 1024;

/// How long the handshake, and then the request, may take to arrive whole.
const HEAD_WITHIN: Duration = Duration::from_secs(10);

/// How long a write may stall before the phone is given up on.
const WRITE_WITHIN: Duration = Duration::from_secs(30);

/// How long a single read waits before the clock is looked at again.
const READ_STEP: Duration = Duration::from_millis(200);

/// How many connections are answered at once; more are closed straight away.
/// The phone fetches one file at a time.
const AT_ONCE: usize = 8;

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
    /// The key from the abgleich folder, if there is one.
    key: Option<Key>,
    /// The phones paired here, each with its own secret.
    phones: Vec<phones::Phone>,
    /// Where the paired phones are kept; nowhere while unset.
    home: Option<PathBuf>,
    /// This machine's fingerprint, for the pairing's number.
    fingerprint: Option<Fingerprint>,
    /// The pairing window, open or as it closed.
    window: Option<pair::Window>,
    /// The numbers used once lately, with when.
    seen: HashMap<String, Instant>,
    /// The SHA-256 of each file, by where it lies and its stamp then: worked
    /// out once, not at each look at the list.
    sums: HashMap<(PathBuf, String), String>,
}

impl Shelf {
    fn save_phones(&self) {
        if let Some(home) = &self.home {
            if let Err(e) = phones::save(home, &self.phones) {
                tracing::warn!("aufs iphone: gekoppelte iphones nicht gesichert: {e}");
            }
        }
    }

    /// Whether a pairing window is open.
    fn pairing(&self) -> bool {
        self.window.as_ref().is_some_and(pair::Window::open)
    }
}

/// The 32 bytes both sides sign with.
pub type Key = [u8; 32];

/// The files waiting, and the server offering them while any do.
pub struct Wlan {
    shelf: Arc<Mutex<Shelf>>,
    running: Option<Running>,
    identity: Option<Identity>,
}

struct Running {
    stop: Arc<AtomicBool>,
    port: u16,
    /// Connections being answered now.
    _open: Arc<AtomicUsize>,
    /// The announcement; dropped, it goes.
    announced: Option<announce::Announced>,
    /// Whether it says a window is open (`pair=1`).
    announced_pairing: bool,
}

/// The pairing window as the menu shows it.
pub struct Shown {
    pub left: Duration,
    /// A second device asked while one paired.
    pub other: bool,
    pub stage: pair::Stage,
    pub closed: Option<pair::Closed>,
}

impl Default for Wlan {
    fn default() -> Self {
        Self { shelf: Arc::new(Mutex::new(Shelf::default())), running: None, identity: None }
    }
}

impl Wlan {
    fn shelf(&self) -> std::sync::MutexGuard<'_, Shelf> {
        self.shelf.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// This machine's identity and the phones paired with it, read from
    /// `home` — the settings folder — the first time; made if there is none.
    pub fn ready(&mut self, home: &Path) -> Result<(), String> {
        if self.identity.is_some() {
            return Ok(());
        }
        let identity = Identity::load_or_make(home)?;
        let phones = phones::load(home);
        {
            let mut shelf = self.shelf();
            shelf.fingerprint = Some(identity.fingerprint);
            shelf.phones = phones;
            shelf.home = Some(home.to_path_buf());
        }
        self.identity = Some(identity);
        Ok(())
    }

    pub fn identity(&self) -> Option<&Identity> {
        self.identity.as_ref()
    }

    /// A new key for this machine: every phone paired lets go of it, and its
    /// old fingerprint leaves the key file in the abgleich folder at the next
    /// look.
    pub fn renew(&mut self) -> Result<(), String> {
        let (Some(old), Some(home)) = (&self.identity, self.shelf().home.clone()) else { return Err("not ready".into()) };
        let new = old.renew(&home)?;
        {
            let mut shelf = self.shelf();
            shelf.fingerprint = Some(new.fingerprint);
            shelf.phones.clear();
            shelf.save_phones();
            shelf.seen.clear();
            if let Some(window) = shelf.window.as_mut() {
                window.closed.get_or_insert(pair::Closed::ByHand);
            }
            shelf.window = None;
        }
        self.identity = Some(new);
        if self.running.is_some() {
            self.stop();
            self.start().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// The phones paired here.
    pub fn phones(&self) -> Vec<phones::Phone> {
        self.shelf().phones.clone()
    }

    /// Let a paired phone go: its requests are refused from now on, and it
    /// lets go of this machine too when it next asks.
    pub fn unpair(&mut self, secret: &Key) {
        let mut shelf = self.shelf();
        shelf.phones.retain(|p| &p.secret != secret);
        shelf.save_phones();
    }

    /// Whether any phone could sign a request: by the folder's key, or as
    /// one paired.
    pub fn can_sign(&self) -> bool {
        let shelf = self.shelf();
        shelf.key.is_some() || !shelf.phones.is_empty()
    }

    /// Open the pairing window, the server with it.
    pub fn open_window(&mut self) -> std::io::Result<()> {
        self.shelf().window = Some(pair::Window::new());
        if self.running.is_none() {
            self.start()?;
        }
        self.announce_as_needed();
        Ok(())
    }

    /// Close it by hand: an attempt under way ends.
    pub fn close_window(&mut self) {
        if let Some(window) = self.shelf().window.as_mut() {
            window.closed.get_or_insert(pair::Closed::ByHand);
        }
        self.announce_as_needed();
    }

    /// Forget how it closed: nothing more to show.
    pub fn dismiss_window(&mut self) {
        let mut shelf = self.shelf();
        if !shelf.pairing() {
            shelf.window = None;
        }
    }

    /// The pairing window, for the menu.
    pub fn window(&self) -> Option<Shown> {
        let mut shelf = self.shelf();
        let window = shelf.window.as_mut()?;
        window.tend();
        Some(Shown { left: window.left(), other: window.other, stage: window.stage.clone(), closed: window.closed })
    }

    /// The number the person picked (`None`: „keine passt").
    pub fn pick(&mut self, number: Option<u32>) {
        if let Some(window) = self.shelf().window.as_mut() {
            window.pick(number);
        }
    }

    /// Put files on the shelf — each with the place it is to take on the
    /// phone — and start offering them. A file already waiting under the same
    /// place is not put there twice. Returns how many were added.
    pub fn offer(&mut self, files: Vec<Offered>) -> std::io::Result<usize> {
        let (added, fresh) = {
            let mut shelf = self.shelf();
            let mut fresh = Vec::new();
            for Offered { from, path, key, stamp } in files {
                if shelf.waiting.iter().any(|w| w.path == path) {
                    continue;
                }
                let size = std::fs::metadata(&from).map(|m| m.len()).unwrap_or(0);
                shelf.next_id += 1;
                let id = shelf.next_id;
                fresh.push(from.clone());
                shelf.waiting.push(Waiting { id, from, path, size, key, stamp });
            }
            shelf.touched = Some(Instant::now());
            (fresh.len(), fresh)
        };
        let shelf = Arc::clone(&self.shelf);
        std::thread::spawn(move || {
            for from in fresh {
                let _ = sum_of(&shelf, &from);
            }
        });
        if self.running.is_none() {
            self.start()?;
        }
        Ok(added)
    }

    /// The key from the abgleich folder; `None` while there is none.
    pub fn set_key(&mut self, key: Option<Key>) {
        let mut shelf = self.shelf();
        if shelf.key != key {
            shelf.key = key;
            shelf.seen.clear();
        }
    }

    /// How many files wait.
    pub fn waiting(&self) -> usize {
        self.shelf().waiting.len()
    }

    /// Whether the server is up.
    pub fn offering(&self) -> bool {
        self.running.is_some()
    }

    /// Nothing waits, the phone has not asked for a while and no window is
    /// open: the server stops, the announcement goes. Else the announcement
    /// follows the window.
    pub fn tend(&mut self) {
        let idle = {
            let mut shelf = self.shelf();
            if let Some(window) = shelf.window.as_mut() {
                window.tend();
            }
            shelf.waiting.is_empty() && shelf.touched.is_none_or(|at| at.elapsed() > LINGER) && !shelf.pairing()
        };
        if idle {
            self.stop();
        } else {
            self.announce_as_needed();
        }
    }

    /// Take everything off the shelf and stop, unless a window is open.
    pub fn clear(&mut self) {
        let pairing = {
            let mut shelf = self.shelf();
            shelf.waiting.clear();
            shelf.pairing()
        };
        if !pairing {
            self.stop();
        }
    }

    /// `pair=1` in the announcement while the window is open, and not after.
    fn announce_as_needed(&mut self) {
        let pairing = self.shelf().pairing();
        let Some(running) = self.running.as_mut() else { return };
        if running.announced_pairing == pairing && running.announced.is_some() {
            return;
        }
        running.announced = None;
        match announce::announce(running.port, pairing) {
            Ok(announced) => {
                running.announced = Some(announced);
                running.announced_pairing = pairing;
            }
            Err(e) => tracing::warn!("aufs iphone: nicht angekündigt: {e}"),
        }
    }

    fn start(&mut self) -> std::io::Result<()> {
        let tls = self.identity.as_ref().ok_or_else(|| std::io::Error::other("no identity")).and_then(|i| i.tls().map_err(std::io::Error::other))?;
        let listener = TcpListener::bind(("0.0.0.0", 0))?;
        let port = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let pairing = self.shelf().pairing();
        let announced = announce::announce(port, pairing)?;

        let shelf = Arc::clone(&self.shelf);
        let stopping = Arc::clone(&stop);
        let open = Arc::new(AtomicUsize::new(0));
        let counting = Arc::clone(&open);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stopping.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let Some(slot) = Slot::take(&counting) else { continue };
                let shelf = Arc::clone(&shelf);
                let tls = Arc::clone(&tls);
                std::thread::spawn(move || {
                    answer(stream, &shelf, tls);
                    drop(slot);
                });
            }
        });
        tracing::info!("aufs iphone: im wlan auf port {port}");
        self.running = Some(Running { stop, port, _open: open, announced: Some(announced), announced_pairing: pairing });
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

/// One of the [`AT_ONCE`] connections answered at a time, given back when
/// dropped.
struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(open: &Arc<AtomicUsize>) -> Option<Slot> {
        let mut seen = open.load(Ordering::Acquire);
        while seen < AT_ONCE {
            match open.compare_exchange_weak(seen, seen + 1, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return Some(Slot(Arc::clone(open))),
                Err(now) => seen = now,
            }
        }
        None
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Where the key stands, for the abgleich folder in use.
#[derive(Debug, Clone, PartialEq)]
pub enum Pairing {
    /// The key, read or made.
    Ready(Key),
    /// No abgleich folder: no key.
    NoFolder,
    /// The folder's keeping-alike has not brought the file down yet.
    Pending,
    /// The file is there but cannot be read.
    Unreadable,
    /// Written by a newer kessler, in a format not known here.
    Newer,
    /// It could not be made.
    Failed(String),
}

impl Pairing {
    pub fn key(&self) -> Option<Key> {
        match self {
            Pairing::Ready(key) => Some(*key),
            _ => None,
        }
    }
}

/// The key file as read: its format, the key, the fingerprints of the
/// machines that use the folder.
struct KeyFile {
    format: f64,
    key: Key,
    macs: Vec<Fingerprint>,
}

/// The key in `folder`, made if there is none, with this machine's
/// fingerprint `own` among those listed beside it — added if missing, old
/// ones of this machine (`retired`) taken out, the others left as they are.
/// A file in the first format becomes one in the second, its key kept.
///
/// A key file that is not there yet goes under a hidden name first and is
/// then linked into place, which fails if another machine's arrived
/// meanwhile — that one is used.
pub fn pairing(folder: Option<&Path>, own: &Fingerprint, retired: &[Fingerprint]) -> Pairing {
    let Some(folder) = folder else { return Pairing::NoFolder };
    let file = folder.join(KEY_FILE);
    match read_key(&file) {
        Err(Pairing::Failed(_)) if !file.exists() => {}
        Ok(found) => return listed(found, folder, own, retired),
        Err(problem) => return problem,
    }
    if folder.join(format!(".{KEY_FILE}.icloud")).exists() {
        return Pairing::Pending;
    }
    let mut key: Key = [0; 32];
    if let Err(e) = rand::RngCore::try_fill_bytes(&mut rand::rngs::OsRng, &mut key) {
        return Pairing::Failed(e.to_string());
    }
    let aside = folder.join(format!("{KEY_FILE}.tmp"));
    if let Err(e) = crate::sync::write_new(&aside, key_text(&key, &[*own]).as_bytes()) {
        let _ = std::fs::remove_file(&aside);
        return Pairing::Failed(e.to_string());
    }
    let placed = match std::fs::hard_link(&aside, &file) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(_) if !file.exists() => std::fs::rename(&aside, &file),
        Err(_) => Ok(()),
    };
    let _ = std::fs::remove_file(&aside);
    if let Err(e) = placed {
        return Pairing::Failed(e.to_string());
    }
    match read_key(&file) {
        Ok(found) => listed(found, folder, own, retired),
        Err(problem) => problem,
    }
}

/// The key of a key file read, the file written anew if this machine's
/// fingerprint is missing, an old one of it is still there, or it is in the
/// first format.
fn listed(found: KeyFile, folder: &Path, own: &Fingerprint, retired: &[Fingerprint]) -> Pairing {
    let mut macs: Vec<Fingerprint> = found.macs.iter().filter(|m| !retired.contains(m)).copied().collect();
    if !macs.contains(own) {
        macs.push(*own);
    }
    while macs.len() > MOST_MACS {
        let Some(at) = macs.iter().position(|m| m != own) else { break };
        macs.remove(at);
    }
    if found.format < KEY_FORMAT || macs != found.macs {
        let aside = folder.join(format!("{KEY_FILE}.tmp"));
        let written = crate::sync::write_new(&aside, key_text(&found.key, &macs).as_bytes()).and_then(|_| std::fs::rename(&aside, folder.join(KEY_FILE)));
        if let Err(e) = written {
            let _ = std::fs::remove_file(&aside);
            return Pairing::Failed(e.to_string());
        }
    }
    Pairing::Ready(found.key)
}

fn key_text(key: &Key, macs: &[Fingerprint]) -> String {
    let macs: Vec<String> = macs.iter().map(|m| format!("\"{}\"", hex(m))).collect();
    format!("{{\"format\":2,\"key\":\"{}\",\"macs\":[{}]}}\n", hex(key), macs.join(","))
}

/// The key file, read.
fn read_key(file: &Path) -> Result<KeyFile, Pairing> {
    let bytes = match crate::sync::read_plain(file, 8192) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Err(Pairing::Failed("no key file".into())),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => return Err(Pairing::Unreadable),
        Err(e) => return Err(Pairing::Failed(e.to_string())),
    };
    let text = String::from_utf8(bytes).map_err(|_| Pairing::Unreadable)?;
    let json = crate::json::Json::parse(&text).ok_or(Pairing::Unreadable)?;
    let format = json.get("format").and_then(crate::json::Json::as_number).ok_or(Pairing::Unreadable)?;
    if format > KEY_FORMAT {
        return Err(Pairing::Newer);
    }
    let key = json.text("key").ok_or(Pairing::Unreadable)?;
    let key = unhex(key).and_then(|bytes| Key::try_from(bytes).ok()).ok_or(Pairing::Unreadable)?;
    let mut macs: Vec<Fingerprint> = Vec::new();
    for mac in json.list("macs").iter().filter_map(|m| m.as_str().and_then(unhex)).filter_map(|m| Fingerprint::try_from(m).ok()) {
        if !macs.contains(&mac) {
            macs.push(mac);
        }
    }
    Ok(KeyFile { format, key, macs })
}

fn mac(key: &Key, what: &str, nonce: &str, rest: &[u8]) -> Hmac<Sha256> {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(b"kessler-wlan/3 ");
    mac.update(what.as_bytes());
    mac.update(b"\n");
    mac.update(nonce.as_bytes());
    mac.update(b"\n");
    mac.update(rest);
    mac
}

/// A request's signature, as the phone makes it: over the number used once
/// and the path asked for.
#[cfg(test)]
fn request_signature(key: &Key, nonce: &str, path: &str) -> String {
    hex(&mac(key, "request", nonce, path.as_bytes()).finalize().into_bytes())
}

/// The list's proof: over the request's number and the exact bytes of the
/// answer's body.
fn list_proof(key: &Key, nonce: &str, body: &[u8]) -> String {
    hex(&mac(key, "list", nonce, body).finalize().into_bytes())
}

/// The key a request was signed with.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Signer {
    /// The abgleich folder's.
    Folder(Key),
    /// A paired phone's secret.
    Phone(Key),
}

impl Signer {
    fn key(&self) -> &Key {
        match self {
            Signer::Folder(key) | Signer::Phone(key) => key,
        }
    }
}

/// The number used once of a well-signed request and the key that signed
/// it, if one of `keys` did: `<N>:<hex>`, N 32 hex digits. Every key is
/// tried, to the last, and compared in constant time, so how long it takes
/// says nothing of which fitted or how many there are to fit.
fn signed(keys: &[Signer], header: &str, path: &str) -> Option<(String, Signer)> {
    let (nonce, signature) = header.trim().split_once(':')?;
    if nonce.len() != 32 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let signature = unhex(signature)?;
    if signature.len() != 32 {
        return None;
    }
    let mut found = 0u32;
    for (at, signer) in keys.iter().enumerate() {
        let made = mac(signer.key(), "request", nonce, path.as_bytes()).finalize().into_bytes();
        let fits = made.as_slice().ct_eq(&signature);
        found.conditional_assign(&(at as u32 + 1), fits);
    }
    let signer = keys.get((found as usize).checked_sub(1)?)?;
    Some((nonce.to_ascii_lowercase(), *signer))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()
}

/// The SHA-256 of a file, as it is now: from the shelf's store if its stamp
/// has not moved, else read and kept there.
fn sum_of(shelf: &Mutex<Shelf>, from: &Path) -> Option<String> {
    let stamp = super::phone::mark(from)?.1;
    let at = (from.to_path_buf(), stamp);
    if let Some(sum) = shelf.lock().ok()?.sums.get(&at) {
        return Some(sum.clone());
    }
    let mut file = std::fs::File::open(from).ok()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 256 * 1024];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buffer[..n]),
            Err(_) => return None,
        }
    }
    let sum = hex(&hasher.finalize());
    let mut shelf = shelf.lock().ok()?;
    shelf.sums.retain(|(path, _), _| path != from);
    shelf.sums.insert(at, sum.clone());
    Some(sum)
}

/// The TXT record's entries: the version, and `pair=1` while a window is
/// open. Nothing that tells this machine apart.
fn txt(pairing: bool) -> Vec<(&'static str, &'static str)> {
    let mut entries = vec![("v", VERSION)];
    if pairing {
        entries.push(("pair", "1"));
    }
    entries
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

    pub fn announce(port: u16, pairing: bool) -> std::io::Result<Announced> {
        let name = CString::new("kessler").unwrap_or_default();
        let kind = CString::new(super::SERVICE).unwrap_or_default();
        let mut txt: Vec<u8> = Vec::new();
        for (key, value) in super::txt(pairing) {
            let entry = format!("{key}={value}");
            txt.push(entry.len() as u8);
            txt.extend_from_slice(entry.as_bytes());
        }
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

/// The announcement on the network, by a responder of kessler's own. The
/// host it names is made up for the purpose, not this machine's name.
#[cfg(not(target_os = "macos"))]
mod announce {
    pub struct Announced {
        daemon: mdns_sd::ServiceDaemon,
        fullname: String,
    }

    pub fn announce(port: u16, pairing: bool) -> std::io::Result<Announced> {
        let daemon = mdns_sd::ServiceDaemon::new().map_err(std::io::Error::other)?;
        let mut tag = [0u8; 4];
        rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut tag);
        let host = format!("kessler-{}.local.", super::hex(&tag));
        let info = mdns_sd::ServiceInfo::new(&format!("{}.local.", super::SERVICE), "kessler", &host, "", port, super::txt(pairing).as_slice())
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

/// Whether a read gave up only for now.
fn later(e: &std::io::Error) -> bool {
    matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted)
}

type Tls = rustls::StreamOwned<rustls::ServerConnection, TcpStream>;

/// The handshake, within [`HEAD_WITHIN`]. A client that breaks it is not
/// told why: no alert is sent, the connection just closes.
fn handshake(tls: &mut Tls) -> bool {
    let until = Instant::now() + HEAD_WITHIN;
    loop {
        while tls.conn.wants_write() {
            if tls.conn.write_tls(&mut tls.sock).is_err() {
                return false;
            }
        }
        if !tls.conn.is_handshaking() {
            return true;
        }
        if Instant::now() > until {
            return false;
        }
        match tls.conn.read_tls(&mut tls.sock) {
            Ok(0) => return false,
            Ok(_) => {
                if tls.conn.process_new_packets().is_err() {
                    return false;
                }
            }
            Err(e) if later(&e) => {}
            Err(_) => return false,
        }
    }
}

/// The head of a request, read within [`HEAD_WITHIN`] and no longer than
/// [`LONGEST_HEAD`], and whatever came after it: whatever comes slower or
/// longer is not answered.
fn read_head(stream: &mut impl Read) -> Option<(String, Vec<u8>)> {
    let until = Instant::now() + HEAD_WITHIN;
    let mut head: Vec<u8> = Vec::new();
    let mut buffer = [0u8; 1024];
    loop {
        let end = [b"\r\n\r\n".as_slice(), b"\n\n"].iter().filter_map(|mark| head.windows(mark.len()).position(|w| w == *mark).map(|at| (at, mark.len()))).min();
        if let Some((at, length)) = end {
            let rest = head.split_off(at + length);
            head.truncate(at);
            return String::from_utf8(head).ok().map(|head| (head, rest));
        }
        if head.len() > LONGEST_HEAD || Instant::now() > until {
            return None;
        }
        match stream.read(&mut buffer) {
            Ok(0) => return None,
            Ok(n) => head.extend_from_slice(&buffer[..n]),
            Err(e) if later(&e) => {}
            Err(_) => return None,
        }
    }
}

/// The number used once of a request rightly signed under a key known here
/// and not seen in the last [`REMEMBERED`], and that key; noted as seen.
fn admitted(shelf: &Mutex<Shelf>, auth: Option<&str>, path: &str) -> Option<(String, Signer)> {
    let mut shelf = shelf.lock().ok()?;
    let keys: Vec<Signer> = shelf.key.map(Signer::Folder).into_iter().chain(shelf.phones.iter().map(|p| Signer::Phone(p.secret))).collect();
    let (nonce, signer) = signed(&keys, auth?, path)?;
    shelf.seen.retain(|_, at| at.elapsed() < REMEMBERED);
    if shelf.seen.contains_key(&nonce) {
        return None;
    }
    shelf.seen.insert(nonce.clone(), Instant::now());
    Some((nonce, signer))
}

/// One connection: TLS or nothing, then one request, answered, and closed.
fn answer(stream: TcpStream, shelf: &Mutex<Shelf>, tls: Arc<rustls::ServerConfig>) {
    let Ok(peer) = stream.peer_addr() else { return };
    if !nearby(peer.ip()) {
        return;
    }
    let _ = stream.set_write_timeout(Some(WRITE_WITHIN));
    let _ = stream.set_read_timeout(Some(HEAD_WITHIN));
    let mut first = [0u8; 1];
    if !matches!(stream.peek(&mut first), Ok(1) if first[0] == 0x16) {
        return;
    }
    let _ = stream.set_read_timeout(Some(READ_STEP));
    let Ok(connection) = rustls::ServerConnection::new(tls) else { return };
    let mut tls = rustls::StreamOwned::new(connection, stream);
    if !handshake(&mut tls) || tls.conn.alpn_protocol() != Some(identity::PROTOCOL) {
        return;
    }
    if let Some((head, rest)) = read_head(&mut tls) {
        respond(&mut tls, shelf, &head, rest);
    }
    tls.conn.send_close_notify();
    let _ = tls.flush();
}

/// One request, answered.
fn respond<S: Read + Write>(out: &mut S, shelf: &Mutex<Shelf>, head: &str, rest: Vec<u8>) {
    let mut lines = head.lines();
    let first = lines.next().unwrap_or("");
    let auth = lines.filter_map(|line| line.split_once(':')).find(|(name, _)| name.trim().eq_ignore_ascii_case(AUTH)).map(|(_, value)| value);
    let mut parts = first.split_whitespace();
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if method == "GET" && path == "/pair" {
        pair::answer(out, shelf, rest, pair::Fresh::new);
        return;
    }
    let Some((nonce, signer)) = admitted(shelf, auth, path) else {
        let _ = out.write_all(b"HTTP/1.0 401 Unauthorized\r\nContent-Length: 0\r\n\r\n");
        return;
    };
    if method != "GET" {
        let _ = out.write_all(b"HTTP/1.0 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n");
        return;
    }
    if let Ok(mut s) = shelf.lock() {
        s.touched = Some(Instant::now());
    }
    let id = |prefix: &str| path.strip_prefix(prefix).and_then(|n| n.parse::<u64>().ok());
    if path == "/list" {
        let waiting = shelf.lock().map(|s| s.waiting.clone()).unwrap_or_default();
        let summed: Vec<(Waiting, String)> = waiting.into_iter().filter_map(|w| sum_of(shelf, &w.from).map(|sum| (w, sum))).collect();
        let body = list(&summed);
        let head = format!(
            "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{PROOF}: {}\r\n\r\n",
            body.len(),
            list_proof(signer.key(), &nonce, body.as_bytes())
        );
        let _ = out.write_all(head.as_bytes()).and_then(|_| out.write_all(body.as_bytes()));
    } else if let Some(id) = id("/file/") {
        let from = shelf.lock().ok().and_then(|s| s.waiting.iter().find(|w| w.id == id).map(|w| w.from.clone()));
        match from.and_then(|from| std::fs::File::open(from).ok()) {
            Some(file) => {
                let size = file.metadata().map(|m| m.len()).unwrap_or(0);
                let head = format!("HTTP/1.0 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {size}\r\n\r\n");
                if out.write_all(head.as_bytes()).is_ok() {
                    let mut file = file.take(size);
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
    } else if path == "/forget" {
        let Signer::Phone(secret) = signer else {
            let _ = out.write_all(b"HTTP/1.0 403 Forbidden\r\nContent-Length: 0\r\n\r\n");
            return;
        };
        if let Ok(mut s) = shelf.lock() {
            s.phones.retain(|p| p.secret != secret);
            s.save_phones();
        }
        let _ = out.write_all(b"HTTP/1.0 204 No Content\r\nContent-Length: 0\r\n\r\n");
    } else {
        let _ = out.write_all(b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\n\r\n");
    }
    let _ = out.flush();
}

/// What waits, as the phone reads it, each file with the SHA-256 of its
/// content.
fn list(waiting: &[(Waiting, String)]) -> String {
    let files: Vec<String> = waiting
        .iter()
        .map(|(w, sum)| {
            format!(
                "{{\"id\":{},\"path\":\"{}\",\"size\":{},\"key\":\"{}\",\"stamp\":\"{}\",\"sha256\":\"{}\"}}",
                w.id,
                escape(&w.path),
                w.size,
                escape(&w.key),
                escape(&w.stamp),
                sum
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
    use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};

    #[test]
    fn only_the_local_network_is_answered() {
        assert!(nearby("192.168.1.20".parse().unwrap()));
        assert!(nearby("10.0.0.3".parse().unwrap()));
        assert!(nearby("fe80::1".parse().unwrap()));
        assert!(nearby("::ffff:192.168.0.4".parse().unwrap()));
        assert!(!nearby("8.8.8.8".parse().unwrap()));
        assert!(!nearby("2001:db8::1".parse().unwrap()));
    }

    /// The folder's key, the phone's secret and the number of `docs/sync.md`'s
    /// examples.
    const KEY: Key = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    ];
    fn secret() -> Key {
        Key::try_from(unhex("915ba40c765ddd418c8297a6558be434c6ee70399932446ad1d439af34a43ffe").unwrap()).unwrap()
    }
    const N: &str = "000102030405060708090a0b0c0d0e0f";

    /// The values the phone is checked against too.
    #[test]
    fn the_signatures_are_those_both_sides_agree_on() {
        assert_eq!(unhex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f").unwrap(), KEY);
        let s = secret();
        assert_eq!(request_signature(&s, N, "/list"), "ddbec631715600fe0fd0e1418672e644deb90109c5f0473b1a0b1833477f0cfb");
        assert_eq!(request_signature(&s, N, "/file/3"), "4713686c1f2c17ee3e568f473eb029d2b807d17e6bbfb38f16f606277573bc98");
        assert_eq!(list_proof(&s, N, br#"{"files":[]}"#), "9bb4230796c6e9e0addee676d3dc6a1275968961d279fcf7945bb86b81a44101");
        assert_eq!(request_signature(&KEY, N, "/list"), "cfe4a0af504f7ae91b37083714dcb12897aa2c8190f13aa6e9ef252d621573bb");
        assert_eq!(list_proof(&KEY, N, br#"{"files":[]}"#), "99947deeaf2ba3f2497b76cce9a7f465c1a04dfdc8c626c85e2945743e11b9d0");
    }

    #[test]
    fn only_a_well_formed_signature_is_taken_and_its_key_named() {
        let keys = [Signer::Folder(KEY), Signer::Phone([9; 32]), Signer::Phone(secret())];
        let good = format!("{N}:{}", request_signature(&KEY, N, "/list"));
        assert_eq!(signed(&keys, &good, "/list"), Some((N.to_string(), Signer::Folder(KEY))));
        let by_phone = format!("{N}:{}", request_signature(&secret(), N, "/list"));
        assert_eq!(signed(&keys, &by_phone, "/list"), Some((N.to_string(), Signer::Phone(secret()))), "any key known, not only the first");
        assert_eq!(signed(&keys[..2], &by_phone, "/list"), None, "a phone no longer paired");
        let upper = format!(" {N}:{} ", request_signature(&KEY, N, "/list").to_uppercase());
        assert_eq!(signed(&keys, &upper, "/list").map(|s| s.0).as_deref(), Some(N), "the signature's hex in either case");
        assert_eq!(signed(&keys, &good.replacen('a', "A", 1), "/list"), None);
        assert_eq!(signed(&keys, &good, "/file/3"), None, "for another path");
        assert_eq!(signed(&[], &good, "/list"), None, "under no key at all");
        for bad in ["", ":", N, &good[..good.len() - 2], &format!("{}:{}", &N[2..], &good[33..]), &format!("{N}x:{}", &good[33..]), &format!("{}:{}", N.replace('0', "g"), &good[33..])] {
            assert_eq!(signed(&keys, bad, "/list"), None, "{bad:?}");
        }
    }

    #[test]
    fn the_list_is_json_with_names_escaped() {
        let waiting = vec![(
            Waiting { id: 3, from: PathBuf::from("/x"), path: "a \"b\"/c.mp3".into(), size: 9, key: "k".into(), stamp: "9-1".into() },
            "ab".repeat(32),
        )];
        assert_eq!(
            list(&waiting),
            format!(r#"{{"files":[{{"id":3,"path":"a \"b\"/c.mp3","size":9,"key":"k","stamp":"9-1","sha256":"{}"}}]}}"#, "ab".repeat(32))
        );
        assert_eq!(txt(false), vec![("v", "3")]);
        assert_eq!(txt(true), vec![("v", "3"), ("pair", "1")]);
    }

    /// Takes any certificate, as the phone does while pairing; the
    /// handshake's signature is still checked.
    #[derive(Debug)]
    struct AnyKey(Arc<rustls::crypto::CryptoProvider>);

    impl ServerCertVerifier for AnyKey {
        fn verify_server_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
            Ok(ServerCertVerified::assertion())
        }
        fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &rustls::DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
            Err(rustls::Error::General("tls 1.3 only".into()))
        }
        fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &rustls::DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
            rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
        }
        fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
            self.0.signature_verification_algorithms.supported_schemes()
        }
    }

    type Phone = rustls::StreamOwned<rustls::ClientConnection, TcpStream>;

    /// A TLS 1.3 connection as the phone opens it, offering `alpn`.
    fn connect(port: u16, alpn: &[u8]) -> Phone {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut config = rustls::ClientConfig::builder_with_provider(Arc::clone(&provider))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyKey(provider)))
            .with_no_client_auth();
        if !alpn.is_empty() {
            config.alpn_protocols = vec![alpn.to_vec()];
        }
        let tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let connection = rustls::ClientConnection::new(Arc::new(config), ServerName::try_from("kessler").unwrap()).unwrap();
        rustls::StreamOwned::new(connection, tcp)
    }

    /// Everything until the other side closes, or breaks off.
    fn all_of(mut s: impl Read) -> Vec<u8> {
        let mut said = Vec::new();
        let mut buffer = [0u8; 4096];
        while let Ok(n) = s.read(&mut buffer) {
            if n == 0 {
                break;
            }
            said.extend_from_slice(&buffer[..n]);
        }
        said
    }

    fn ask(port: u16, request: &str) -> String {
        let mut s = connect(port, identity::PROTOCOL);
        s.write_all(request.as_bytes()).unwrap();
        s.flush().unwrap();
        String::from_utf8(all_of(s)).unwrap()
    }

    /// A shelf with one file waiting, under [`KEY`] and with one phone
    /// paired under [`secret`], answered over TLS on a port of its own.
    fn serving(name: &str) -> (Arc<Mutex<Shelf>>, u16, PathBuf) {
        let dir = std::env::temp_dir().join(format!("kessler-wlan-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.mp3");
        std::fs::write(&file, b"sound").unwrap();
        std::fs::write(dir.join("other.mp3"), b"other").unwrap();
        let identity = identity::tests::agreed(0);
        let phone = phones::Phone { name: "iphone".into(), since: "2026-12-02".into(), secret: secret() };
        let shelf = Arc::new(Mutex::new(Shelf {
            key: Some(KEY),
            phones: vec![phone],
            home: Some(dir.join("home")),
            fingerprint: Some(identity.fingerprint),
            ..Default::default()
        }));
        shelf.lock().unwrap().waiting.push(Waiting { id: 1, from: file, path: "a/b/t.mp3".into(), size: 5, key: "k".into(), stamp: "5-1".into() });
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let serving = Arc::clone(&shelf);
        let tls = identity.tls().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shelf = Arc::clone(&serving);
                let tls = Arc::clone(&tls);
                std::thread::spawn(move || answer(stream, &shelf, tls));
            }
        });
        (shelf, port, dir)
    }

    /// A request signed under `key` with a number of its own.
    fn signed_by(key: &Key, path: &str, nonce: &str) -> String {
        format!("GET {path} HTTP/1.0\r\nHost: kessler\r\nx-kessler-auth: {nonce}:{}\r\nConnection: close\r\n\r\n", request_signature(key, nonce, path))
    }

    fn signed_request(path: &str, nonce: &str) -> String {
        signed_by(&KEY, path, nonce)
    }

    fn nonce(n: u32) -> String {
        format!("{n:032x}")
    }

    const REFUSED: &str = "HTTP/1.0 401 Unauthorized\r\nContent-Length: 0\r\n\r\n";

    /// TLS 1.3, `kessler/3`, and the certificate whose key has the
    /// fingerprint the phone was told.
    #[test]
    fn it_speaks_tls_13_under_its_fingerprint() {
        let (_shelf, port, dir) = serving("tls");
        let mut s = connect(port, identity::PROTOCOL);
        s.write_all(signed_request("/list", &nonce(1)).as_bytes()).unwrap();
        s.flush().unwrap();
        assert_eq!(s.conn.protocol_version(), Some(rustls::ProtocolVersion::TLSv1_3));
        assert_eq!(s.conn.alpn_protocol(), Some(identity::PROTOCOL));
        let cert = s.conn.peer_certificates().unwrap()[0].to_vec();
        assert!(identity::certifies(&cert, &identity::tests::agreed(0).fingerprint));
        assert!(String::from_utf8(all_of(s)).unwrap().starts_with("HTTP/1.0 200"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Plain HTTP, as before, gets no word; nor a TLS client that does not
    /// offer `kessler/3`.
    #[test]
    fn plain_words_and_other_protocols_get_nothing() {
        let (shelf, port, dir) = serving("plain");
        let mut plain = TcpStream::connect(("127.0.0.1", port)).unwrap();
        plain.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
        plain.write_all(signed_request("/done/1", &nonce(1)).as_bytes()).unwrap();
        assert!(all_of(&plain).is_empty());
        assert_eq!(shelf.lock().unwrap().waiting.len(), 1);
        for alpn in [b"http/1.1".as_slice(), b""] {
            let mut s = connect(port, alpn);
            let _ = s.write_all(signed_request("/done/1", &nonce(2)).as_bytes());
            let _ = s.flush();
            assert!(all_of(s).is_empty(), "{alpn:?}");
        }
        assert_eq!(shelf.lock().unwrap().waiting.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Offered, listed, fetched and taken off, over TLS — without the
    /// announcement, which needs a network to speak on. By the folder's key
    /// and by a paired phone's, the list proven by the key that asked.
    #[test]
    fn a_file_goes_round() {
        let (shelf, port, dir) = serving("round");
        for (key, n) in [(KEY, 1), (secret(), 2)] {
            let said = ask(port, &signed_by(&key, "/list", &nonce(n)));
            let (head, body) = said.split_once("\r\n\r\n").unwrap();
            let sum = hex(&Sha256::digest(b"sound"));
            assert_eq!(body, format!(r#"{{"files":[{{"id":1,"path":"a/b/t.mp3","size":5,"key":"k","stamp":"5-1","sha256":"{sum}"}}]}}"#));
            let proof = head.lines().find_map(|l| l.strip_prefix("X-Kessler-Proof: ")).unwrap();
            assert_eq!(proof, list_proof(&key, &nonce(n), body.as_bytes()));
        }
        assert!(ask(port, &signed_by(&secret(), "/file/1", &nonce(3))).ends_with("\r\n\r\nsound"));
        assert!(ask(port, &signed_request("/done/1", &nonce(4))).starts_with("HTTP/1.0 204"));
        assert!(shelf.lock().unwrap().waiting.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Without the header, with a wrong one, under a key nobody here knows,
    /// for another path: `401` and nothing else — not even for paths that
    /// do not exist.
    #[test]
    fn unsigned_requests_get_nothing_but_401() {
        let (shelf, port, dir) = serving("refused");
        assert_eq!(ask(port, "GET /list HTTP/1.0\r\n\r\n"), REFUSED);
        assert_eq!(ask(port, "GET /file/1 HTTP/1.0\r\n\r\n"), REFUSED);
        assert_eq!(ask(port, "GET /nothing HTTP/1.0\r\n\r\n"), REFUSED);
        assert_eq!(ask(port, "POST /list HTTP/1.0\r\n\r\n"), REFUSED);
        assert_eq!(ask(port, &format!("GET /list HTTP/1.0\r\nX-Kessler-Auth: {}:{}\r\n\r\n", nonce(5), "00".repeat(32))), REFUSED);
        assert_eq!(ask(port, "GET /list HTTP/1.0\r\nX-Kessler-Auth: rubbish\r\n\r\n"), REFUSED);
        assert_eq!(ask(port, &signed_by(&[5; 32], "/list", &nonce(6))), REFUSED, "a key that fits none");
        let wrong = signed_request("/file/1", &nonce(7)).replace("GET /file/1", "GET /done/1");
        assert_eq!(ask(port, &wrong), REFUSED);
        assert_eq!(shelf.lock().unwrap().waiting.len(), 1);
        shelf.lock().unwrap().key = None;
        assert_eq!(ask(port, &signed_request("/list", &nonce(8))), REFUSED);
        shelf.lock().unwrap().key = Some(KEY);
        assert!(ask(port, &signed_request("/list", &nonce(9)).replace("x-kessler-auth", "X-KESSLER-AUTH")).starts_with("HTTP/1.0 200"));
        assert!(shelf.lock().unwrap().touched.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_number_used_once_is_refused_the_second_time() {
        let (_shelf, port, dir) = serving("replay");
        let request = signed_request("/list", &nonce(1));
        assert!(ask(port, &request).starts_with("HTTP/1.0 200"));
        assert_eq!(ask(port, &request), REFUSED);
        assert_eq!(ask(port, &request.replace(&nonce(1), &nonce(1).to_uppercase())), REFUSED);
        assert_eq!(ask(port, &signed_by(&secret(), "/list", &nonce(1))), REFUSED, "nor under another key");
        let file = signed_request("/file/1", &nonce(1));
        assert_eq!(ask(port, &file), REFUSED, "nor for another path");
        assert!(ask(port, &signed_request("/file/1", &nonce(2))).starts_with("HTTP/1.0 200"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Only the files on the shelf, by their number: no path, no other
    /// number, reaches anything else.
    #[test]
    fn nothing_but_the_waiting_files_can_be_fetched() {
        let (_shelf, port, dir) = serving("only");
        let other = dir.join("other.mp3").display().to_string();
        for (n, path) in ["/file/2", "/file/0", "/file/-1", "/file/1/../other.mp3", "/file/../other.mp3", "/file/%2e%2e/other.mp3", &format!("/file/{other}"), "/file/18446744073709551616", "/other.mp3"].into_iter().enumerate() {
            let said = ask(port, &signed_request(path, &nonce(n as u32 + 100)));
            assert!(said.starts_with("HTTP/1.0 404"), "{path}: {said}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `/forget` lets the phone go whose secret signed it — not with the
    /// folder's key.
    #[test]
    fn forget_needs_the_phones_own_secret() {
        let (shelf, port, dir) = serving("forget");
        assert!(ask(port, &signed_request("/forget", &nonce(1))).starts_with("HTTP/1.0 403"));
        assert_eq!(shelf.lock().unwrap().phones.len(), 1);
        assert!(ask(port, &signed_by(&secret(), "/forget", &nonce(2))).starts_with("HTTP/1.0 204"));
        assert!(shelf.lock().unwrap().phones.is_empty());
        assert!(phones::load(&dir.join("home")).is_empty(), "kept so");
        assert_eq!(ask(port, &signed_by(&secret(), "/list", &nonce(3))), REFUSED, "and refused from then on");
        assert!(ask(port, &signed_request("/list", &nonce(4))).starts_with("HTTP/1.0 200"), "the folder's key still works");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A head that goes on and on is cut off, not read into memory without
    /// end; nor is one that never ends answered.
    #[test]
    fn a_head_too_long_is_not_answered() {
        let (_shelf, port, dir) = serving("long");
        let mut s = connect(port, identity::PROTOCOL);
        let line = format!("X-Filler: {}\r\n", "a".repeat(1000));
        let mut sent = 0;
        let _ = s.write_all(b"GET /list HTTP/1.0\r\n");
        while sent < LONGEST_HEAD * 4 {
            if s.write_all(line.as_bytes()).and_then(|_| s.flush()).is_err() {
                break;
            }
            sent += line.len();
        }
        let _ = s.write_all(b"\r\n");
        let _ = s.flush();
        let said = all_of(s);
        assert!(said.is_empty(), "{}", String::from_utf8_lossy(&said));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_so_many_connections_at_once() {
        let open = Arc::new(AtomicUsize::new(0));
        let slots: Vec<Slot> = (0..AT_ONCE).map(|_| Slot::take(&open).unwrap()).collect();
        assert!(Slot::take(&open).is_none());
        drop(slots);
        assert_eq!(open.load(Ordering::Acquire), 0);
        assert!(Slot::take(&open).is_some());
    }

    /// The phone's end of a pairing: lines either way.
    struct PairingPhone {
        s: Phone,
        buffer: Vec<u8>,
    }

    impl PairingPhone {
        /// `GET /pair`, and the status it got.
        fn open(port: u16) -> (PairingPhone, String) {
            let mut s = connect(port, identity::PROTOCOL);
            s.write_all(b"GET /pair HTTP/1.0\r\nHost: kessler\r\n\r\n").unwrap();
            s.flush().unwrap();
            let mut phone = PairingPhone { s, buffer: Vec::new() };
            let head = phone.until(b"\r\n\r\n").unwrap_or_default();
            (phone, head)
        }

        fn until(&mut self, end: &[u8]) -> Option<String> {
            let mut chunk = [0u8; 1024];
            loop {
                if let Some(at) = self.buffer.windows(end.len()).position(|w| w == end) {
                    let line: Vec<u8> = self.buffer.drain(..at + end.len()).collect();
                    return Some(String::from_utf8_lossy(&line[..at]).into_owned());
                }
                match self.s.read(&mut chunk) {
                    Ok(0) | Err(_) => return None,
                    Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
                }
            }
        }

        fn send(&mut self, line: &str) {
            let _ = self.s.write_all(format!("{line}\n").as_bytes());
            let _ = self.s.flush();
        }

        fn hear(&mut self) -> crate::json::Json {
            let line = self.until(b"\n").unwrap_or_default();
            crate::json::Json::parse(&line).unwrap_or(crate::json::Json::Null)
        }

        fn bytes<const N: usize>(said: &crate::json::Json, field: &str) -> [u8; N] {
            <[u8; N]>::try_from(unhex(said.text(field).unwrap()).unwrap()).unwrap()
        }
    }

    /// A shelf as above, its server making the agreed secrets for each
    /// attempt, a window open if asked.
    fn pairing_served(name: &str, window: bool) -> (Arc<Mutex<Shelf>>, u16, PathBuf) {
        let (shelf, _, dir) = serving(name);
        shelf.lock().unwrap().phones.clear();
        if window {
            shelf.lock().unwrap().window = Some(pair::Window::new());
        }
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let serving = Arc::clone(&shelf);
        let tls = identity::tests::agreed(0).tls().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shelf = Arc::clone(&serving);
                let tls = Arc::clone(&tls);
                std::thread::spawn(move || {
                    let _ = stream.set_read_timeout(Some(READ_STEP));
                    let mut tls = rustls::StreamOwned::new(rustls::ServerConnection::new(tls).unwrap(), stream);
                    if !handshake(&mut tls) {
                        return;
                    }
                    let Some((head, rest)) = read_head(&mut tls) else { return };
                    if head.starts_with("GET /pair ") {
                        pair::answer(&mut tls, &shelf, rest, pair::tests::agreed_fresh);
                    } else {
                        respond(&mut tls, &shelf, &head, rest);
                    }
                    tls.conn.send_close_notify();
                    let _ = tls.flush();
                });
            }
        });
        (shelf, port, dir)
    }

    fn stage(shelf: &Mutex<Shelf>) -> pair::Stage {
        shelf.lock().unwrap().window.as_ref().unwrap().stage.clone()
    }

    fn wait_for(shelf: &Mutex<Shelf>, what: impl Fn(&pair::Stage) -> bool) -> pair::Stage {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let now = stage(shelf);
            if what(&now) || Instant::now() > until {
                return now;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The phone's side with the agreed values, up to its confirmation: the
    /// commitment checked, the number worked out.
    fn up_to_the_number(port: u16, name: &str) -> (PairingPhone, pair::Keys, [u8; 128]) {
        let (mut phone, head) = PairingPhone::open(port);
        assert_eq!(head, "HTTP/1.0 200 OK");
        let phone_secret = pair::tests::fixed(0x00);
        let phone_key = pair::tests::public(&phone_secret);
        phone.send(&format!("{{\"step\":\"hello\",\"pk\":\"{}\"}}", hex(&phone_key)));
        let commit = phone.hear();
        assert_eq!(commit.text("step"), Some("commit"));
        let mac_key: [u8; 32] = PairingPhone::bytes(&commit, "pk");
        let promised: [u8; 32] = PairingPhone::bytes(&commit, "commit");
        let phone_nonce: [u8; 16] = std::array::from_fn(|i| 0x40 + i as u8);
        phone.send(&format!("{{\"step\":\"nonce\",\"nonce\":\"{}\"}}", hex(&phone_nonce)));
        let said = phone.hear();
        let mac_nonce: [u8; 16] = PairingPhone::bytes(&said, "nonce");
        assert_eq!(pair::commitment(&mac_key, &phone_key, &mac_nonce), promised);
        let cert = phone.s.conn.peer_certificates().unwrap()[0].to_vec();
        let fp = identity::tests::agreed(0).fingerprint;
        assert!(identity::certifies(&cert, &fp));
        let view = pair::view(&phone_key, &mac_key, &phone_nonce, &mac_nonce, &fp);
        let shared = x25519_dalek::StaticSecret::from(phone_secret).diffie_hellman(&x25519_dalek::PublicKey::from(mac_key)).to_bytes();
        let keys = pair::keys(&shared, &view).unwrap();
        let mine = pair::confirmation(&keys.phone, "phone", &view, name);
        phone.send(&format!("{{\"step\":\"confirm\",\"name\":\"{name}\",\"mac\":\"{}\",\"later\":1}}", hex(&mine)));
        (phone, keys, view)
    }

    /// From `hello` to `done` with the agreed values: the number is
    /// 425 168, the person picks it, the phone checks the confirmation and
    /// says done, and the secret is kept.
    #[test]
    fn a_phone_pairs() {
        let (shelf, port, dir) = pairing_served("pairs", true);
        let (mut phone, keys, view) = up_to_the_number(port, "iphone");
        let pair::Stage::Choosing { name, numbers } = wait_for(&shelf, |s| matches!(s, pair::Stage::Choosing { .. })) else { panic!("no choice") };
        assert_eq!(name, "iphone");
        assert!(numbers.contains(&425168));
        shelf.lock().unwrap().window.as_mut().unwrap().pick(Some(425168));
        let confirmed = phone.hear();
        assert_eq!(confirmed.text("step"), Some("confirm"));
        let theirs: [u8; 32] = PairingPhone::bytes(&confirmed, "mac");
        assert_eq!(theirs, pair::confirmation(&keys.mac, "mac", &view, "iphone"));
        assert_eq!(hex(&theirs), "7bb54493c7736663468c6fd14afb3fee3ad3f62a6af8fe1987d0a5f2dfd6204e");
        assert_eq!(stage(&shelf), pair::Stage::Accepted { name: "iphone".into() });
        assert!(shelf.lock().unwrap().phones.is_empty(), "nothing kept before done");
        phone.send(r#"{"step":"done"}"#);
        wait_for(&shelf, |s| matches!(s, pair::Stage::Paired { .. }));
        let s = shelf.lock().unwrap();
        assert_eq!(s.window.as_ref().unwrap().closed, Some(pair::Closed::Paired));
        assert_eq!(s.phones.len(), 1);
        assert_eq!(hex(&s.phones[0].secret), "915ba40c765ddd418c8297a6558be434c6ee70399932446ad1d439af34a43ffe");
        assert_eq!(phones::load(&dir.join("home")), s.phones, "kept so");
        drop(s);
        assert!(ask(port, &signed_by(&secret(), "/list", &nonce(1))).starts_with("HTTP/1.0 200"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_a_window_pairing_is_forbidden() {
        let (shelf, port, dir) = pairing_served("closed", false);
        assert_eq!(PairingPhone::open(port).1, "HTTP/1.0 403 Forbidden\r\nContent-Length: 0");
        shelf.lock().unwrap().window = Some(pair::Window::new());
        shelf.lock().unwrap().window.as_mut().unwrap().closed = Some(pair::Closed::ByHand);
        assert!(PairingPhone::open(port).1.starts_with("HTTP/1.0 403"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One phone at a time: a second gets `409`, and the window says so.
    #[test]
    fn a_second_phone_is_turned_away() {
        let (shelf, port, dir) = pairing_served("second", true);
        let (_first, _, _) = up_to_the_number(port, "iphone");
        wait_for(&shelf, |s| matches!(s, pair::Stage::Choosing { .. }));
        assert!(!shelf.lock().unwrap().window.as_ref().unwrap().other);
        assert!(PairingPhone::open(port).1.starts_with("HTTP/1.0 409"));
        assert!(shelf.lock().unwrap().window.as_ref().unwrap().other);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A wrong number, „keine passt", a phone that goes: three attempts, and
    /// the window is closed. A bad confirmation is never shown.
    #[test]
    fn three_attempts_that_fail_close_the_window() {
        let (shelf, port, dir) = pairing_served("three", true);
        let (mut phone, _, _) = up_to_the_number(port, "iphone");
        wait_for(&shelf, |s| matches!(s, pair::Stage::Choosing { .. }));
        shelf.lock().unwrap().window.as_mut().unwrap().pick(Some(425169));
        assert_eq!(phone.hear().text("step"), Some("abort"));
        assert_eq!(wait_for(&shelf, |s| *s == pair::Stage::Wrong), pair::Stage::Wrong);

        let (mut phone, _, _) = up_to_the_number(port, "küche");
        wait_for(&shelf, |s| matches!(s, pair::Stage::Choosing { .. }));
        phone.send(r#"{"step":"abort"}"#);
        assert_eq!(wait_for(&shelf, |s| *s == pair::Stage::PhoneStopped), pair::Stage::PhoneStopped);
        assert!(shelf.lock().unwrap().window.as_ref().unwrap().open());

        let (mut phone, head) = PairingPhone::open(port);
        assert_eq!(head, "HTTP/1.0 200 OK");
        phone.send(&format!("{{\"step\":\"hello\",\"pk\":\"{}\"}}", hex(&pair::tests::public(&[3; 32]))));
        phone.hear();
        phone.send(&format!("{{\"step\":\"nonce\",\"nonce\":\"{}\"}}", "00".repeat(16)));
        phone.hear();
        phone.send(&format!("{{\"step\":\"confirm\",\"name\":\"iphone\",\"mac\":\"{}\"}}", "00".repeat(32)));
        assert_eq!(phone.hear().text("step"), Some("abort"));
        assert_eq!(wait_for(&shelf, |s| *s == pair::Stage::Broken), pair::Stage::Broken);
        assert_eq!(shelf.lock().unwrap().window.as_ref().unwrap().closed, Some(pair::Closed::Tries));
        assert!(PairingPhone::open(port).1.starts_with("HTTP/1.0 403"));
        assert!(shelf.lock().unwrap().phones.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A phone key of small order: the shared secret is all zeros, and the
    /// attempt ends before any number.
    #[test]
    fn a_phone_key_of_small_order_ends_it() {
        let (shelf, port, dir) = pairing_served("zero", true);
        let (mut phone, _) = PairingPhone::open(port);
        phone.send(&format!("{{\"step\":\"hello\",\"pk\":\"{}\"}}", "00".repeat(32)));
        assert_eq!(phone.hear().text("step"), Some("commit"));
        phone.send(&format!("{{\"step\":\"nonce\",\"nonce\":\"{}\"}}", "00".repeat(16)));
        assert_eq!(phone.hear().text("step"), Some("nonce"));
        assert_eq!(phone.hear().text("step"), Some("abort"));
        assert_eq!(wait_for(&shelf, |s| *s == pair::Stage::Broken), pair::Stage::Broken);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Opened and closed without a word, or with something else than
    /// `hello`: no attempt, not counted.
    #[test]
    fn a_phone_that_says_nothing_is_no_attempt() {
        let (shelf, port, dir) = pairing_served("silent", true);
        for _ in 0..4 {
            let (phone, head) = PairingPhone::open(port);
            assert_eq!(head, "HTTP/1.0 200 OK");
            drop(phone);
        }
        let (mut phone, _) = PairingPhone::open(port);
        phone.send(r#"{"step":"nonce"}"#);
        std::thread::sleep(Duration::from_millis(300));
        let s = shelf.lock().unwrap();
        assert!(s.window.as_ref().unwrap().open());
        assert_eq!(s.window.as_ref().unwrap().stage, pair::Stage::Open);
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    const OWN: Fingerprint = [0xaa; 32];

    #[test]
    fn the_key_is_made_once_and_kept_with_the_fingerprints() {
        let folder = std::env::temp_dir().join(format!("kessler-wlan-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(pairing(None, &OWN, &[]), Pairing::NoFolder);
        let Pairing::Ready(key) = pairing(Some(&folder), &OWN, &[]) else { panic!("no key made") };
        let text = std::fs::read_to_string(folder.join(KEY_FILE)).unwrap();
        assert_eq!(text, format!("{{\"format\":2,\"key\":\"{}\",\"macs\":[\"{}\"]}}\n", hex(&key), hex(&OWN)));
        assert!(!folder.join(format!("{KEY_FILE}.tmp")).exists());
        assert_eq!(pairing(Some(&folder), &OWN, &[]), Pairing::Ready(key), "read again, not made anew");
        assert_eq!(std::fs::read_to_string(folder.join(KEY_FILE)).unwrap(), text, "and not written again");

        let key_hex = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
        std::fs::write(folder.join(KEY_FILE), format!(r#"{{"format":1,"key":"{key_hex}","by":"x"}}"#)).unwrap();
        assert_eq!(pairing(Some(&folder), &OWN, &[]), Pairing::Ready(KEY));
        assert_eq!(std::fs::read_to_string(folder.join(KEY_FILE)).unwrap(), format!("{{\"format\":2,\"key\":\"{key_hex}\",\"macs\":[\"{}\"]}}\n", hex(&OWN)));

        let (other, old) = ([0x11u8; 32], [0x22u8; 32]);
        std::fs::write(folder.join(KEY_FILE), format!(r#"{{"format":2,"key":"{key_hex}","macs":["{}","{}"]}}"#, hex(&other), hex(&old))).unwrap();
        assert_eq!(pairing(Some(&folder), &OWN, &[old]), Pairing::Ready(KEY));
        assert_eq!(
            std::fs::read_to_string(folder.join(KEY_FILE)).unwrap(),
            format!("{{\"format\":2,\"key\":\"{key_hex}\",\"macs\":[\"{}\",\"{}\"]}}\n", hex(&other), hex(&OWN))
        );

        let many: Vec<String> = (0..16u8).map(|i| format!("\"{}\"", hex(&[i + 1; 32]))).collect();
        std::fs::write(folder.join(KEY_FILE), format!(r#"{{"format":2,"key":"{key_hex}","macs":[{}]}}"#, many.join(","))).unwrap();
        assert_eq!(pairing(Some(&folder), &OWN, &[]), Pairing::Ready(KEY));
        let file = read_key(&folder.join(KEY_FILE)).ok().unwrap();
        assert_eq!(file.macs.len(), 16);
        assert_eq!(file.macs[0], [2; 32]);
        assert_eq!(file.macs[15], OWN);

        for (text, problem) in [
            ("{\"format\":2,\"key\":\"00\"}", Pairing::Unreadable),
            ("{\"format\":2,\"key\":\"zz0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f\"}", Pairing::Unreadable),
            ("{\"format\":2", Pairing::Unreadable),
            ("{\"key\":\"000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f\"}", Pairing::Unreadable),
            ("{\"format\":3,\"key\":\"000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f\"}", Pairing::Newer),
        ] {
            std::fs::write(folder.join(KEY_FILE), text).unwrap();
            assert_eq!(pairing(Some(&folder), &OWN, &[]), problem, "{text}");
            assert_eq!(std::fs::read_to_string(folder.join(KEY_FILE)).unwrap(), text);
        }
        std::fs::remove_file(folder.join(KEY_FILE)).unwrap();
        std::fs::write(folder.join(format!(".{KEY_FILE}.icloud")), b"").unwrap();
        assert_eq!(pairing(Some(&folder), &OWN, &[]), Pairing::Pending);
        assert!(!folder.join(KEY_FILE).exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Whoever can write in the folder may leave the hidden name as a link
    /// to a file elsewhere: the key is written beside it, never through it —
    /// neither when it is made nor when a fingerprint is added.
    #[test]
    fn links_in_the_folder_are_not_written_through() {
        let root = std::env::temp_dir().join(format!("kessler-wlan-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("sync");
        let elsewhere = root.join("elsewhere");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(elsewhere.join("precious"), b"keep").unwrap();
        let aside = folder.join(format!("{KEY_FILE}.tmp"));
        std::os::unix::fs::symlink(elsewhere.join("precious"), &aside).unwrap();
        let Pairing::Ready(key) = pairing(Some(&folder), &OWN, &[]) else { panic!("no key made") };
        assert_eq!(std::fs::read(elsewhere.join("precious")).unwrap(), b"keep");
        assert!(std::fs::symlink_metadata(folder.join(KEY_FILE)).unwrap().is_file());
        assert!(std::fs::symlink_metadata(&aside).is_err());
        std::os::unix::fs::symlink(elsewhere.join("precious"), &aside).unwrap();
        assert_eq!(pairing(Some(&folder), &[0xbb; 32], &[OWN]), Pairing::Ready(key));
        assert_eq!(std::fs::read(elsewhere.join("precious")).unwrap(), b"keep");
        assert!(std::fs::symlink_metadata(folder.join(KEY_FILE)).unwrap().is_file());
        assert_eq!(read_key(&folder.join(KEY_FILE)).ok().unwrap().macs, [[0xbb; 32]]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn two_keys_made_are_not_the_same() {
        let a = std::env::temp_dir().join(format!("kessler-wlan-key-a-{}", std::process::id()));
        let b = a.with_file_name(format!("kessler-wlan-key-b-{}", std::process::id()));
        for dir in [&a, &b] {
            let _ = std::fs::remove_dir_all(dir);
            std::fs::create_dir_all(dir).unwrap();
        }
        let (ka, kb) = (pairing(Some(&a), &OWN, &[]).key().unwrap(), pairing(Some(&b), &OWN, &[]).key().unwrap());
        assert_ne!(ka, kb);
        assert_ne!(ka, [0; 32]);
        for dir in [&a, &b] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// By hand, with a phone or the simulator in the same network: offers
    /// the file named in `KESSLER_WLAN_FILE` for two and a half minutes, announced, with
    /// the identity and paired phones of the settings folder
    /// `KESSLER_WLAN_HOME`, under the key in the abgleich folder
    /// `KESSLER_WLAN_FOLDER` if given, and the pairing window open (its
    /// number picked by `KESSLER_WLAN_PICK`, if given).
    /// `cargo test phone_wlan::tests::offers_for_a_while -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn offers_for_a_while() {
        let home = PathBuf::from(std::env::var("KESSLER_WLAN_HOME").expect("KESSLER_WLAN_HOME"));
        let mut wlan = Wlan::default();
        wlan.ready(&home).unwrap();
        let identity = wlan.identity().unwrap();
        println!("dieser mac: {}", identity.short());
        if let Ok(folder) = std::env::var("KESSLER_WLAN_FOLDER") {
            let (own, retired) = (identity.fingerprint, identity.retired.clone());
            wlan.set_key(pairing(Some(Path::new(&folder)), &own, &retired).key());
        }
        if let Ok(file) = std::env::var("KESSLER_WLAN_FILE") {
            let file = PathBuf::from(file);
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            let (key, stamp) = super::super::phone::mark(&file).unwrap_or_default();
            wlan.offer(vec![Offered { from: file, path: format!("wlan test/probe/{name}"), key, stamp }]).unwrap();
        }
        wlan.open_window().unwrap();
        println!("port {}", wlan.running.as_ref().unwrap().port);
        let until = Instant::now() + pair::OPEN_FOR + Duration::from_secs(30);
        let mut said = String::new();
        while Instant::now() < until {
            wlan.tend();
            if let Some(shown) = wlan.window() {
                let now = format!("{:?} {:?} {}", shown.stage, shown.closed, shown.other);
                if now != said {
                    println!("{now}");
                    said = now;
                }
                if let pair::Stage::Choosing { numbers, .. } = shown.stage {
                    if let Ok(pick) = std::env::var("KESSLER_WLAN_PICK") {
                        wlan.pick(numbers.iter().copied().find(|n| n.to_string() == pick));
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        println!("waiting: {}, phones: {}", wlan.waiting(), wlan.phones().len());
    }
}
