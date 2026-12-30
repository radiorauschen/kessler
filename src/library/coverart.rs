//! Looking a cover up on the open databases.
//!
//! Three sources, none of which wants a key:
//!
//! * the **Cover Art Archive**, reached through MusicBrainz. Community scans,
//!   often large, occasionally the wrong pressing.
//! * **Deezer**, which hands back a thousand pixels square as a matter of
//!   course and knows most of what was ever released.
//! * the **iTunes search**, as a fallback. Always there, always square, never
//!   bigger than what the store shows.
//!
//! * **Last.fm**, when the program has a key for it (it does, once it
//!   scrobbles): its album pictures are the ones its listeners settled on,
//!   and it knows the small releases the shops never carried. Only its
//!   *artist* pictures are the grey placeholder star; album covers are real.
//!
//! All three are asked politely: one request each, a real user agent, a short
//! timeout, and nothing cached beyond what the caller does with the answer.
//! None is asked at all unless somebody clicks.
//!
//! The network goes through `curl`, as it does for Last.fm and for the same
//! reason: this build cannot take on an HTTP crate, and curl is on every
//! machine this program runs on.

use std::process::Stdio;

use crate::error::{KesslerError, Result};
use crate::json::Json;

/// What every request says it is.
///
/// MusicBrainz and Wikimedia ask clients to name themselves, with a version
/// and a way to reach whoever makes them; a generic agent, or one without a
/// contact, is what gets turned away (Wikimedia answers 403). The contact
/// given is the project's public page, never anybody's private address.
/// `KESSLER_COVERART_AGENT` replaces the lot for anyone who wants to
/// identify themselves otherwise.
pub(crate) fn agent() -> String {
    std::env::var("KESSLER_COVERART_AGENT").unwrap_or_else(|_| {
        concat!("kessler/", env!("CARGO_PKG_VERSION"), " ( https://github.com/radiorauschen/kessler )").to_string()
    })
}

/// Long enough for a slow archive, short enough that a hung request does not
/// sit in front of the person for a minute.
pub(crate) const TIMEOUT_SECS: u32 = 20;

/// How many suggestions are worth showing. More than this and the choice stops
/// being a choice.
pub const MOST_OFFERED: usize = 8;

/// One suggestion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Where it came from, as the interface says it: "archiv", "deezer" or
    /// "itunes".
    pub source: &'static str,
    pub artist: String,
    pub album: String,
    pub year: Option<i32>,
    /// A small version, for showing.
    pub thumb: String,
    /// The one actually written into the files.
    pub full: String,
}

fn itunes_endpoint() -> String {
    std::env::var("KESSLER_ITUNES_ENDPOINT")
        .unwrap_or_else(|_| "https://itunes.apple.com/search".to_string())
}

pub(crate) fn musicbrainz_endpoint() -> String {
    std::env::var("KESSLER_MUSICBRAINZ_ENDPOINT")
        .unwrap_or_else(|_| "https://musicbrainz.org/ws/2/release-group".to_string())
}

fn deezer_endpoint() -> String {
    std::env::var("KESSLER_DEEZER_ENDPOINT")
        .unwrap_or_else(|_| "https://api.deezer.com/search/album".to_string())
}

fn coverart_endpoint() -> String {
    std::env::var("KESSLER_COVERART_ENDPOINT")
        .unwrap_or_else(|_| "https://coverartarchive.org/release-group".to_string())
}

/// Percent-encode one value for a query string.
///
/// Same rule as the Last.fm form encoder, and written out here rather than
/// borrowed so that the two are free to differ if a service ever demands it.
pub(crate) fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Fetch a URL and hand back whatever came down.
///
/// `--fail-with-body` so that a 404 — which is what the archive says when a
/// release has no picture — arrives as an error rather than as an HTML page
/// that would go into a file as if it were a JPEG.
pub fn fetch(url: &str) -> Result<Vec<u8>> {
    fetch_waiting(url, &BUSY_WAITS)
}

/// The same, asking a busy service again after each of these waits, in
/// seconds.
pub(crate) fn fetch_waiting(url: &str, waits: &[u64]) -> Result<Vec<u8>> {
    for &wait in waits {
        match fetch_once(url) {
            Err(Fetched::Busy(why)) => {
                if !wait_out(url, &why, wait) {
                    return Err(Fetched::Busy(why).into_error(url));
                }
            }
            done => return done.map_err(|e| e.into_error(url)),
        }
    }
    fetch_once(url).map_err(|e| e.into_error(url))
}

