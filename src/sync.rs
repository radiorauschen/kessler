//! The stations kept, the songs kept from them, the podcasts followed and
//! where their episodes were left,
//! kept alike with kessler on other machines — the iPhone above all — by way
//! of one file, `kessler-sync.json`, in a folder that keeps itself alike
//! elsewhere: iCloud Drive, Syncthing, Nextcloud. No account and no server.
//! The format and the rules are in `docs/sync.md`.
//!
//! Each side keeps a book of its own (`sync.toml` beside the settings): every
//! station, podcast and episode with when it last changed, and what this side
//! held at the last look. What is held now is compared with that, so a change
//! made anywhere in the window is noticed without the window telling: a
//! station kept since is new, one gone since was let go of, an episode left
//! somewhere else was moved on. Then the book and the file are put together,
//! the one changed last winning each entry, and the result goes into the
//! book, the file and what this side holds.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::json::Json;
use crate::podcast::{Kept, Show};
use crate::radio::{Song, Station};

/// The file in the folder chosen.
pub const FILE: &str = "kessler-sync.json";

/// The format written and understood.
const FORMAT: f64 = 1.0;

/// Gravestones and episodes untouched for longer go.
const KEPT_DAYS: i64 = 180;

/// A place this close to the last one noted is the same place: a place is
/// whole seconds in the file.
const SAME_PLACE_SECS: i64 = 1;

/// A station, as the book and the file keep it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StationEntry {
    pub url: String,
    pub name: String,
    pub changed: i64,
    /// Let go of: a gravestone, so that the station does not come back from a
    /// side that still had it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub favicon: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub homepage: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub country: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub countrycode: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tags: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub codec: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub bitrate: u32,
}

/// A podcast, as the book and the file keep it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShowEntry {
    pub feed: String,
    pub title: String,
    pub changed: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub artwork: String,
}

/// Where an episode was left, by the address of its sound: whole seconds in,
/// 0 from the start, and whether it was heard to its end.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EpisodeEntry {
    pub audio: String,
    pub place: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub heard: bool,
    pub changed: i64,
}

/// A song kept from the radio, by its artist and title: on which station
/// and when it was heard („2026-11-27 21:30", local time, as `radio.toml`
/// writes it).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SongEntry {
    pub artist: String,
    pub title: String,
    pub changed: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub station: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub at: String,
}

impl SongEntry {
    fn of(song: &Song, changed: i64) -> SongEntry {
        SongEntry { artist: song.artist.clone(), title: song.title.clone(), changed, gone: false, station: song.station.clone(), at: song.at.clone() }
    }

    fn song(&self) -> Song {
        Song { artist: self.artist.clone(), title: self.title.clone(), station: self.station.clone(), at: self.at.clone() }
    }

    /// Which song it is: the same artist and title are the same song, from
    /// whichever station.
    fn key(&self) -> (String, String) {
        (self.artist.clone(), self.title.clone())
    }
}

fn song_key(song: &Song) -> (String, String) {
    (song.artist.clone(), song.title.clone())
}

/// What one side knows: the book, or what the file says.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    /// When the stations' order was last changed.
    pub order: i64,
    /// The stations kept, in their order, then the gravestones.
    pub stations: Vec<StationEntry>,
    pub shows: Vec<ShowEntry>,
    pub episodes: Vec<EpisodeEntry>,
    /// The songs kept, newest first, then the gravestones. Absent in a file
    /// from a kessler that does not keep songs alike yet.
    pub songs: Vec<SongEntry>,
    /// What kessler on the iPhone holds of what was sent to it, as the
    /// phone said last. Written by the phone alone; carried through here.
    pub phone: PhoneHas,
}

/// The files the phone holds from here, each by its key (`phone::mark`) and
/// the stamp it had when it went; and when the phone last said so.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhoneHas {
    pub changed: i64,
    pub has: BTreeMap<String, String>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// What this side holds now, in the terms of the file.
#[derive(Debug, Clone, Default)]
pub struct Local {
    pub stations: Vec<Station>,
    pub shows: Vec<Show>,
    /// Where each episode with a place was left, by its sound's address.
    pub episodes: BTreeMap<String, (i64, bool)>,
    /// Every episode whose sound's address is known here, with a place or
    /// not: one of them with no place was taken back to its start.
    pub known: HashSet<String>,
    pub songs: Vec<Song>,
}

/// Why the file was not used.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// It is there, but cannot be read — broken, or halfway through being
    /// kept alike. It is left as it is.
    Unreadable,
    /// It was written by a newer kessler, in a format not known here.
    Newer,
    /// The folder, or a file, could not be written.
    Failed(String),
}

/// How a look went: whether what this side holds changed.
pub type Outcome = Result<bool, Problem>;

impl StationEntry {
    fn of(station: &Station, changed: i64) -> StationEntry {
        StationEntry {
            url: station.url.clone(),
            name: station.name.clone(),
            changed,
            gone: false,
            favicon: station.favicon.clone(),
            homepage: station.homepage.clone(),
            country: station.country.clone(),
            countrycode: station.countrycode.clone(),
            language: station.language.clone(),
            tags: station.tags.clone(),
            codec: station.codec.clone(),
            bitrate: station.bitrate.trim().parse().unwrap_or(0),
        }
    }

    /// A station from the file, as the radio keeps one.
    fn station(&self) -> Station {
        Station {
            name: self.name.clone(),
            url: self.url.clone(),
            favicon: self.favicon.clone(),
            homepage: self.homepage.clone(),
            country: self.country.clone(),
            countrycode: self.countrycode.clone(),
            language: self.language.clone(),
            tags: self.tags.clone(),
            codec: self.codec.clone(),
            bitrate: if self.bitrate > 0 { self.bitrate.to_string() } else { String::new() },
            ..Default::default()
        }
    }

