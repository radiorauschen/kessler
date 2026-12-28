//! What kessler keeps on the disk, by kind — under menü → daten.
//!
//! Only shown, never cleared from here: what deletes something stays where
//! it is known what it deletes (the fetched episodes' own row, the lyrics,
//! a station's row). Weighed on a thread of its own, since a library's
//! covers can be many thousands of files.

use std::path::{Path, PathBuf};

/// Files counted and weighed together.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pile {
    pub files: u64,
    pub bytes: u64,
}

impl std::ops::Add for Pile {
    type Output = Pile;
    fn add(self, other: Pile) -> Pile {
        Pile { files: self.files + other.files, bytes: self.bytes + other.bytes }
    }
}

/// Where things lie that depend on the settings, taken on the window's
/// thread and handed to the one that weighs.
#[derive(Debug, Clone)]
pub struct Places {
    pub database: PathBuf,
    pub artwork: PathBuf,
    pub lyrics: PathBuf,
    pub artists: PathBuf,
    pub queue: PathBuf,
    pub scrobbles: PathBuf,
    pub ipod_plays: PathBuf,
    pub config: PathBuf,
    pub data: PathBuf,
    /// How many tracks the library holds, counted by the window's database.
    pub tracks: u64,
}

impl Places {
    pub fn of(config: &crate::config::Config, tracks: u64) -> Self {
        Self {
            database: config.db_path(),
            artwork: config.artwork_dir(),
            lyrics: config.lyrics_dir(),
            artists: config.artists_dir(),
            queue: config.queue_path(),
            scrobbles: config.scrobble_queue_path(),
            ipod_plays: config.ipod_plays_path(),
            config: crate::config::Config::config_dir(),
            data: crate::config::Config::data_dir(),
            tracks,
        }
    }
}

/// Everything, weighed where it lies.
#[derive(Debug, Clone, Default)]
pub struct Weighed {
    pub database: Pile,
    pub artwork: Pile,
    pub lyrics: Pile,
    pub queue: Pile,
    pub episodes: Pile,
    pub feeds: Pile,
    pub podcast_pictures: Pile,
    pub podcast_places: Pile,
    pub stations: Pile,
    pub station_abouts: Pile,
    pub station_pictures: Pile,
    pub programmes: Pile,
    pub radio_heard: Pile,
    pub artists: Pile,
    pub history: Pile,
    pub settings: Pile,
    pub scrobbles: Pile,
    pub tracks: u64,
    /// How many stations are kept, from the radio's own file.
    pub stations_kept: usize,
    /// The songs kept from the radio, the newest first, as the file has them.
    pub songs: Vec<crate::radio::Song>,
    /// Everyone something is known about, by name, with the few facts the
    /// list says under each.
    pub known: Vec<Known>,
}

/// One artist something is known about: the name it was looked up by, and
/// what stands under it in the list.
#[derive(Debug, Clone, Default)]
pub struct Known {
    pub name: String,
    pub kind: String,
    pub origin: String,
    pub active: String,
    pub style: String,
}

/// Every artist's file in `dir`, read for their names and facts, in the
/// order the artist column has them.
fn known_in(dir: &Path) -> Vec<Known> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut known: Vec<Known> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "toml"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|text| toml::from_str::<crate::library::artistinfo::ArtistInfo>(&text).ok())
        .filter(|info| !info.name.trim().is_empty())
        .map(|info| Known {
            kind: info.found.kind.clone(),
            origin: info.origin().to_string(),
            active: info.active().to_string(),
            style: info.style(),
            name: info.name,
        })
        .collect();
    known.sort_by_cached_key(|k| crate::db::shelf_key(&k.name));
    known.dedup_by(|a, b| crate::db::sort_key(&a.name) == crate::db::sort_key(&b.name));
    known
}

/// Which list the sheet over the window shows, opened from „daten".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataSheet {
    History,
    Songs,
    Artists,
}

/// What the sheet shows: which list, what was asked, of which state of
/// it, every line, and which of them answer.
pub struct Shown {
    pub sheet: DataSheet,
    pub asked: String,
    pub revision: u64,
    pub lines: std::sync::Arc<Vec<Line>>,
    pub answers: std::sync::Arc<Vec<bool>>,
}

/// What a click on a line of the sheet does.
#[derive(Debug, Clone, PartialEq)]
pub enum Opens {
    Heard(crate::gui::history::Heard),
    /// The artist's column, on this name.
    Artist(String),
}

