//! Pairing a phone without the abgleich folder (`kessler-pair/1`, see
//! `docs/sync.md`): after the pattern of Bluetooth's numeric comparison.
//! Both sides work out a six-digit number from what passed between them and
//! this machine's certificate; whoever stands between them makes the numbers
//! differ, and the commitment sent first keeps him from trying until they
//! match. The person picks the phone's number out of three shown here; only
//! then does this side confirm, and only when the phone says `done` is the
//! phone's secret kept.
//!
//! The window for it is opened by hand, lasts two minutes, takes one phone
//! at a time and closes after three attempts that came to nothing.

use std::io::{Read, Write};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use rand::Rng;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use super::identity::Fingerprint;
use super::{hex, unhex, Key, Shelf};

/// How long the window stays open.
pub const OPEN_FOR: Duration = Duration::from_secs(120);

/// How many attempts may come to nothing before the window closes.
pub const TRIES: u8 = 3;

/// How long each of the phone's steps may take, but the last.
const STEP_WITHIN: Duration = Duration::from_secs(30);

/// The longest line either way, its newline included.
const LONGEST_LINE: usize = 1024;

/// The bytes of a word, closed by a zero byte, set before each sum so no sum
/// can stand in for another.
fn label(word: &str) -> Vec<u8> {
    let mut bytes = format!("kessler-pair/1 {word}").into_bytes();
    bytes.push(0);
    bytes
}

/// `C = SHA-256("…commit"\0 ‖ pkM ‖ pkP ‖ nM)`: this side binds itself to its
/// nonce before it sees the phone's.
pub fn commitment(mac_key: &[u8; 32], phone_key: &[u8; 32], mac_nonce: &[u8; 16]) -> [u8; 32] {
    let mut sum = Sha256::new();
    sum.update(label("commit"));
    sum.update(mac_key);
    sum.update(phone_key);
    sum.update(mac_nonce);
    sum.finalize().into()
}

/// `V = pkP ‖ pkM ‖ nP ‖ nM ‖ fp`, 128 bytes: what passed, and this
/// machine's certificate.
pub fn view(phone_key: &[u8; 32], mac_key: &[u8; 32], phone_nonce: &[u8; 16], mac_nonce: &[u8; 16], fingerprint: &Fingerprint) -> [u8; 128] {
    let mut view = [0u8; 128];
    view[..32].copy_from_slice(phone_key);
    view[32..64].copy_from_slice(mac_key);
    view[64..80].copy_from_slice(phone_nonce);
    view[80..96].copy_from_slice(mac_nonce);
    view[96..].copy_from_slice(fingerprint);
    view
}

/// The six digits both sides show: the first four bytes of
/// `SHA-256("…sas"\0 ‖ V)`, big-endian, mod 1 000 000.
pub fn number(view: &[u8; 128]) -> u32 {
    let mut sum = Sha256::new();
    sum.update(label("sas"));
    sum.update(view);
    let sum = sum.finalize();
    u32::from_be_bytes([sum[0], sum[1], sum[2], sum[3]]) % 1_000_000
}

/// `425168` → `425 168`, two groups to read across.
pub fn spaced(number: u32) -> String {
    format!("{:03} {:03}", number / 1000, number % 1000)
}

/// The two confirmation keys and the secret the phone signs with here from
/// now on.
pub struct Keys {
    pub phone: [u8; 32],
    pub mac: [u8; 32],
    pub secret: Key,
}

/// `kP ‖ kM ‖ S = HKDF-SHA256(salt empty, Z, "…keys"\0 ‖ V, 96)`. A shared
/// secret of all zeros — a key of small order — gives none.
pub fn keys(shared: &[u8; 32], view: &[u8; 128]) -> Option<Keys> {
    if bool::from(shared.ct_eq(&[0u8; 32])) {
        return None;
    }
    let mut info = label("keys");
    info.extend_from_slice(view);
    let mut out = [0u8; 96];
    Hkdf::<Sha256>::new(Some(&[]), shared).expand(&info, &mut out).ok()?;
    let part = |at: usize| <[u8; 32]>::try_from(&out[at..at + 32]).unwrap_or_default();
    Some(Keys { phone: part(0), mac: part(32), secret: part(64) })
}