    /// Its fields taken from `other`, which won — but an empty one there
    /// leaves what is known here.
    fn taking(&self, other: &StationEntry) -> StationEntry {
        let pick = |theirs: &String, ours: &String| if theirs.is_empty() { ours.clone() } else { theirs.clone() };
        StationEntry {
            url: other.url.clone(),
            name: pick(&other.name, &self.name),
            changed: other.changed,
            gone: other.gone,
            favicon: pick(&other.favicon, &self.favicon),
            homepage: pick(&other.homepage, &self.homepage),
            country: pick(&other.country, &self.country),
            countrycode: pick(&other.countrycode, &self.countrycode),
            language: pick(&other.language, &self.language),
            tags: pick(&other.tags, &self.tags),
            codec: pick(&other.codec, &self.codec),
            bitrate: if other.bitrate > 0 { other.bitrate } else { self.bitrate },
        }
    }
}

impl ShowEntry {
    fn of(show: &Show, changed: i64) -> ShowEntry {
        ShowEntry { feed: show.feed.clone(), title: show.title.clone(), changed, gone: false, author: show.author.clone(), artwork: show.artwork.clone() }
    }

    fn show(&self) -> Show {
        Show { title: self.title.clone(), author: self.author.clone(), feed: self.feed.clone(), artwork: self.artwork.clone() }
    }

    fn taking(&self, other: &ShowEntry) -> ShowEntry {
        let pick = |theirs: &String, ours: &String| if theirs.is_empty() { ours.clone() } else { theirs.clone() };
        ShowEntry {
            feed: other.feed.clone(),
            title: pick(&other.title, &self.title),
            changed: other.changed,
            gone: other.gone,
            author: pick(&other.author, &self.author),
            artwork: pick(&other.artwork, &self.artwork),
        }
    }
}

impl Book {
    /// The addresses of the stations kept, in their order.
    fn kept_order(&self) -> Vec<&str> {
        self.stations.iter().filter(|s| !s.gone).map(|s| s.url.as_str()).collect()
    }

    /// The same, sorted where order says nothing, so that two books alike
    /// compare alike.
    fn normalised(&self) -> Book {
        let mut book = self.clone();
        let (kept, mut gone): (Vec<_>, Vec<_>) = book.stations.into_iter().partition(|s| !s.gone);
        gone.sort_by(|a, b| a.url.cmp(&b.url));
        book.stations = kept.into_iter().chain(gone).collect();
        book.shows.sort_by(|a, b| a.feed.cmp(&b.feed));
        book.episodes.sort_by(|a, b| a.audio.cmp(&b.audio));
        book.songs = sorted_songs(book.songs);
        book
    }
}

/// The book with what changed here since it was written: a station or
/// podcast kept since, let go of since, renamed; the stations' order;
/// episodes moved on, heard, or taken back to their start. Each change dated
/// `now`. With no book yet, everything held here is new.
pub fn note_local(book: &Book, local: &Local, now: i64) -> Book {
    let mut noted = Book { order: book.order, phone: book.phone.clone(), ..Default::default() };

    let before: HashMap<&str, &StationEntry> = book.stations.iter().map(|s| (s.url.as_str(), s)).collect();
    let held: HashSet<&str> = local.stations.iter().map(|s| s.url.as_str()).collect();
    for station in &local.stations {
        let entry = match before.get(station.url.as_str()) {
            Some(was) if !was.gone => {
                let mut entry = StationEntry { changed: was.changed, ..StationEntry::of(station, was.changed) };
                if was.name != station.name {
                    entry.changed = now;
                }
                entry.taking_unknown(was);
                entry
            }
            _ => StationEntry::of(station, now),
        };
        noted.stations.push(entry);
    }
    for was in &book.stations {
        if held.contains(was.url.as_str()) {
            continue;
        }
        let mut entry = was.clone();
        if !was.gone {
            entry.gone = true;
            entry.changed = now;
        }
        noted.stations.push(entry);
    }
    let was: Vec<&str> = book.kept_order().into_iter().filter(|url| held.contains(url)).collect();
    let is: Vec<&str> = local.stations.iter().map(|s| s.url.as_str()).filter(|url| before.get(url).is_some_and(|b| !b.gone)).collect();
    if was != is {
        noted.order = now;
    }
    if book.stations.is_empty() && !local.stations.is_empty() {
        noted.order = now;
    }

    let before: HashMap<&str, &ShowEntry> = book.shows.iter().map(|s| (s.feed.as_str(), s)).collect();
    let followed: HashSet<&str> = local.shows.iter().map(|s| s.feed.as_str()).collect();
    for show in &local.shows {
        let entry = match before.get(show.feed.as_str()) {
            Some(was) if !was.gone => was.taking(&ShowEntry { changed: was.changed, ..ShowEntry::of(show, was.changed) }),
            _ => ShowEntry::of(show, now),
        };
        noted.shows.push(entry);
    }
    for was in &book.shows {
        if followed.contains(was.feed.as_str()) {
            continue;
        }
        let mut entry = was.clone();
        if !was.gone {
            entry.gone = true;
            entry.changed = now;
        }
        noted.shows.push(entry);
    }

    let mut episodes: BTreeMap<String, EpisodeEntry> = book.episodes.iter().map(|e| (e.audio.clone(), e.clone())).collect();
    for (audio, &(place, heard)) in &local.episodes {
        match episodes.get_mut(audio) {
            Some(e) => {
                if e.heard != heard || (e.place - place).abs() > SAME_PLACE_SECS {
                    *e = EpisodeEntry { audio: audio.clone(), place, heard, changed: now };
                }
            }
            None if place > 0 || heard => {
                episodes.insert(audio.clone(), EpisodeEntry { audio: audio.clone(), place, heard, changed: now });
            }
            None => {}
        }
    }
    for e in episodes.values_mut() {
        if local.known.contains(&e.audio) && !local.episodes.contains_key(&e.audio) && (e.place > 0 || e.heard) {
            *e = EpisodeEntry { audio: e.audio.clone(), place: 0, heard: false, changed: now };
        }
    }
    noted.episodes = episodes.into_values().collect();

    let before: HashMap<(String, String), &SongEntry> = book.songs.iter().map(|s| (s.key(), s)).collect();
    let held: HashSet<(String, String)> = local.songs.iter().map(song_key).collect();
    for song in &local.songs {
        let entry = match before.get(&song_key(song)) {
            Some(was) if !was.gone => SongEntry { changed: was.changed, ..SongEntry::of(song, was.changed) },
            _ => SongEntry::of(song, now),
        };
        noted.songs.push(entry);
    }
    for was in &book.songs {
        if held.contains(&was.key()) {
            continue;
        }
        let mut entry = was.clone();
        if !was.gone {
            entry.gone = true;
            entry.changed = now;
        }
        noted.songs.push(entry);
    }
    noted
}