/// One line of the sheet: its title, under it small what it is, the head
/// it stands under, and what a click on it does.
#[derive(Debug, Clone)]
pub struct Line {
    pub head: String,
    pub title: String,
    pub small: String,
    pub opens: Option<Opens>,
}

impl Line {
    /// Whether it answers what was typed: every word of it in the title or
    /// the small line, letters folded, so „aan" finds „äänipää".
    pub fn answers(&self, words: &[String]) -> bool {
        if words.is_empty() {
            return true;
        }
        let said = crate::db::sort_key(&format!("{} {}", self.title, self.small));
        words.iter().all(|w| said.contains(w.as_str()))
    }
}

/// The words typed, folded as the lines are.
pub fn asked_words(asked: &str) -> Vec<String> {
    asked.split_whitespace().map(crate::db::sort_key).filter(|w| !w.is_empty()).collect()
}

/// The songs kept, as lines: the title, under it who sings it, the station
/// and the day; under „heute", „gestern" … by when they were kept.
pub fn song_lines(songs: &[crate::radio::Song], today: chrono::NaiveDate) -> Vec<Line> {
    songs
        .iter()
        .map(|song| {
            let day = song.at.get(..10).unwrap_or("");
            let head = crate::lang::t(crate::gui::history::age(day, today)).to_string();
            let small = [song.artist.clone(), song.station.clone(), crate::gui::history::day_said(day, today)]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(crate::gui::text::dot());
            let opens = (!song.artist.trim().is_empty()).then(|| Opens::Artist(song.artist.clone()));
            Line { head, title: song.title.clone(), small, opens }
        })
        .collect()
}