/// The longest a busy service's own word on when to ask again is waited
/// for, in seconds, before the answer is that it is busy.
const LONGEST_WAIT: u64 = 60;

/// After a service turned a question away as busy: whether to ask again,
/// after `wait` seconds or as long as it said, whichever is longer. A
/// service asked in turns is asked more slowly for a while besides, by every
/// part of the program — questions asked at the full pace into a service
/// already turning them away only add to what it turns away.
fn wait_out(url: &str, why: &Busy, wait: u64) -> bool {
    let wait = why.after.map_or(wait, |after| after.max(wait));
    if wait > LONGEST_WAIT {
        return false;
    }
    let pause = std::time::Duration::from_secs(wait);
    match turns_for(url) {
        Some(turns) => turns.ease(pause),
        None => std::thread::sleep(pause),
    }
    true
}

/// What a busy service said of itself: who turned the question away and
/// when to ask again, where it said.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Busy {
    /// 429: too many questions from here, not the service full.
    too_many: bool,
    /// Its `X-RateLimit-Who`, as MusicBrainz names the limit it applied:
    /// „global" or „search-shed" where it is full for everyone.
    who: String,
    /// Its `Retry-After`, in seconds.
    after: Option<u64>,
}

impl Busy {
    /// Whether the service says it is full for everyone, not only for this
    /// machine.
    fn for_everyone(&self) -> bool {
        matches!(self.who.as_str(), "global" | "search-shed")
    }
}

/// What curl writes after an answer, to stderr, for [`busy_in`] to read:
/// the headers a busy service names itself and its wait in.
const BUSY_HEADS: &str = "%{stderr}\nkessler-who: %header{x-ratelimit-who}\nkessler-after: %header{retry-after}\n";

/// A busy answer's [`Busy`], out of what curl wrote to stderr. A curl too
/// old to know `%header{…}` writes the words themselves, which read as
/// nothing.
fn busy_in(said: &str, too_many: bool) -> Busy {
    let field = |name: &str| {
        said.lines()
            .filter_map(|line| line.strip_prefix(name))
            .map(str::trim)
            .next_back()
            .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
            .map(str::to_ascii_lowercase)
    };
    Busy {
        too_many,
        who: field("kessler-who:").unwrap_or_default(),
        after: field("kessler-after:").and_then(|v| v.parse().ok()),
    }
}

/// The most a search's answer or a picture may weigh: a large cover or a
/// podcast's picture is a few megabytes, so this leaves room enough, while a
/// server sending without end cannot fill the memory.
const MOST_BYTES: u64 = 40_000_000;

/// How long to wait before asking a busy service again, in seconds.
const BUSY_WAITS: [u64; 2] = [2, 5];

/// Why a fetch came back with nothing.
enum Fetched {
    /// The service said it is busy: 503 or 429.
    Busy(Busy),
    /// It did not answer in time.
    Slow,
    /// The name of the host could not be found: no network.
    Offline,
    /// It answered, but with an error of its own: it turned the question
    /// away (403) or had nothing under the address (404), or failed in
    /// itself.
    Refused,
    /// The connection broke some other way.
    Unreachable,
    /// curl itself could not be started.
    Said(String),
}

impl Fetched {
    /// As the window says it: which service, and what, in words.
    fn into_error(self, url: &str) -> KesslerError {
        let host = host_of(url);
        KesslerError::Metadata(match self {
            Self::Busy(why) if why.for_everyone() => tr!("{} ist gerade für alle überlastet, nicht nur hier — später noch einmal", host),
            Self::Busy(why) if why.too_many => tr!("{} bekommt gerade zu viele fragen von diesem anschluss — später noch einmal", host),
            Self::Busy(_) => tr!("{} ist gerade überlastet — später noch einmal", host),
            Self::Slow => tr!("{} antwortet nicht", host),
            Self::Offline => tr!("kein netz — {} ist nicht zu erreichen", host),
            Self::Refused => tr!("{} gibt gerade keine auskunft", host),
            Self::Unreachable => tr!("{} ist gerade nicht zu erreichen", host),
            Self::Said(said) => said,
        })
    }
}