/// The songs kept, the newest heard first, then the gravestones by name —
/// one order for every side, so two books alike compare alike.
fn sorted_songs(songs: Vec<SongEntry>) -> Vec<SongEntry> {
    let (mut kept, mut gone): (Vec<_>, Vec<_>) = songs.into_iter().partition(|s| !s.gone);
    kept.sort_by(|a, b| b.at.cmp(&a.at).then(b.changed.cmp(&a.changed)).then(a.key().cmp(&b.key())));
    gone.sort_by_key(SongEntry::key);
    kept.into_iter().chain(gone).collect()
}

impl StationEntry {
    /// The fields this side does not know of a station taken from what the
    /// book knew: the iPhone keeps no codec, the Mac no votes.
    fn taking_unknown(&mut self, was: &StationEntry) {
        let fill = |ours: &mut String, known: &String| {
            if ours.is_empty() {
                ours.clone_from(known);
            }
        };
        fill(&mut self.favicon, &was.favicon);
        fill(&mut self.homepage, &was.homepage);
        fill(&mut self.country, &was.country);
        fill(&mut self.countrycode, &was.countrycode);
        fill(&mut self.language, &was.language);
        fill(&mut self.tags, &was.tags);
        fill(&mut self.codec, &was.codec);
        if self.bitrate == 0 {
            self.bitrate = was.bitrate;
        }
    }
}

/// Two books put together, as `docs/sync.md` says: each entry from the side
/// that changed it last, „there" before „gone" when both changed it at once;
/// the stations in the order of the side that ordered them last, what that
/// lacks after it. Gravestones and episodes older than [`KEPT_DAYS`] go.
pub fn merge(ours: &Book, theirs: &Book, now: i64) -> Book {
    let oldest = now - KEPT_DAYS * 86_400;
    let wins = |our_changed: i64, our_gone: bool, their_changed: i64, their_gone: bool| -> bool {
        their_changed > our_changed || (their_changed == our_changed && our_gone && !their_gone)
    };

    let mine: HashMap<&str, &StationEntry> = ours.stations.iter().map(|s| (s.url.as_str(), s)).collect();
    let yours: HashMap<&str, &StationEntry> = theirs.stations.iter().map(|s| (s.url.as_str(), s)).collect();
    let mut won: HashMap<String, StationEntry> = HashMap::new();
    for url in mine.keys().chain(yours.keys()) {
        let entry = match (mine.get(url), yours.get(url)) {
            (Some(a), Some(b)) => {
                if wins(a.changed, a.gone, b.changed, b.gone) {
                    a.taking(b)
                } else {
                    (*a).clone()
                }
            }
            (Some(a), None) => (*a).clone(),
            (None, Some(b)) => (*b).clone(),
            (None, None) => continue,
        };
        won.insert(url.to_string(), entry);
    }
    let (first, second) = if theirs.order > ours.order { (theirs, ours) } else { (ours, theirs) };
    let mut stations: Vec<StationEntry> = Vec::new();
    let mut placed: HashSet<String> = HashSet::new();
    for url in first.kept_order().into_iter().chain(second.kept_order()) {
        if let Some(entry) = won.get(url).filter(|e| !e.gone) {
            if placed.insert(url.to_string()) {
                stations.push(entry.clone());
            }
        }
    }
    let mut gone: Vec<StationEntry> = won.into_values().filter(|e| e.gone && e.changed >= oldest).collect();
    gone.sort_by(|a, b| a.url.cmp(&b.url));
    stations.extend(gone);

    let mine: HashMap<&str, &ShowEntry> = ours.shows.iter().map(|s| (s.feed.as_str(), s)).collect();
    let mut shows: Vec<ShowEntry> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for show in ours.shows.iter().chain(theirs.shows.iter()) {
        if !seen.insert(show.feed.as_str()) {
            continue;
        }
        let a = mine.get(show.feed.as_str()).copied();
        let b = theirs.shows.iter().find(|s| s.feed == show.feed);
        let entry = match (a, b) {
            (Some(a), Some(b)) => {
                if wins(a.changed, a.gone, b.changed, b.gone) {
                    a.taking(b)
                } else {
                    a.clone()
                }
            }
            (Some(a), None) => a.clone(),
            (None, Some(b)) => b.clone(),
            (None, None) => continue,
        };
        if entry.gone && entry.changed < oldest {
            continue;
        }
        shows.push(entry);
    }

    let mut episodes: BTreeMap<&str, &EpisodeEntry> = BTreeMap::new();
    for e in ours.episodes.iter().chain(theirs.episodes.iter()) {
        match episodes.get(e.audio.as_str()) {
            Some(was) if was.changed >= e.changed => {}
            _ => {
                episodes.insert(e.audio.as_str(), e);
            }
        }
    }
    let episodes = episodes.into_values().filter(|e| e.changed >= oldest).cloned().collect();

    let mut songs: HashMap<(String, String), &SongEntry> = HashMap::new();
    for song in ours.songs.iter().chain(theirs.songs.iter()) {
        match songs.get(&song.key()) {
            Some(was) if !wins(was.changed, was.gone, song.changed, song.gone) => {}
            _ => {
                songs.insert(song.key(), song);
            }
        }
    }
    let songs = sorted_songs(songs.into_values().filter(|s| !s.gone || s.changed >= oldest).cloned().collect());

    let phone = if theirs.phone.changed > ours.phone.changed { theirs.phone.clone() } else { ours.phone.clone() };

    Book { order: ours.order.max(theirs.order), stations, shows, episodes, songs, phone }
}