/// `HMAC-SHA256(k, "…phone" or "…mac"\0 ‖ V ‖ name)`.
pub fn confirmation(key: &[u8; 32], by: &str, view: &[u8; 128], name: &str) -> [u8; 32] {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(&label(by));
    mac.update(view);
    mac.update(name.as_bytes());
    mac.finalize().into_bytes().into()
}

/// Whether a phone's name is one taken: composed (NFC), trimmed, 1 to 32
/// characters and at most 64 bytes, without control or invisible formatting
/// characters. Taken as it came, never altered — the confirmation is over
/// its bytes.
pub fn name_ok(name: &str) -> bool {
    let length = name.graphemes(true).count();
    (1..=32).contains(&length)
        && name.len() <= 64
        && name.trim() == name
        && name.nfc().eq(name.chars())
        && !name.chars().any(|c| c.is_control() || invisible(c))
}

/// Formatting characters that change how a name reads without showing:
/// direction marks and overrides, joiners, the soft hyphen.
fn invisible(c: char) -> bool {
    matches!(c as u32, 0xad | 0x61c | 0x180e | 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x2064 | 0x2066..=0x2069 | 0xfeff)
}

/// The three numbers shown: this side's and two drawn evenly at random,
/// unlike each other and it already in their first three digits; in random
/// order.
pub fn choices(own: u32, rng: &mut impl Rng) -> [u32; 3] {
    let mut numbers = vec![own];
    while numbers.len() < 3 {
        let drawn = rng.gen_range(0..1_000_000);
        if numbers.iter().all(|n| n / 1000 != drawn / 1000) {
            numbers.push(drawn);
        }
    }
    let at = rng.gen_range(0..3);
    numbers.swap(0, at);
    if rng.gen_bool(0.5) {
        numbers.swap(1, 2);
    }
    [numbers[0], numbers[1], numbers[2]]
}

/// An X25519 secret for one attempt.
pub(super) enum Secret {
    Once(x25519_dalek::EphemeralSecret),
    /// For the agreed test values.
    #[cfg(test)]
    Fixed(x25519_dalek::StaticSecret),
}

impl Secret {
    fn public(&self) -> [u8; 32] {
        match self {
            Secret::Once(s) => x25519_dalek::PublicKey::from(s).to_bytes(),
            #[cfg(test)]
            Secret::Fixed(s) => x25519_dalek::PublicKey::from(s).to_bytes(),
        }
    }

    /// `Z`, unless it is all zeros.
    fn agree(self, theirs: &[u8; 32]) -> Option<[u8; 32]> {
        let theirs = x25519_dalek::PublicKey::from(*theirs);
        let shared = match self {
            Secret::Once(s) => s.diffie_hellman(&theirs),
            #[cfg(test)]
            Secret::Fixed(s) => s.diffie_hellman(&theirs),
        };
        shared.was_contributory().then(|| shared.to_bytes())
    }
}

/// A new key and nonce for each attempt.
pub(super) struct Fresh {
    pub secret: Secret,
    pub nonce: [u8; 16],
}

impl Fresh {
    pub fn new() -> Fresh {
        let mut nonce = [0u8; 16];
        rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut nonce);
        Fresh { secret: Secret::Once(x25519_dalek::EphemeralSecret::random_from_rng(rand::rngs::OsRng)), nonce }
    }
}

/// Where an attempt stands, for the window to show.
#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    /// Open, nobody yet.
    Open,
    /// Which of these does the phone show?
    Choosing { name: String, numbers: [u32; 3] },
    /// Another number or „keine passt" was picked.
    Wrong,
    /// The right one: the phone is to say yes.
    Accepted { name: String },
    /// The phone said no, or went.
    PhoneStopped,
    /// Something did not add up.
    Broken,
    Paired { name: String },
}

/// Why the window closed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Closed {
    Tries,
    TimeUp,
    Paired,
    ByHand,
}