/// A service asked in turns, however many threads ask: each question gets
/// the next free moment, `apart` from the one before.
pub(crate) struct Turns {
    /// The next free moment, and until when the service is asked more
    /// slowly ([`Turns::ease`]).
    next: std::sync::Mutex<(Option<std::time::Instant>, Option<std::time::Instant>)>,
    apart: std::time::Duration,
}

/// How much further apart a service is asked after it turned a question
/// away as busy, and for how long after.
const EASED_BY: u32 = 3;
const EASED_FOR: std::time::Duration = std::time::Duration::from_secs(300);

impl Turns {
    pub(crate) const fn new(apart: u64) -> Turns {
        Turns { next: std::sync::Mutex::new((None, None)), apart: std::time::Duration::from_millis(apart) }
    }

    pub(crate) fn wait(&self) {
        let now = std::time::Instant::now();
        let mine = {
            let mut held = self.next.lock().unwrap_or_else(|e| e.into_inner());
            let (next, eased) = &mut *held;
            let mine = next.map_or(now, |n| n.max(now));
            let apart = if eased.is_some_and(|until| mine < until) { self.apart * EASED_BY } else { self.apart };
            *next = Some(mine + apart);
            mine
        };
        std::thread::sleep(mine.saturating_duration_since(now));
    }

    /// The service turned a question away as busy: no question before
    /// `pause` from now, and for a while after, each further apart.
    fn ease(&self, pause: std::time::Duration) {
        let now = std::time::Instant::now();
        let mut held = self.next.lock().unwrap_or_else(|e| e.into_inner());
        let (next, eased) = &mut *held;
        *next = Some(next.map_or(now + pause, |n| n.max(now + pause)));
        *eased = Some(now + pause + EASED_FOR);
    }
}

/// MusicBrainz asks for one request a second from each client — from the
/// whole program, not from each part of it: artists, years, genres and
/// covers are all asked through here, so every question to it, a repeated
/// one included, waits for this one turn.
static MUSICBRAINZ: Turns = Turns::new(1100);

/// The host of an address, without a leading „www.".
fn host_of(url: &str) -> &str {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    host.trim_start_matches("www.")
}

/// Apple's search answers some twenty questions a minute from one address
/// and then turns every question away for a while: asked in turns three
/// seconds apart, the podcast search, the covers and the radio's song
/// pictures together stay under that. Its pictures, on another host, are
/// not counted.
static ITUNES: Turns = Turns::new(3000);

/// LRCLIB names no number, but is run by volunteers; a list run through
/// with the arrow keys asks for every song's words, and those questions go
/// one after the other rather than all at once.
static LRCLIB: Turns = Turns::new(300);

/// Last.fm asks for no more than five calls a second, averaged over five
/// minutes: the artists' words, the covers and the scrobbles all wait for
/// this turn.
static LASTFM: Turns = Turns::new(250);

/// Whether an address is on `host` or one of its own subdomains.
fn on_host(url: &str, host: &str) -> bool {
    let at = host_of(url).to_ascii_lowercase();
    at == host || at.strip_suffix(host).is_some_and(|sub| sub.ends_with('.'))
}

/// The turn a question to `url` waits for, where its service sets a pace.
fn turns_for(url: &str) -> Option<&'static Turns> {
    if on_host(url, "musicbrainz.org") {
        Some(&MUSICBRAINZ)
    } else if on_host(url, "itunes.apple.com") {
        Some(&ITUNES)
    } else if on_host(url, "lrclib.net") {
        Some(&LRCLIB)
    } else if on_host(url, "ws.audioscrobbler.com") {
        Some(&LASTFM)
    } else {
        None
    }
}

/// Wait for the turn of `url`'s service, where it sets a pace — for
/// whatever asks it otherwise than through [`fetch`].
pub(crate) fn wait_for_turn(url: &str) {
    if let Some(turns) = turns_for(url) {
        turns.wait();
    }
}

fn fetch_once(url: &str) -> std::result::Result<Vec<u8>, Fetched> {
    wait_for_turn(url);
    fetch_now(url)
}