/// What the file says, or why it cannot be used.
pub fn parse(text: &str) -> Result<Book, Problem> {
    let json = Json::parse(text).ok_or(Problem::Unreadable)?;
    let format = json.get("format").and_then(Json::as_number).ok_or(Problem::Unreadable)?;
    if format > FORMAT {
        return Err(Problem::Newer);
    }
    let number = |j: &Json, key: &str| j.get(key).and_then(Json::as_number).unwrap_or(0.0);
    let text = |j: &Json, key: &str| j.text(key).unwrap_or("").to_string();
    let mut book = Book::default();

    let stations = json.get("stations");
    if let Some(stations) = stations {
        book.order = number(stations, "order") as i64;
        for s in stations.list("kept") {
            let (Some(url), Some(name)) = (s.text("url"), s.text("name")) else { continue };
            book.stations.push(StationEntry {
                url: url.to_string(),
                name: name.to_string(),
                changed: number(s, "changed") as i64,
                gone: false,
                favicon: text(s, "favicon"),
                homepage: text(s, "homepage"),
                country: text(s, "country"),
                countrycode: text(s, "countrycode"),
                language: text(s, "language"),
                tags: text(s, "tags"),
                codec: text(s, "codec"),
                bitrate: number(s, "bitrate").max(0.0) as u32,
            });
        }
        for s in stations.list("gone") {
            let Some(url) = s.text("url") else { continue };
            book.stations.push(StationEntry { url: url.to_string(), changed: number(s, "changed") as i64, gone: true, ..Default::default() });
        }
    }
    if let Some(podcasts) = json.get("podcasts") {
        for s in podcasts.list("followed") {
            let (Some(feed), Some(title)) = (s.text("feed"), s.text("title")) else { continue };
            book.shows.push(ShowEntry {
                feed: feed.to_string(),
                title: title.to_string(),
                changed: number(s, "changed") as i64,
                gone: false,
                author: text(s, "author"),
                artwork: text(s, "artwork"),
            });
        }
        for s in podcasts.list("gone") {
            let Some(feed) = s.text("feed") else { continue };
            book.shows.push(ShowEntry { feed: feed.to_string(), changed: number(s, "changed") as i64, gone: true, ..Default::default() });
        }
    }
    for e in json.list("episodes") {
        let Some(audio) = e.text("audio") else { continue };
        book.episodes.push(EpisodeEntry {
            audio: audio.to_string(),
            place: number(e, "place").max(0.0).round() as i64,
            heard: matches!(e.get("heard"), Some(Json::Bool(true))),
            changed: number(e, "changed") as i64,
        });
    }
    if let Some(songs) = json.get("songs") {
        for s in songs.list("kept") {
            let Some(title) = s.text("title") else { continue };
            book.songs.push(SongEntry {
                artist: text(s, "artist"),
                title: title.to_string(),
                changed: number(s, "changed") as i64,
                gone: false,
                station: text(s, "station"),
                at: text(s, "at"),
            });
        }
        for s in songs.list("gone") {
            let Some(title) = s.text("title") else { continue };
            book.songs.push(SongEntry { artist: text(s, "artist"), title: title.to_string(), changed: number(s, "changed") as i64, gone: true, ..Default::default() });
        }
    }
    if let Some(phone) = json.get("iphone") {
        book.phone.changed = number(phone, "changed") as i64;
        if let Some(Json::Object(pairs)) = phone.get("has") {
            for (key, stamp) in pairs {
                if let Some(stamp) = stamp.as_str() {
                    book.phone.has.insert(key.clone(), stamp.to_string());
                }
            }
        }
    }
    Ok(book)
}