pub struct Window {
    opened: Instant,
    failures: u8,
    /// An attempt under way.
    busy: bool,
    /// A second device asked while one was under way.
    pub other: bool,
    pub stage: Stage,
    pub closed: Option<Closed>,
    /// The number picked (`None`: „keine passt"), for the attempt to take.
    picked: Option<Option<u32>>,
}

impl Window {
    pub fn new() -> Window {
        Window { opened: Instant::now(), failures: 0, busy: false, other: false, stage: Stage::Open, closed: None, picked: None }
    }

    /// Whether a phone may pair now.
    pub fn open(&self) -> bool {
        self.closed.is_none() && self.opened.elapsed() < OPEN_FOR
    }

    /// How long it stays open.
    pub fn left(&self) -> Duration {
        if self.closed.is_some() {
            return Duration::ZERO;
        }
        OPEN_FOR.saturating_sub(self.opened.elapsed())
    }

    fn until(&self) -> Instant {
        self.opened + OPEN_FOR
    }

    /// Closed when its time is up.
    pub fn tend(&mut self) {
        if self.closed.is_none() && self.opened.elapsed() >= OPEN_FOR {
            self.closed = Some(Closed::TimeUp);
        }
    }

    /// The person's pick, while a choice is shown.
    pub fn pick(&mut self, number: Option<u32>) {
        if matches!(self.stage, Stage::Choosing { .. }) && self.picked.is_none() {
            self.picked = Some(number);
        }
    }

    fn failed(&mut self, stage: Stage) {
        self.stage = stage;
        self.failures += 1;
        if self.failures >= TRIES && self.closed.is_none() {
            self.closed = Some(Closed::Tries);
        }
    }
}

fn lock(shelf: &Mutex<Shelf>) -> std::sync::MutexGuard<'_, Shelf> {
    shelf.lock().unwrap_or_else(|e| e.into_inner())
}

/// How an attempt ended.
enum Outcome {
    /// Nothing came, or not `hello`: no attempt, not counted.
    NoHello,
    Failed(Stage),
    Paired { name: String, secret: Key },
}

/// `GET /pair`, answered: `403` without an open window, `409` while another
/// phone pairs, else `200` and the lines of the pairing.
pub(super) fn answer<S: Read + Write>(stream: &mut S, shelf: &Mutex<Shelf>, leftover: Vec<u8>, fresh: impl FnOnce() -> Fresh) {
    let (until, fingerprint) = {
        let mut s = lock(shelf);
        let fingerprint = s.fingerprint;
        match (s.window.as_mut(), fingerprint) {
            (Some(window), Some(fingerprint)) if window.open() => {
                if window.busy {
                    window.other = true;
                    drop(s);
                    let _ = stream.write_all(b"HTTP/1.0 409 Conflict\r\nContent-Length: 0\r\n\r\n");
                    return;
                }
                window.busy = true;
                (window.until(), fingerprint)
            }
            _ => {
                drop(s);
                let _ = stream.write_all(b"HTTP/1.0 403 Forbidden\r\nContent-Length: 0\r\n\r\n");
                return;
            }
        }
    };
    let outcome = if stream.write_all(b"HTTP/1.0 200 OK\r\n\r\n").and_then(|_| stream.flush()).is_ok() {
        let mut lines = Lines { stream, buffer: leftover };
        let outcome = converse(&mut lines, shelf, until, &fingerprint, fresh);
        if matches!(outcome, Outcome::Failed(_)) {
            lines.send("{\"step\":\"abort\"}");
        }
        outcome
    } else {
        Outcome::NoHello
    };
    let mut s = lock(shelf);
    let mut paired = None;
    if let Some(window) = s.window.as_mut() {
        window.busy = false;
        window.picked = None;
        match outcome {
            Outcome::NoHello => {
                if matches!(window.stage, Stage::Choosing { .. } | Stage::Accepted { .. }) {
                    window.stage = Stage::Open;
                }
            }
            Outcome::Failed(stage) => window.failed(stage),
            Outcome::Paired { name, secret } => {
                window.stage = Stage::Paired { name: name.clone() };
                window.closed = Some(Closed::Paired);
                paired = Some((name, secret));
            }
        }
    }
    if let Some((name, secret)) = paired {
        s.phones.push(super::phones::Phone { name, since: super::phones::today(), secret });
        s.save_phones();
    }
}