/// Everyone known about, as lines under the register's letters: the name,
/// under it what they are, where from, when, in which style.
pub fn known_lines(known: &[Known]) -> Vec<Line> {
    known
        .iter()
        .map(|k| {
            let letter = crate::db::shelf_key(&k.name).1.chars().next().filter(|c| c.is_alphabetic());
            let head = match letter {
                Some(c) => c.to_lowercase().collect::<String>(),
                None => tr!("andere").to_string(),
            };
            let small = [crate::lang::t(&k.kind).to_string(), k.origin.clone(), k.active.clone(), k.style.clone()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(crate::gui::text::dot());
            Line { head, title: k.name.clone(), small, opens: Some(Opens::Artist(k.name.clone())) }
        })
        .collect()
}

/// The hörverlauf's entries, as lines: the title, under it who made it,
/// what it is, the day where its head does not say it, and how long.
pub fn heard_lines(entries: &[crate::gui::history::Entry], today: chrono::NaiveDate) -> Vec<Line> {
    entries
        .iter()
        .map(|e| {
            let minutes = (e.seconds / 60.0).round().max(1.0) as u64;
            let small = [
                e.heard.who(),
                crate::lang::t(e.heard.kind()).to_string(),
                crate::gui::history::day_said(&e.day, today),
                tr!("{} min", minutes),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(crate::gui::text::dot());
            Line {
                head: crate::lang::t(crate::gui::history::age(&e.day, today)).to_string(),
                title: e.heard.title().to_string(),
                small,
                opens: Some(Opens::Heard(e.heard.clone())),
            }
        })
        .collect()
}

impl Weighed {
    pub fn total(&self) -> u64 {
        [
            self.database,
            self.artwork,
            self.lyrics,
            self.queue,
            self.episodes,
            self.feeds,
            self.podcast_pictures,
            self.podcast_places,
            self.stations,
            self.station_abouts,
            self.station_pictures,
            self.programmes,
            self.radio_heard,
            self.artists,
            self.history,
            self.settings,
            self.scrobbles,
        ]
        .iter()
        .map(|p| p.bytes)
        .sum()
    }

    /// Weigh it all now — slow, so on a thread of its own.
    pub fn now(places: &Places) -> Self {
        let c = |name: &str| places.config.join(name);
        let d = |name: &str| places.data.join(name);
        let mut db = places.database.clone().into_os_string();
        db.push("-wal");
        let wal = PathBuf::from(db);
        let mut db = places.database.clone().into_os_string();
        db.push("-shm");
        let shm = PathBuf::from(db);
        let artists = pile(&places.artists);
        Weighed {
            database: pile(&places.database) + pile(&wal) + pile(&shm),
            artwork: pile(&places.artwork),
            lyrics: pile(&places.lyrics),
            queue: pile(&places.queue),
            episodes: pile(&crate::podcast::cache_dir()),
            feeds: pile(&d("podcast-feeds")) + pile(&d("feed-headers")),
            podcast_pictures: pile(&d("podcast-art")),
            podcast_places: pile(&c("podcasts.toml")),
            stations: pile(&c("radio.toml")),
            station_abouts: pile(&c("radio-about")),
            station_pictures: pile(&c("radio-logos")) + pile(&c("radio-covers")),
            programmes: pile(&c("radio-shows")),
            radio_heard: pile(&c("radio-heard.toml")) + pile(&c("radio-tuned.toml")),
            artists,
            history: pile(&d("hoerverlauf.toml")),
            settings: pile(&c("config.toml")) + pile(&c("gehoert.toml")) + pile(&c("sync.toml")),
            scrobbles: pile(&places.scrobbles) + pile(&places.ipod_plays),
            tracks: places.tracks,
            stations_kept: crate::radio::kept_stations().len(),
            songs: crate::radio::kept_songs(),
            known: known_in(&places.artists),
        }
    }
}

/// Weigh on a thread of its own; the answer comes on the channel.
pub fn weigh(places: Places) -> std::sync::mpsc::Receiver<Weighed> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("daten wiegen".into())
        .spawn(move || {
            let _ = tx.send(Weighed::now(&places));
        })
        .ok();
    rx
}

/// A file's size, or a folder's files and their sizes, all the way down.
pub fn pile(path: &Path) -> Pile {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Pile::default();
    };
    if meta.is_file() {
        return Pile { files: 1, bytes: meta.len() };
    }
    if !meta.is_dir() {
        return Pile::default();
    }
    let mut pile = Pile::default();
    let mut folders = vec![path.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() {
                pile.files += 1;
                pile.bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    pile
}

/// How much, as the menu says sizes elsewhere — „84.2 mb" — and „leer"
/// for nothing.
pub fn size(bytes: u64) -> String {
    let b = bytes as f64;
    match bytes {
        0 => tr!("leer").to_string(),
        1..=999 => format!("{bytes} b"),
        1_000..=999_999 => format!("{:.0} kb", b / 1e3),
        1_000_000..=999_999_999 => format!("{:.1} mb", b / 1e6),
        _ => format!("{:.2} gb", b / 1e9),
    }
}

/// A count and its size, in one answer: „1.204 bilder · 84.2 mb".
pub fn said(pile: Pile, counted: &str) -> String {
    if pile.files == 0 {
        counted.to_string()
    } else {
        format!("{counted} · {}", size(pile.bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_weighed_all_the_way_down() {
        let dir = std::env::temp_dir().join(format!("kessler-daten-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("unten")).unwrap();
        std::fs::write(dir.join("a"), [0u8; 10]).unwrap();
        std::fs::write(dir.join("unten").join("b"), [0u8; 5]).unwrap();
        assert_eq!(pile(&dir), Pile { files: 2, bytes: 15 });
        assert_eq!(pile(&dir.join("a")), Pile { files: 1, bytes: 10 });
        assert_eq!(pile(&dir.join("nicht da")), Pile::default());
        assert_eq!(size(15), "15 b");
        assert_eq!(size(84_200_000), "84.2 mb");
        assert_eq!(size(1_500_000_000), "1.50 gb");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lines_found_by_any_word_folded() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let songs = vec![crate::radio::Song {
            artist: "Äänipää".into(),
            title: "Through a Pre-Memory".into(),
            station: "NTS 1".into(),
            at: "2026-12-19 21:04".into(),
        }];
        let lines = song_lines(&songs, today);
        assert!(lines[0].answers(&asked_words("aanipaa nts")));
        assert!(!lines[0].answers(&asked_words("fip")));
        assert_eq!(lines[0].opens, Some(Opens::Artist("Äänipää".into())));
        let known = vec![
            Known { name: "Coil".into(), kind: "gruppe".into(), ..Known::default() },
            Known { name: "(((Microwaves)))".into(), ..Known::default() },
        ];
        let lines = known_lines(&known);
        assert_eq!(lines[0].head, "c");
        assert_eq!(lines[1].head, "m", "what comes before the first letter is left aside");
        assert!(lines[0].answers(&asked_words("")));
    }
}