/// The file's text for `book`, written by `by` at `written`.
pub fn write(book: &Book, by: &str, written: i64) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"format\": 1,\n");
    out.push_str(&format!("  \"written\": {written},\n"));
    out.push_str(&format!("  \"by\": {},\n", quoted(by)));
    out.push_str("  \"stations\": {\n");
    out.push_str(&format!("    \"order\": {},\n", book.order));
    let kept: Vec<String> = book
        .stations
        .iter()
        .filter(|s| !s.gone)
        .map(|s| {
            let mut fields = vec![format!("\"url\": {}", quoted(&s.url)), format!("\"name\": {}", quoted(&s.name)), format!("\"changed\": {}", s.changed)];
            for (key, value) in [
                ("favicon", &s.favicon),
                ("homepage", &s.homepage),
                ("country", &s.country),
                ("countrycode", &s.countrycode),
                ("language", &s.language),
                ("tags", &s.tags),
                ("codec", &s.codec),
            ] {
                if !value.is_empty() {
                    fields.push(format!("\"{key}\": {}", quoted(value)));
                }
            }
            if s.bitrate > 0 {
                fields.push(format!("\"bitrate\": {}", s.bitrate));
            }
            format!("{{ {} }}", fields.join(", "))
        })
        .collect();
    let gone: Vec<String> = book.stations.iter().filter(|s| s.gone).map(|s| format!("{{ \"url\": {}, \"changed\": {} }}", quoted(&s.url), s.changed)).collect();
    out.push_str(&format!("    \"kept\": {},\n", array(&kept, 6)));
    out.push_str(&format!("    \"gone\": {}\n", array(&gone, 6)));
    out.push_str("  },\n");
    out.push_str("  \"podcasts\": {\n");
    let followed: Vec<String> = book
        .shows
        .iter()
        .filter(|s| !s.gone)
        .map(|s| {
            let mut fields = vec![format!("\"feed\": {}", quoted(&s.feed)), format!("\"title\": {}", quoted(&s.title)), format!("\"changed\": {}", s.changed)];
            if !s.author.is_empty() {
                fields.push(format!("\"author\": {}", quoted(&s.author)));
            }
            if !s.artwork.is_empty() {
                fields.push(format!("\"artwork\": {}", quoted(&s.artwork)));
            }
            format!("{{ {} }}", fields.join(", "))
        })
        .collect();
    let gone: Vec<String> = book.shows.iter().filter(|s| s.gone).map(|s| format!("{{ \"feed\": {}, \"changed\": {} }}", quoted(&s.feed), s.changed)).collect();
    out.push_str(&format!("    \"followed\": {},\n", array(&followed, 6)));
    out.push_str(&format!("    \"gone\": {}\n", array(&gone, 6)));
    out.push_str("  },\n");
    let episodes: Vec<String> = book
        .episodes
        .iter()
        .map(|e| format!("{{ \"audio\": {}, \"place\": {}, \"heard\": {}, \"changed\": {} }}", quoted(&e.audio), e.place, e.heard, e.changed))
        .collect();
    out.push_str(&format!("  \"episodes\": {},\n", array(&episodes, 4)));
    out.push_str("  \"songs\": {\n");
    let kept: Vec<String> = book
        .songs
        .iter()
        .filter(|s| !s.gone)
        .map(|s| {
            let mut fields = vec![format!("\"artist\": {}", quoted(&s.artist)), format!("\"title\": {}", quoted(&s.title)), format!("\"changed\": {}", s.changed)];
            if !s.station.is_empty() {
                fields.push(format!("\"station\": {}", quoted(&s.station)));
            }
            if !s.at.is_empty() {
                fields.push(format!("\"at\": {}", quoted(&s.at)));
            }
            format!("{{ {} }}", fields.join(", "))
        })
        .collect();
    let gone: Vec<String> = book
        .songs
        .iter()
        .filter(|s| s.gone)
        .map(|s| format!("{{ \"artist\": {}, \"title\": {}, \"changed\": {} }}", quoted(&s.artist), quoted(&s.title), s.changed))
        .collect();
    out.push_str(&format!("    \"kept\": {},\n", array(&kept, 6)));
    out.push_str(&format!("    \"gone\": {}\n", array(&gone, 6)));
    if book.phone.changed > 0 || !book.phone.has.is_empty() {
        out.push_str("  },\n");
        out.push_str("  \"iphone\": {\n");
        out.push_str(&format!("    \"changed\": {},\n", book.phone.changed));
        let has: Vec<String> = book.phone.has.iter().map(|(key, stamp)| format!("{}: {}", quoted(key), quoted(stamp))).collect();
        if has.is_empty() {
            out.push_str("    \"has\": {}\n");
        } else {
            out.push_str(&format!("    \"has\": {{\n      {}\n    }}\n", has.join(",\n      ")));
        }
    }
    out.push_str("  }\n");
    out.push_str("}\n");
    out
}

/// What kessler on the iPhone holds of what was sent to it, by key and
/// stamp, as it said in the file in `folder` — empty without one.
pub fn phone_has(folder: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(folder.join(FILE)).ok().and_then(|text| parse(&text).ok()).map(|book| book.phone.has).unwrap_or_default()
}

/// A JSON array of written items, one to a line.
fn array(items: &[String], indent: usize) -> String {
    if items.is_empty() {
        return "[]".to_string();
    }
    let pad = " ".repeat(indent);
    let inner: Vec<String> = items.iter().map(|i| format!("{pad}{i}")).collect();
    format!("[\n{}\n{}]", inner.join(",\n"), " ".repeat(indent - 2))
}

/// A JSON string.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Where the book is kept.
fn book_path() -> PathBuf {
    crate::config::Config::config_dir().join("sync.toml")
}

fn read_book() -> Option<Book> {
    let text = std::fs::read_to_string(book_path()).ok()?;
    toml::from_str(&text).ok()
}

fn write_book(book: &Book) -> Result<(), Problem> {
    let text = toml::to_string(book).map_err(|e| Problem::Failed(e.to_string()))?;
    let path = book_path();
    let _ = std::fs::create_dir_all(crate::config::Config::config_dir());
    let aside = path.with_extension("toml.neu");
    std::fs::write(&aside, text).and_then(|()| std::fs::rename(&aside, &path)).map_err(|e| Problem::Failed(e.to_string()))
}

/// Which episode is which: the address of its sound by its id here, and the
/// other way round — from the feeds read before and the episodes written
/// down. An episode of a podcast never read here is not known.
fn episode_names(kept: &Kept, feeds: &[String]) -> (HashMap<String, String>, HashMap<String, String>) {
    let mut by_id: HashMap<String, String> = HashMap::new();
    for feed in feeds {
        if let Some((read, _)) = crate::podcast::read_cached_feed(feed) {
            for e in read.episodes {
                if !e.url.is_empty() {
                    by_id.insert(e.id, e.url);
                }
            }
        }
    }
    for f in kept.fetched.iter().chain(&kept.starred).chain(&kept.queue).chain(&kept.spent) {
        if !f.url.is_empty() {
            by_id.entry(f.id.clone()).or_insert_with(|| f.url.clone());
        }
    }
    let by_audio = by_id.iter().map(|(id, audio)| (audio.clone(), id.clone())).collect();
    (by_id, by_audio)
}

/// What this side holds, in the file's terms.
fn local(kept: &Kept, by_id: &HashMap<String, String>) -> Local {
    let episodes = kept
        .left
        .iter()
        .filter_map(|l| {
            let audio = by_id.get(&l.id)?;
            Some((audio.clone(), if l.done { (0, true) } else { (l.at.max(0.0).round() as i64, false) }))
        })
        .collect();
    Local {
        stations: crate::radio::kept_stations(),
        shows: kept.show.clone(),
        episodes,
        known: by_id.values().cloned().collect(),
        songs: crate::radio::kept_songs(),
    }
}