/// The lines of one attempt, from `hello` to `done`.
fn converse<S: Read + Write>(lines: &mut Lines<'_, S>, shelf: &Mutex<Shelf>, until: Instant, fingerprint: &Fingerprint, fresh: impl FnOnce() -> Fresh) -> Outcome {
    let step = || until.min(Instant::now() + STEP_WITHIN);
    let Heard::Line(hello) = lines.next(step()) else { return Outcome::NoHello };
    if hello.text("step") != Some("hello") {
        return Outcome::NoHello;
    }
    let Some(phone_key) = bytes::<32>(&hello, "pk") else { return Outcome::Failed(Stage::Broken) };
    let Fresh { secret, nonce: mac_nonce } = fresh();
    let mac_key = secret.public();
    let commit = commitment(&mac_key, &phone_key, &mac_nonce);
    if !lines.send(&format!("{{\"step\":\"commit\",\"pk\":\"{}\",\"commit\":\"{}\"}}", hex(&mac_key), hex(&commit))) {
        return Outcome::Failed(Stage::PhoneStopped);
    }
    let said = match lines.expect("nonce", step()) {
        Ok(said) => said,
        Err(stage) => return Outcome::Failed(stage),
    };
    let Some(phone_nonce) = bytes::<16>(&said, "nonce") else { return Outcome::Failed(Stage::Broken) };
    if !lines.send(&format!("{{\"step\":\"nonce\",\"nonce\":\"{}\"}}", hex(&mac_nonce))) {
        return Outcome::Failed(Stage::PhoneStopped);
    }
    let view = view(&phone_key, &mac_key, &phone_nonce, &mac_nonce, fingerprint);
    let Some(keys) = secret.agree(&phone_key).and_then(|shared| keys(&shared, &view)) else { return Outcome::Failed(Stage::Broken) };
    let said = match lines.expect("confirm", step()) {
        Ok(said) => said,
        Err(stage) => return Outcome::Failed(stage),
    };
    let name = said.text("name").unwrap_or_default().to_string();
    let theirs = bytes::<32>(&said, "mac").unwrap_or_default();
    let proven = confirmation(&keys.phone, "phone", &view, &name).ct_eq(&theirs);
    if !bool::from(proven) || !name_ok(&name) {
        return Outcome::Failed(Stage::Broken);
    }

    let own = number(&view);
    let numbers = choices(own, &mut rand::rngs::OsRng);
    if let Some(window) = lock(shelf).window.as_mut() {
        window.stage = Stage::Choosing { name: name.clone(), numbers };
        window.picked = None;
    }
    let picked = loop {
        {
            let mut s = lock(shelf);
            let Some(window) = s.window.as_mut() else { return Outcome::Failed(Stage::Broken) };
            window.tend();
            if window.closed.is_some() {
                return Outcome::Failed(Stage::Broken);
            }
            if let Some(picked) = window.picked.take() {
                break picked;
            }
        }
        match lines.next(Instant::now() + Duration::from_millis(150)) {
            Heard::Nothing => {}
            Heard::Line(_) | Heard::Gone => return Outcome::Failed(Stage::PhoneStopped),
        }
    };
    if picked != Some(own) {
        return Outcome::Failed(Stage::Wrong);
    }
    let theirs = confirmation(&keys.mac, "mac", &view, &name);
    if !lines.send(&format!("{{\"step\":\"confirm\",\"mac\":\"{}\"}}", hex(&theirs))) {
        return Outcome::Failed(Stage::PhoneStopped);
    }
    if let Some(window) = lock(shelf).window.as_mut() {
        window.stage = Stage::Accepted { name: name.clone() };
    }
    match lines.expect("done", until) {
        Ok(_) => Outcome::Paired { name, secret: keys.secret },
        Err(stage) => Outcome::Failed(stage),
    }
}