/// Asked at once, the turn waited for already.
fn fetch_now(url: &str) -> std::result::Result<Vec<u8>, Fetched> {
    let mut command = crate::net::curl();
    command.args([
        "--silent",
        "--show-error",
        "--fail-with-body",
        "--location",
        "--max-time",
        &TIMEOUT_SECS.to_string(),
        "--max-filesize",
        &MOST_BYTES.to_string(),
        "--user-agent",
        &agent(),
        "--write-out",
        BUSY_HEADS,
    ]);
    if url.starts_with("https://") {
        command.args(["--proto-redir", "=https"]);
    }
    let output = crate::net::address(&mut command, url)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| Fetched::Said(tr!("curl lässt sich nicht starten: {}", e)))?;

    if !output.status.success() {
        let all = String::from_utf8_lossy(&output.stderr);
        let said: String = all.lines().filter(|l| !l.starts_with("kessler-")).collect::<Vec<_>>().join("\n");
        let said = said.trim();
        return Err(match output.status.code() {
            Some(6) => Fetched::Offline,
            Some(7 | 28) => Fetched::Slow,
            Some(22) if said.contains(" 503") || said.contains(" 429") => Fetched::Busy(busy_in(&all, said.contains(" 429"))),
            Some(22) => Fetched::Refused,
            _ if said.is_empty() => Fetched::Slow,
            _ => Fetched::Unreachable,
        });
    }
    Ok(output.stdout)
}

/// [`fetch_text`], by one who has waited for the service's turn already
/// ([`wait_for_turn`]).
pub(crate) fn fetch_text_in_turn(url: &str) -> Result<String> {
    match fetch_now(url) {
        Err(Fetched::Busy(why)) => {
            if !wait_out(url, &why, BUSY_WAITS[0]) {
                return Err(Fetched::Busy(why).into_error(url));
            }
            fetch_text(url)
        }
        done => done.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).map_err(|e| e.into_error(url)),
    }
}

pub(crate) fn fetch_text(url: &str) -> Result<String> {
    Ok(String::from_utf8_lossy(&fetch(url)?).into_owned())
}

/// Ask every source and put what they say in one list.
///
/// A source that is down, blocked or simply has nothing contributes nothing;
/// it does not take the others with it. Only if all of them fail does this
/// fail, because then the person is owed a reason.
///
/// Deliberately *not* Last.fm: its album images have been the same grey star
/// placeholder for years, so a list of them would be a list of the same blank
/// square three times over.
pub fn search(artist: &str, album: &str, lastfm_key: Option<&str>) -> Result<Vec<Candidate>> {
    let mut found = Vec::new();
    let mut trouble: Option<String> = None;

    if let Some(key) = lastfm_key.filter(|k| !k.is_empty()) {
        match from_lastfm(artist, album, key) {
            Ok(mut list) => found.append(&mut list),
            Err(e) => trouble = Some(e.to_string()),
        }
    }
    for asked in [from_archive, from_deezer, from_itunes] {
        match asked(artist, album) {
            Ok(mut list) => found.append(&mut list),
            Err(e) => {
                if trouble.is_none() {
                    trouble = Some(e.to_string());
                }
            }
        }
    }

    if found.is_empty() {
        if let Some(e) = trouble {
            return Err(KesslerError::Metadata(e));
        }
    }
    found.truncate(MOST_OFFERED);
    Ok(found)
}

/// MusicBrainz names the record; the Cover Art Archive has the picture.
///
/// The search is on the release *group* rather than a release: a person
/// looking for the cover of Geogaddi means the record, not the Japanese CD
/// pressing of it, and the archive keeps a group-level picture for exactly
/// that reason.
fn from_archive(artist: &str, album: &str) -> Result<Vec<Candidate>> {
    let query = format!(
        "artist:\"{}\" AND releasegroup:\"{}\"",
        lucene_safe(artist),
        lucene_safe(album)
    );
    let url = format!(
        "{}?query={}&fmt=json&limit=5",
        musicbrainz_endpoint(),
        encode(&query)
    );
    let doc = Json::parse(&fetch_text(&url)?)
        .ok_or_else(|| KesslerError::Metadata(tr!("musicbrainz antwortet unverständlich").into()))?;

    let mut out = Vec::new();
    for group in doc.list("release-groups") {
        let Some(id) = group.text("id") else { continue };
        let name = group.text("title").unwrap_or(album).to_string();
        let by = group
            .list("artist-credit")
            .first()
            .and_then(|c| c.get("artist"))
            .and_then(|a| a.text("name"))
            .unwrap_or(artist)
            .to_string();
        let year = group
            .text("first-release-date")
            .and_then(|d| d.get(..4))
            .and_then(|y| y.parse().ok());
        out.push(Candidate {
            source: "archiv",
            artist: by,
            album: name,
            year,
            thumb: format!("{}/{id}/front-250", coverart_endpoint()),
            full: format!("{}/{id}/front-500", coverart_endpoint()),
        });
    }
    Ok(out)
}