/// The book's result put into what this side holds. Whether anything changed.
fn apply(result: &Book, kept: &mut Kept, by_audio: &HashMap<String, String>) -> bool {
    let mut changed = false;

    let held = crate::radio::kept_stations();
    let stations: Vec<Station> = result
        .stations
        .iter()
        .filter(|s| !s.gone)
        .map(|entry| match held.iter().find(|h| h.url == entry.url) {
            Some(h) => Station { name: entry.name.clone(), ..h.clone() },
            None => entry.station(),
        })
        .collect();
    if stations != held {
        crate::radio::set_kept_stations(stations);
        changed = true;
    }

    let songs: Vec<Song> = result.songs.iter().filter(|s| !s.gone).map(SongEntry::song).collect();
    if songs != crate::radio::kept_songs() {
        crate::radio::set_kept_songs(songs);
        changed = true;
    }

    let follow: Vec<&ShowEntry> = result.shows.iter().filter(|s| !s.gone).collect();
    let before = kept.show.clone();
    kept.show.retain(|s| follow.iter().any(|f| f.feed == s.feed));
    let gone: Vec<String> = before.iter().filter(|s| !kept.follows(&s.feed)).map(|s| s.feed.clone()).collect();
    for feed in gone {
        kept.followed_at.remove(&feed);
    }
    for entry in follow {
        if !kept.follows(&entry.feed) {
            kept.follow(&entry.show());
        }
    }
    changed |= kept.show != before;

    for e in &result.episodes {
        let Some(id) = by_audio.get(&e.audio) else { continue };
        let now = kept.left(id).map(|l| (l.at.max(0.0).round() as i64, l.done));
        let wanted = if e.heard { Some((0, true)) } else if e.place > 0 { Some((e.place, false)) } else { None };
        let same = match (now, wanted) {
            (Some((a, done_a)), Some((b, done_b))) => done_a == done_b && (done_a || (a - b).abs() <= SAME_PLACE_SECS),
            (None, None) => true,
            _ => false,
        };
        if same {
            continue;
        }
        match wanted {
            Some((_, true)) => kept.heard(id),
            Some((place, false)) => {
                kept.left.retain(|l| l.id != *id);
                kept.left.push(crate::podcast::Left { id: id.clone(), at: place as f64, done: false });
            }
            None => kept.unheard(id),
        }
        changed = true;
    }
    changed
}

/// One look: the book noted, put together with the file in `folder`, and
/// the result into the book, the file and what this side holds. Whether
/// what this side holds changed.
pub fn run(folder: &Path) -> Outcome {
    let file = folder.join(FILE);
    let theirs = match std::fs::read_to_string(&file) {
        Ok(text) => Some(parse(&text)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(Problem::Failed(e.to_string())),
    };
    let now = chrono::Utc::now().timestamp();
    let mut kept = Kept::read();
    let book = read_book().unwrap_or_default();
    let mut feeds: Vec<String> = kept.show.iter().map(|s| s.feed.clone()).collect();
    if let Some(theirs) = &theirs {
        feeds.extend(theirs.shows.iter().filter(|s| !s.gone).map(|s| s.feed.clone()));
    }
    let (by_id, by_audio) = episode_names(&kept, &feeds);
    let noted = note_local(&book, &local(&kept, &by_id), now);
    let result = match &theirs {
        Some(theirs) => merge(&noted, theirs, now),
        None => merge(&noted, &Book::default(), now),
    };
    let changed = apply(&result, &mut kept, &by_audio);
    if changed {
        kept.write();
    }
    if result != book {
        write_book(&result)?;
    }
    if theirs.as_ref().map(Book::normalised) != Some(result.normalised()) {
        let text = write(&result, by(), now);
        let aside = folder.join(format!("{FILE}.tmp"));
        std::fs::write(&aside, text).and_then(|()| std::fs::rename(&aside, &file)).map_err(|e| Problem::Failed(e.to_string()))?;
    }
    Ok(changed)
}

/// Who writes, for the file to say.
fn by() -> &'static str {
    if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    }
}