/// A field of hex, as exactly so many bytes.
fn bytes<const N: usize>(said: &crate::json::Json, field: &str) -> Option<[u8; N]> {
    said.text(field).and_then(unhex).and_then(|b| <[u8; N]>::try_from(b).ok())
}

enum Heard {
    Line(crate::json::Json),
    /// Nothing whole by then.
    Nothing,
    /// Closed, broken, too long, or not JSON.
    Gone,
}

/// Lines of JSON on the connection, each closed by `\n`.
struct Lines<'a, S> {
    stream: &'a mut S,
    buffer: Vec<u8>,
}

impl<S: Read + Write> Lines<'_, S> {
    /// The next line, if one comes whole by `until`. The stream's own reads
    /// time out often (see `answer` in the server), so the clock is looked at.
    fn next(&mut self, until: Instant) -> Heard {
        let mut chunk = [0u8; 1024];
        loop {
            if let Some(end) = self.buffer.iter().position(|&b| b == b'\n') {
                if end + 1 > LONGEST_LINE {
                    return Heard::Gone;
                }
                let line: Vec<u8> = self.buffer.drain(..=end).collect();
                let text = String::from_utf8_lossy(&line[..end]).into_owned();
                return crate::json::Json::parse(&text).map_or(Heard::Gone, Heard::Line);
            }
            if self.buffer.len() >= LONGEST_LINE {
                return Heard::Gone;
            }
            if Instant::now() >= until {
                return Heard::Nothing;
            }
            match self.stream.read(&mut chunk) {
                Ok(0) => return Heard::Gone,
                Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => {}
                Err(_) => return Heard::Gone,
            }
        }
    }

    /// The next line, which must be this step; the phone stopping, going or
    /// saying anything else ends the attempt.
    fn expect(&mut self, step: &str, until: Instant) -> Result<crate::json::Json, Stage> {
        match self.next(until) {
            Heard::Line(said) if said.text("step") == Some(step) => Ok(said),
            Heard::Line(said) if said.text("step") == Some("abort") => Err(Stage::PhoneStopped),
            Heard::Line(_) => Err(Stage::Broken),
            Heard::Gone => Err(Stage::PhoneStopped),
            Heard::Nothing => Err(Stage::Broken),
        }
    }

    fn send(&mut self, line: &str) -> bool {
        self.stream.write_all(line.as_bytes()).and_then(|_| self.stream.write_all(b"\n")).and_then(|_| self.stream.flush()).is_ok()
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn fixed(from: u8) -> [u8; 32] {
        std::array::from_fn(|i| from + i as u8)
    }

    fn nonce(from: u8) -> [u8; 16] {
        std::array::from_fn(|i| from + i as u8)
    }

    pub fn public(secret: &[u8; 32]) -> [u8; 32] {
        x25519_dalek::PublicKey::from(&x25519_dalek::StaticSecret::from(*secret)).to_bytes()
    }

    /// This side's fresh secrets of the agreed values.
    pub fn agreed_fresh() -> Fresh {
        Fresh { secret: Secret::Fixed(x25519_dalek::StaticSecret::from(fixed(0x20))), nonce: nonce(0x50) }
    }

    /// The values the phone is checked against too (`docs/sync.md`).
    #[test]
    fn the_sums_are_those_both_sides_agree_on() {
        let fp = super::super::identity::tests::agreed(0).fingerprint;
        let (phone_secret, phone_nonce, mac_nonce) = (fixed(0x00), nonce(0x40), nonce(0x50));
        let phone_key = public(&phone_secret);
        let mac = agreed_fresh();
        let mac_key = mac.secret.public();
        assert_eq!(hex(&phone_key), "8f40c5adb68f25624ae5b214ea767a6ec94d829d3d7b5e1ad1ba6f3e2138285f");
        assert_eq!(hex(&mac_key), "358072d6365880d1aeea329adf9121383851ed21a28e3b75e965d0d2cd166254");
        assert_eq!(hex(&commitment(&mac_key, &phone_key, &mac_nonce)), "7296f576d8d336f37ed704938d661ea817eda0ca94b2fd187fbb60ad766ce162");
        let shared = mac.secret.agree(&phone_key).unwrap();
        assert_eq!(hex(&shared), "9663aa1da97e848a914a436d04163dfbb89178f107f1b5b77ed3854203382854");
        let v = view(&phone_key, &mac_key, &phone_nonce, &mac_nonce, &fp);
        assert_eq!(number(&v), 425168);
        assert_eq!(spaced(number(&v)), "425 168");
        let other = super::super::identity::tests::agreed(1).fingerprint;
        assert_eq!(number(&view(&phone_key, &mac_key, &phone_nonce, &mac_nonce, &other)), 751709, "another certificate, another number");
        let keys = keys(&shared, &v).unwrap();
        assert_eq!(hex(&keys.phone), "29ed75df0bf37f0fdecb7430dea8e88324cd29fc63837ac381796d357ed2ea2a");
        assert_eq!(hex(&keys.mac), "6e096e619f48049e0d26e2d87b2e3a759030ea392f0805958cd42ab9da445671");
        assert_eq!(hex(&keys.secret), "915ba40c765ddd418c8297a6558be434c6ee70399932446ad1d439af34a43ffe");
        assert_eq!(hex(&confirmation(&keys.phone, "phone", &v, "iphone")), "f33b61c924fc601c329fa7d8151e3289bf92aa52c4a0cff8a0c6a3b5111b4532");
        assert_eq!(hex(&confirmation(&keys.mac, "mac", &v, "iphone")), "7bb54493c7736663468c6fd14afb3fee3ad3f62a6af8fe1987d0a5f2dfd6204e");
        assert_eq!(hex(&confirmation(&keys.phone, "phone", &v, "küche")), "b616e28454295c4dbbb69ee93493de3798fee6d447e8a1469cc87916fbd75e4c");
        assert_eq!(spaced(93417), "093 417");
    }

    /// A key of small order gives a shared secret of all zeros: refused.
    #[test]
    fn a_shared_secret_of_zeros_ends_it() {
        assert!(Fresh::new().secret.agree(&[0u8; 32]).is_none());
        let mut one = [0u8; 32];
        one[0] = 1;
        assert!(Fresh::new().secret.agree(&one).is_none());
        assert!(keys(&[0u8; 32], &[7u8; 128]).is_none());
        assert!(keys(&[1u8; 32], &[7u8; 128]).is_some());
    }

    #[test]
    fn names_are_checked_not_changed() {
        for good in ["iphone", "küche", "Anna’s iPhone", "電話", &"a".repeat(32), &"ü".repeat(32)] {
            assert!(name_ok(good), "{good}");
        }
        let decomposed = "ku\u{308}che";
        for bad in ["", " iphone", "iphone ", "a\nb", "a\u{202e}b", &"a".repeat(33), &"電".repeat(22), decomposed] {
            assert!(!name_ok(bad), "{bad:?}");
        }
    }

    #[test]
    fn the_numbers_shown_differ_early_and_hold_the_right_one() {
        let mut rng = rand::thread_rng();
        let mut places = [0; 3];
        for _ in 0..3000 {
            let numbers = choices(425168, &mut rng);
            let at = numbers.iter().position(|&n| n == 425168).unwrap();
            places[at] += 1;
            for a in 0..3 {
                assert!(numbers[a] < 1_000_000);
                for b in a + 1..3 {
                    assert_ne!(numbers[a] / 1000, numbers[b] / 1000);
                }
            }
        }
        assert!(places.iter().all(|&n| n > 800), "the right one anywhere: {places:?}");
    }

    #[test]
    fn three_failures_close_the_window_and_time_does_too() {
        let mut window = Window::new();
        assert!(window.open());
        window.failed(Stage::Wrong);
        window.failed(Stage::PhoneStopped);
        assert!(window.open());
        window.failed(Stage::Broken);
        assert_eq!(window.closed, Some(Closed::Tries));
        assert!(!window.open());
        let mut late = Window::new();
        late.opened -= OPEN_FOR;
        assert!(!late.open());
        late.tend();
        assert_eq!(late.closed, Some(Closed::TimeUp));
    }
}