/// The characters Lucene reads as syntax, taken out.
///
/// An album called `[ ]` or `+ +` is a real thing, and a query that breaks on
/// it comes back as an error rather than as no results — which looks to the
/// person like the network is down.
pub(crate) fn lucene_safe(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '+' | '-' | '&' | '|' | '!' | '(' | ')' | '{' | '}' | '[' | ']' | '^' | '"' | '~'
            | '*' | '?' | ':' | '\\' | '/' => ' ',
            other => other,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Deezer's search. No key either, and the one source of the three that hands
/// back a thousand pixels square as a matter of course.
///
/// Its field-qualified query (`artist:"…" album:"…"`) is stricter than a bare
/// search and comes back with the record rather than with everything that
/// mentions the band.
fn from_deezer(artist: &str, album: &str) -> Result<Vec<Candidate>> {
    let query = format!("artist:\"{}\" album:\"{}\"", quoteless(artist), quoteless(album));
    let url = format!("{}?q={}&limit=5", deezer_endpoint(), encode(&query));
    let doc = Json::parse(&fetch_text(&url)?)
        .ok_or_else(|| KesslerError::Metadata(tr!("deezer antwortet unverständlich").into()))?;

    let mut out = Vec::new();
    for entry in doc.list("data") {
        let Some(full) = entry.text("cover_xl").or_else(|| entry.text("cover_big")) else {
            continue;
        };
        let thumb = entry.text("cover_medium").unwrap_or(full);
        out.push(Candidate {
            source: "deezer",
            artist: entry
                .get("artist")
                .and_then(|a| a.text("name"))
                .unwrap_or(artist)
                .to_string(),
            album: entry.text("title").unwrap_or(album).to_string(),
            year: None,
            thumb: thumb.to_string(),
            full: full.to_string(),
        });
    }
    Ok(out)
}

fn lastfm_endpoint() -> String {
    std::env::var("KESSLER_LASTFM_ENDPOINT")
        .unwrap_or_else(|_| "https://ws.audioscrobbler.com/2.0/".to_string())
}

/// Last.fm's picture of the record, if it has a real one.
fn from_lastfm(artist: &str, album: &str, key: &str) -> Result<Vec<Candidate>> {
    let url = format!(
        "{}?method=album.getinfo&artist={}&album={}&api_key={}&format=json&autocorrect=1",
        lastfm_endpoint(),
        encode(artist),
        encode(album),
        encode(key)
    );
    let doc = Json::parse(&fetch_text(&url)?)
        .ok_or_else(|| KesslerError::Metadata(tr!("last.fm antwortet unverständlich").into()))?;
    Ok(read_lastfm_album(&doc, artist, album).into_iter().collect())
}

/// The picture out of an `album.getinfo` reply: the largest one listed, and
/// as the full-size original — the address without its size step — for
/// writing into files. The grey star Last.fm puts where it has nothing is
/// no picture.
fn read_lastfm_album(doc: &Json, artist: &str, album: &str) -> Option<Candidate> {
    const PLACEHOLDER: &str = "2a96cbd8b46e442fc41c2b86b821562f";
    let found = doc.get("album")?;
    let rank = |size: &str| ["small", "medium", "large", "extralarge", "mega"].iter().position(|s| *s == size);
    let best = found
        .list("image")
        .iter()
        .filter_map(|i| {
            let url = i.text("#text")?;
            (!url.is_empty() && !url.contains(PLACEHOLDER)).then(|| (rank(i.text("size").unwrap_or("")), url))
        })
        .max_by_key(|(rank, _)| *rank)?
        .1
        .to_string();
    Some(Candidate {
        source: "last.fm",
        artist: found.text("artist").unwrap_or(artist).to_string(),
        album: found.text("name").unwrap_or(album).to_string(),
        year: None,
        full: original_size(&best),
        thumb: best,
    })
}

/// A Last.fm image address without its size step —
/// `…/i/u/300x300/abc.jpg` → `…/i/u/abc.jpg` — which serves the picture as
/// it was uploaded.
fn original_size(url: &str) -> String {
    let Some(at) = url.find("/i/u/") else {
        return url.to_string();
    };
    let (head, tail) = url.split_at(at + "/i/u/".len());
    match tail.split_once('/') {
        Some((size, rest)) if size.chars().next().is_some_and(|c| c.is_ascii_digit()) => {
            format!("{head}{rest}")
        }
        _ => url.to_string(),
    }
}

/// A value fit to go inside a quoted query term.
fn quoteless(text: &str) -> String {
    text.replace(['"', '\\'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The iTunes search. No key, no sign-up, and it knows nearly everything that
/// was ever sold.
fn from_itunes(artist: &str, album: &str) -> Result<Vec<Candidate>> {
    let url = format!(
        "{}?term={}&entity=album&limit=6",
        itunes_endpoint(),
        encode(&format!("{artist} {album}"))
    );
    let doc = Json::parse(&fetch_text(&url)?)
        .ok_or_else(|| KesslerError::Metadata(tr!("itunes antwortet unverständlich").into()))?;

    let mut out = Vec::new();
    for entry in doc.list("results") {
        let Some(art) = entry.text("artworkUrl100") else {
            continue;
        };
        out.push(Candidate {
            source: "itunes",
            artist: entry.text("artistName").unwrap_or(artist).to_string(),
            album: entry.text("collectionName").unwrap_or(album).to_string(),
            year: entry
                .text("releaseDate")
                .and_then(|d| d.get(..4))
                .and_then(|y| y.parse().ok()),
            thumb: art.to_string(),
            full: enlarged(art),
        });
    }
    Ok(out)
}

/// The store's own trick: the size is in the file name, and asking for a
/// bigger one works.
///
/// 600 rather than 1200 or 100000 — the larger sizes exist for some records
/// and not for others, and a link that four-oh-fours on half the library is
/// worse than a picture that is merely big enough.
fn enlarged(url: &str) -> String {
    url.replace("100x100bb", "600x600bb")
}

#[cfg(test)]
mod lastfm_tests {
    use super::*;

    #[test]
    fn lastfm_gives_its_largest_real_picture_at_full_size() {
        let doc = Json::parse(
            r##"{"album":{"name":"Geogaddi","artist":"Boards of Canada","image":[
                {"#text":"https://lastfm.freetls.fastly.net/i/u/34s/abc.png","size":"small"},
                {"#text":"https://lastfm.freetls.fastly.net/i/u/300x300/abc.png","size":"extralarge"},
                {"#text":"","size":"mega"}]}}"##,
        )
        .unwrap();
        let c = read_lastfm_album(&doc, "x", "y").unwrap();
        assert_eq!(c.source, "last.fm");
        assert_eq!(c.album, "Geogaddi");
        assert_eq!(c.thumb, "https://lastfm.freetls.fastly.net/i/u/300x300/abc.png");
        assert_eq!(c.full, "https://lastfm.freetls.fastly.net/i/u/abc.png");
    }

    #[test]
    fn the_grey_star_is_no_picture() {
        let doc = Json::parse(
            r##"{"album":{"image":[{"#text":"https://lastfm.freetls.fastly.net/i/u/300x300/2a96cbd8b46e442fc41c2b86b821562f.png","size":"extralarge"}]}}"##,
        )
        .unwrap();
        assert!(read_lastfm_album(&doc, "x", "y").is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn the_services_that_set_a_pace_wait_their_turn() {
        let paced = |url: &str| turns_for(url).map(|t| t as *const Turns);
        let mb = Some(&MUSICBRAINZ as *const Turns);
        assert_eq!(paced("https://musicbrainz.org/ws/2/artist?query=x"), mb);
        assert_eq!(paced("https://beta.musicbrainz.org/ws/2/artist"), mb);
        assert_eq!(paced("https://www.MusicBrainz.org/ws/2/"), mb);
        assert_eq!(paced("https://itunes.apple.com/search?term=x"), Some(&ITUNES as *const Turns));
        assert_eq!(paced("https://lrclib.net/api/search?x=1"), Some(&LRCLIB as *const Turns));
        assert_eq!(paced("https://ws.audioscrobbler.com/2.0/?method=x"), Some(&LASTFM as *const Turns));
        assert_eq!(paced("https://coverartarchive.org/release-group/x"), None);
        assert_eq!(paced("https://is1-ssl.mzstatic.com/image/thumb/a/600x600bb.jpg"), None, "apple's pictures are not its search");
        assert_eq!(paced("https://musicbrainz.org.example.com/ws/2/"), None);
        assert_eq!(paced("https://notlrclib.net/api"), None);
        assert_eq!(paced("http://127.0.0.1:9/ws/2/artist"), None);
        assert_eq!(host_of("https://www.wikidata.org:443/w/api.php?x=1"), "wikidata.org");
    }

    /// A server that answers every question with `head` and no body.
    fn refusing(head: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/ws/2/artist", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let mut asked = [0u8; 2048];
                let _ = stream.read(&mut asked);
                let _ = stream.write_all(head.as_bytes());
            }
        });
        address
    }

    #[test]
    fn a_busy_answer_says_who_turned_it_away_and_when_to_ask_again() {
        let full = refusing("HTTP/1.1 503 Service Unavailable\r\nX-RateLimit-Who: global\r\nRetry-After: 7\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        match fetch_now(&full) {
            Err(Fetched::Busy(why)) => {
                assert_eq!(why, Busy { too_many: false, who: "global".into(), after: Some(7) });
                assert!(why.for_everyone());
            }
            _ => panic!("a 503 is busy"),
        }
        let mine = refusing("HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        match fetch_now(&mine) {
            Err(Fetched::Busy(why)) => assert_eq!(why, Busy { too_many: true, who: String::new(), after: None }),
            _ => panic!("a 429 is busy"),
        }
        let gone = refusing("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        assert!(matches!(fetch_now(&gone), Err(Fetched::Refused)), "a 404 is no busy service, written heads or not");
    }

    #[test]
    fn heads_a_curl_cannot_write_read_as_nothing() {
        let old = "curl: (22) The requested URL returned error: 503\nkessler-who: %header{x-ratelimit-who}\nkessler-after: %header{retry-after}\n";
        assert_eq!(busy_in(old, false), Busy::default());
        let date = "kessler-who: search-shed\nkessler-after: Wed, 21 Oct 2026 07:28:00 GMT\n";
        assert_eq!(busy_in(date, false), Busy { too_many: false, who: "search-shed".into(), after: None });
    }

    #[test]
    fn a_service_that_said_it_is_busy_is_asked_more_slowly_for_a_while() {
        let turns = Turns::new(20);
        turns.wait();
        turns.ease(std::time::Duration::from_millis(30));
        let began = std::time::Instant::now();
        turns.wait();
        turns.wait();
        assert!(began.elapsed() >= std::time::Duration::from_millis(30 + 20 * EASED_BY as u64));
    }

    #[test]
    fn a_wait_longer_than_a_minute_is_not_waited_for() {
        let why = Busy { too_many: false, who: "global".into(), after: Some(LONGEST_WAIT + 1) };
        assert!(!wait_out("http://127.0.0.1:9/x", &why, 1));
    }

    #[test]
    fn the_agent_names_a_contact() {
        if std::env::var("KESSLER_COVERART_AGENT").is_err() {
            assert!(agent().contains("( https://"));
        }
    }

    /// A stand-in for the service: answers one request with this body, then
    /// stops. Returns the address to point the code at.
    ///
    /// The real services cannot be reached from the build environment, so the
    /// shape of the reply is what gets tested — which is the part that can be
    /// got wrong anyway.
    fn server(body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buffer = [0u8; 2048];
                let _ = stream.read(&mut buffer);
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
            }
        });
        address
    }

    const ITUNES_REPLY: &str = r#"{"resultCount": 2, "results": [
        {"artistName": "Boards of Canada", "collectionName": "Geogaddi",
         "artworkUrl100": "https://is1.test/a/source/100x100bb.jpg",
         "releaseDate": "2002-02-18T08:00:00Z"},
        {"artistName": "Boards of Canada", "collectionName": "Trans Canada Highway",
         "artworkUrl100": "https://is1.test/b/source/100x100bb.jpg",
         "releaseDate": "2006-05-30T07:00:00Z"}
    ]}"#;

    const MUSICBRAINZ_REPLY: &str = r#"{"count": 1, "release-groups": [
        {"id": "aa1b2c3d", "title": "Geogaddi", "first-release-date": "2002-02-18",
         "artist-credit": [{"artist": {"name": "Boards of Canada"}}]}
    ]}"#;

    #[test]
    fn the_store_reply_becomes_two_suggestions() {
        std::env::set_var("KESSLER_ITUNES_ENDPOINT", server(ITUNES_REPLY));
        let found = from_itunes("boards of canada", "geogaddi").unwrap();

        assert_eq!(found.len(), 2);
        assert_eq!(found[0].album, "Geogaddi");
        assert_eq!(found[0].year, Some(2002));
        assert_eq!(found[0].source, "itunes");
        assert_eq!(found[0].thumb, "https://is1.test/a/source/100x100bb.jpg");
        assert_eq!(found[0].full, "https://is1.test/a/source/600x600bb.jpg");
    }

    #[test]
    fn the_archive_reply_points_at_a_picture() {
        std::env::set_var("KESSLER_MUSICBRAINZ_ENDPOINT", server(MUSICBRAINZ_REPLY));
        std::env::set_var("KESSLER_COVERART_ENDPOINT", "https://art.test/release-group");
        let found = from_archive("boards of canada", "geogaddi").unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].album, "Geogaddi");
        assert_eq!(found[0].artist, "Boards of Canada");
        assert_eq!(found[0].year, Some(2002));
        assert_eq!(found[0].thumb, "https://art.test/release-group/aa1b2c3d/front-250");
        assert_eq!(found[0].full, "https://art.test/release-group/aa1b2c3d/front-500");
    }

    /// `[ ]` by Sigur Rós, `+/-` by anyone: album titles really do consist of
    /// Lucene syntax, and a query built straight out of one comes back as an
    /// error rather than as nothing found.
    #[test]
    fn a_title_made_of_syntax_is_still_a_query() {
        assert_eq!(lucene_safe("[ ]"), "");
        assert_eq!(lucene_safe("+/-"), "");
        assert_eq!(lucene_safe("mezzanine"), "mezzanine");
        assert_eq!(lucene_safe("AC/DC"), "AC DC");
        assert_eq!(lucene_safe("g??z"), "g z");
        assert_eq!(lucene_safe("kid a mnesia"), "kid a mnesia");
    }

    /// The one piece of knowledge about the store's URLs, kept in one place.
    #[test]
    fn a_bigger_picture_is_asked_for_by_name() {
        assert_eq!(
            enlarged("https://is1.test/x/100x100bb.jpg"),
            "https://is1.test/x/600x600bb.jpg"
        );
        let odd = "https://is1.test/x/cover.jpg";
        assert_eq!(enlarged(odd), odd);
    }

    const DEEZER_REPLY: &str = r#"{"data": [
        {"id": 302127, "title": "Geogaddi",
         "cover_medium": "https://cdn.test/250.jpg",
         "cover_big": "https://cdn.test/500.jpg",
         "cover_xl": "https://cdn.test/1000.jpg",
         "artist": {"id": 1, "name": "Boards of Canada"}},
        {"id": 302128, "title": "Twoism", "artist": {"name": "Boards of Canada"}}
    ]}"#;

    /// The second entry has no picture at all, and an entry without one is not
    /// a suggestion.
    #[test]
    fn deezer_gives_the_biggest_it_has() {
        std::env::set_var("KESSLER_DEEZER_ENDPOINT", server(DEEZER_REPLY));
        let found = from_deezer("boards of canada", "geogaddi").unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].source, "deezer");
        assert_eq!(found[0].album, "Geogaddi");
        assert_eq!(found[0].artist, "Boards of Canada");
        assert_eq!(found[0].thumb, "https://cdn.test/250.jpg");
        assert_eq!(found[0].full, "https://cdn.test/1000.jpg");
    }

    /// A quotation mark in an album title would end the quoted term early and
    /// turn the rest of it into syntax.
    #[test]
    fn a_quoted_term_stays_one_term() {
        assert_eq!(quoteless("say \"hello\""), "say hello");
        assert_eq!(quoteless("AC\\DC"), "AC DC");
        assert_eq!(quoteless("  mezzanine  "), "mezzanine");
    }

    /// A value with a space or a quotation mark in it has to survive the trip
    /// into a query string.
    #[test]
    fn the_query_string_is_encoded() {
        assert_eq!(encode("boards of canada"), "boards%20of%20canada");
        assert_eq!(encode("a\"b"), "a%22b");
        assert_eq!(encode("ä"), "%C3%A4");
        assert_eq!(encode("ok-_.~"), "ok-_.~");
    }
}