/// What to look at to tell whether anything changed since the last look:
/// the times and lengths of the files the stations, the podcasts and the
/// file in the folder are kept in.
pub fn fingerprint(folder: &Path) -> Vec<Option<(std::time::SystemTime, u64)>> {
    let dir = crate::config::Config::config_dir();
    [dir.join("radio.toml"), dir.join("podcasts.toml"), folder.join(FILE)]
        .iter()
        .map(|p| std::fs::metadata(p).ok().and_then(|m| Some((m.modified().ok()?, m.len()))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn station(url: &str, name: &str) -> Station {
        Station { url: url.into(), name: name.into(), ..Default::default() }
    }

    fn show(feed: &str) -> Show {
        Show { title: feed.into(), feed: feed.into(), ..Default::default() }
    }

    #[test]
    fn the_first_look_dates_everything_held_now() {
        let local = Local { stations: vec![station("a", "fip")], shows: vec![show("f")], episodes: BTreeMap::from([("e".into(), (60, false))]), ..Default::default() };
        let noted = note_local(&Book::default(), &local, 100);
        assert_eq!(noted.stations[0].changed, 100);
        assert_eq!(noted.shows[0].changed, 100);
        assert_eq!(noted.episodes[0], EpisodeEntry { audio: "e".into(), place: 60, heard: false, changed: 100 });
    }

    #[test]
    fn what_did_not_change_keeps_its_date() {
        let local = Local { stations: vec![station("a", "fip")], shows: vec![show("f")], ..Default::default() };
        let book = note_local(&Book::default(), &local, 100);
        let again = note_local(&book, &local, 200);
        assert_eq!(again, book);
    }

    #[test]
    fn a_station_let_go_of_becomes_a_gravestone_and_a_rename_is_a_change() {
        let book = note_local(&Book::default(), &Local { stations: vec![station("a", "fip"), station("b", "nts")], ..Default::default() }, 100);
        let noted = note_local(&book, &Local { stations: vec![station("a", "fip jazz")], ..Default::default() }, 200);
        assert_eq!((noted.stations[0].name.as_str(), noted.stations[0].changed), ("fip jazz", 200));
        assert!(noted.stations[1].gone && noted.stations[1].changed == 200);
        assert_eq!(noted.order, book.order, "letting one go is not reordering");
    }

    #[test]
    fn reordering_dates_the_order() {
        let book = note_local(&Book::default(), &Local { stations: vec![station("a", "a"), station("b", "b")], ..Default::default() }, 100);
        let noted = note_local(&book, &Local { stations: vec![station("b", "b"), station("a", "a")], ..Default::default() }, 200);
        assert_eq!(noted.order, 200);
        let added = note_local(&book, &Local { stations: vec![station("a", "a"), station("b", "b"), station("c", "c")], ..Default::default() }, 300);
        assert_eq!(added.order, book.order, "one added at the end is no new order");
    }

    #[test]
    fn an_episode_taken_back_to_its_start_is_a_change() {
        let mut local = Local { episodes: BTreeMap::from([("e".into(), (600, false))]), known: HashSet::from(["e".to_string()]), ..Default::default() };
        let book = note_local(&Book::default(), &local, 100);
        local.episodes.clear();
        let noted = note_local(&book, &local, 200);
        assert_eq!(noted.episodes[0], EpisodeEntry { audio: "e".into(), place: 0, heard: false, changed: 200 });
        local.known.clear();
        assert_eq!(note_local(&book, &local, 300).episodes, book.episodes);
    }

    #[test]
    fn the_later_change_wins_and_there_beats_gone_at_once() {
        let ours = Book { stations: vec![StationEntry { url: "a".into(), name: "a".into(), changed: 100, gone: true, ..Default::default() }], ..Default::default() };
        let theirs = Book { stations: vec![StationEntry { url: "a".into(), name: "a".into(), changed: 100, codec: "aac".into(), ..Default::default() }], ..Default::default() };
        let merged = merge(&ours, &theirs, 200);
        assert!(!merged.stations[0].gone);
        let later = Book { stations: vec![StationEntry { url: "a".into(), changed: 300, gone: true, ..Default::default() }], ..Default::default() };
        assert!(merge(&theirs, &later, 300).stations[0].gone);
    }

    #[test]
    fn an_empty_field_from_the_file_overwrites_nothing() {
        let ours = Book { stations: vec![StationEntry { url: "a".into(), name: "fip".into(), changed: 100, codec: "aac".into(), bitrate: 192, ..Default::default() }], ..Default::default() };
        let theirs = Book { stations: vec![StationEntry { url: "a".into(), name: "fip!".into(), changed: 200, ..Default::default() }], ..Default::default() };
        let merged = merge(&ours, &theirs, 200);
        assert_eq!((merged.stations[0].name.as_str(), merged.stations[0].codec.as_str(), merged.stations[0].bitrate), ("fip!", "aac", 192));
    }

    #[test]
    fn the_order_of_the_side_that_ordered_last_and_the_rest_after() {
        let entry = |url: &str| StationEntry { url: url.into(), name: url.into(), changed: 1, ..Default::default() };
        let ours = Book { order: 10, stations: vec![entry("a"), entry("b"), entry("c")], ..Default::default() };
        let theirs = Book { order: 20, stations: vec![entry("b"), entry("a"), entry("d")], ..Default::default() };
        let merged = merge(&ours, &theirs, 30);
        let urls: Vec<&str> = merged.stations.iter().map(|s| s.url.as_str()).collect();
        assert_eq!(urls, ["b", "a", "d", "c"]);
        assert_eq!(merged.order, 20);
    }

    #[test]
    fn songs_kept_and_let_go_of_go_both_ways() {
        let song = |title: &str, at: &str| Song { artist: "a".into(), title: title.into(), station: "fip".into(), at: at.into() };
        let book = note_local(&Book::default(), &Local { songs: vec![song("one", "2026-11-27 10:00")], ..Default::default() }, 100);
        assert_eq!(book.songs.len(), 1);
        assert_eq!(book.songs[0].changed, 100);
        let let_go = note_local(&book, &Local::default(), 200);
        assert!(let_go.songs[0].gone);
        let theirs = Book { songs: vec![SongEntry::of(&song("one", "2026-11-27 10:00"), 100), SongEntry::of(&song("two", "2026-11-27 11:00"), 150)], ..Default::default() };
        let merged = merge(&let_go, &theirs, 300);
        let kept: Vec<&str> = merged.songs.iter().filter(|s| !s.gone).map(|s| s.title.as_str()).collect();
        assert_eq!(kept, ["two"]);
        let again = Book { songs: vec![SongEntry::of(&song("one", "2026-11-27 12:00"), 400)], ..Default::default() };
        let merged = merge(&merged, &again, 500);
        let kept: Vec<&str> = merged.songs.iter().filter(|s| !s.gone).map(|s| s.title.as_str()).collect();
        assert_eq!(kept, ["one", "two"]);
    }

    #[test]
    fn episodes_go_whole_and_old_gravestones_go() {
        let ours = Book { episodes: vec![EpisodeEntry { audio: "e".into(), place: 600, heard: false, changed: 100 }], ..Default::default() };
        let theirs = Book { episodes: vec![EpisodeEntry { audio: "e".into(), place: 0, heard: true, changed: 200 }], ..Default::default() };
        assert!(merge(&ours, &theirs, 300).episodes[0].heard);
        let old = Book { stations: vec![StationEntry { url: "x".into(), changed: 1, gone: true, ..Default::default() }], ..Default::default() };
        assert!(merge(&old, &Book::default(), 1 + 200 * 86_400).stations.is_empty());
    }

    #[test]
    fn the_file_reads_back_what_was_written() {
        let book = Book {
            order: 7,
            stations: vec![
                StationEntry { url: "https://a/\"fip\"".into(), name: "fip".into(), changed: 5, codec: "AAC".into(), bitrate: 192, ..Default::default() },
                StationEntry { url: "https://b".into(), changed: 3, gone: true, ..Default::default() },
            ],
            shows: vec![ShowEntry { feed: "https://f".into(), title: "the daily".into(), changed: 4, author: "nyt".into(), ..Default::default() }],
            episodes: vec![EpisodeEntry { audio: "https://e.mp3".into(), place: 1312, heard: false, changed: 6 }],
            songs: vec![
                SongEntry { artist: "nina simone".into(), title: "sinnerman".into(), changed: 8, station: "fip".into(), at: "2026-11-27 21:30".into(), ..Default::default() },
                SongEntry { artist: String::new(), title: "the show".into(), changed: 2, gone: true, ..Default::default() },
            ],
            phone: PhoneHas { changed: 10, has: BTreeMap::from([("0123abcd".into(), "4567-1764000000".into()), ("ffee".into(), "1-2".into())]) },
        };
        let text = write(&book, "mac", 9);
        assert_eq!(parse(&text), Ok(book));
    }

    #[test]
    fn what_the_phone_holds_goes_by_its_latest_word_and_is_carried_through() {
        let said = |changed: i64, key: &str| Book { phone: PhoneHas { changed, has: BTreeMap::from([(key.into(), "1-1".into())]) }, ..Default::default() };
        assert_eq!(merge(&said(5, "old"), &said(9, "new"), 100).phone, said(9, "new").phone);
        assert_eq!(merge(&said(9, "mine"), &said(5, "theirs"), 100).phone, said(9, "mine").phone);
        let noted = note_local(&said(9, "kept"), &Local::default(), 100);
        assert_eq!(noted.phone, said(9, "kept").phone);
        let phone = parse(r#"{"format":1,"iphone":{"changed":1795922285,"has":{"k1":"100-2","k2":"7-9"}}}"#).unwrap().phone;
        assert_eq!(phone.changed, 1_795_922_285);
        assert_eq!(phone.has.get("k1").map(String::as_str), Some("100-2"));
        assert_eq!(phone.has.len(), 2);
        assert_eq!(parse("{\"format\": 1}").unwrap().phone, PhoneHas::default());
    }

    #[test]
    fn a_newer_or_broken_file_is_not_used() {
        assert_eq!(parse("{\"format\": 2}"), Err(Problem::Newer));
        assert_eq!(parse("{\"format\": 1, \"stations\": "), Err(Problem::Unreadable));
        assert_eq!(parse("{\"format\": 1}"), Ok(Book::default()), "everything but the format may be missing");
    }

    #[test]
    fn the_iphones_file_reads() {
        let text = r#"{"format":1,"written":1764230000,"by":"iphone","stations":{"order":1764229000,"kept":[{"url":"https://icecast.radiofrance.fr/fip-hifi.aac","name":"fip","changed":1764228000,"favicon":"https://x/fip.png"}],"gone":[{"url":"https://old","changed":1764100000}]},"podcasts":{"followed":[{"feed":"https://f.xml","title":"t","changed":1764228000}],"gone":[]},"episodes":[{"audio":"https://e.mp3","place":1312,"heard":false,"changed":1764228500},{"audio":"https://d.mp3","place":0,"heard":true,"changed":1}]}"#;
        let book = parse(text).unwrap();
        assert_eq!(book.order, 1_764_229_000);
        assert_eq!(book.stations.len(), 2);
        assert!(book.stations[1].gone);
        assert_eq!(book.shows[0].title, "t");
        assert!(book.episodes[1].heard);
    }
}

/// A whole look, against files of its own: run alone, as it moves `HOME`
/// (`cargo test sync::whole -- --ignored --test-threads=1`).
#[cfg(test)]
mod whole {
    use super::*;

    #[test]
    #[ignore = "moves HOME; run alone"]
    fn a_whole_look_with_the_iphone() {
        let home = std::env::temp_dir().join(format!("kessler-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        unsafe { std::env::set_var("HOME", &home) };
        std::env::set_var("XDG_CONFIG_HOME", home.join(".config"));
        let dir = crate::config::Config::config_dir();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("radio.toml"), "[[station]]\nname = \"nts 1\"\nurl = \"https://nts\"\ncodec = \"MP3\"\n").unwrap();
        let mut kept = Kept::default();
        kept.follow(&Show { title: "mac show".into(), feed: "https://mac.xml".into(), ..Default::default() });
        kept.fetched.push(crate::podcast::Fetched { id: "guid-1".into(), url: "https://mac/1.mp3".into(), show: kept.show[0].clone(), ..Default::default() });
        kept.left.push(crate::podcast::Left { id: "guid-1".into(), at: 300.0, done: false });
        kept.write();
        let folder = home.join("icloud");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(FILE), r#"{"format":1,"written":5,"by":"iphone","stations":{"order":5,"kept":[{"url":"https://fip","name":"fip","changed":5}],"gone":[]},"podcasts":{"followed":[{"feed":"https://phone.xml","title":"phone show","changed":5}],"gone":[]},"episodes":[{"audio":"https://mac/1.mp3","place":900,"heard":false,"changed":1}]}"#).unwrap();

        assert_eq!(run(&folder), Ok(true));
        let stations: Vec<String> = crate::radio::kept_stations().into_iter().map(|s| s.name).collect();
        assert_eq!(stations, ["nts 1", "fip"]);
        let kept = Kept::read();
        assert!(kept.follows("https://mac.xml") && kept.follows("https://phone.xml"));
        assert_eq!(kept.left("guid-1").map(|l| l.at), Some(300.0), "the mac's place is newer than the phone's seeded one");
        let file = parse(&std::fs::read_to_string(folder.join(FILE)).unwrap()).unwrap();
        assert_eq!(file.stations.iter().filter(|s| !s.gone).count(), 2);
        assert_eq!(file.episodes[0].place, 300);
        assert_eq!(run(&folder), Ok(false));
        let later = chrono::Utc::now().timestamp() + 10;
        let text = std::fs::read_to_string(folder.join(FILE)).unwrap().replace("\"gone\": []", &format!("\"gone\": [{{ \"url\": \"https://fip\", \"changed\": {later} }}]"));
        std::fs::write(folder.join(FILE), text).unwrap();
        assert_eq!(run(&folder), Ok(true));
        let stations: Vec<String> = crate::radio::kept_stations().into_iter().map(|s| s.name).collect();
        assert_eq!(stations, ["nts 1"]);
        let _ = std::fs::remove_dir_all(&home);
    }
}
