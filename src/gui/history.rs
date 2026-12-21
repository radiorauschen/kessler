//! What was heard, and when: each track, episode and station once a day,
//! with how long it sounded — under menü → daten → hörverlauf.
//!
//! Kept on this computer only, in `hoerverlauf.toml` beside the library's
//! other files: never in the abgleich, never told anywhere. Switched off in
//! the menu it notes nothing more, and it can be emptied there. Only what
//! really sounds counts, as for the time heard under „über"; something
//! skipped after a few seconds is not noted at all.

use std::path::PathBuf;

use chrono::{Local, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};

/// How long something must sound in a day before it is noted, in seconds.
pub const LEAST: f64 = 30.0;

/// How many entries are kept at most; the oldest go first.
const MOST: usize = 5000;

/// How many days back entries are kept.
const KEPT_DAYS: i64 = 366;

/// How long a frame may count at most: a window asleep for a while, then
/// woken, would otherwise add the whole sleep.
const MOST_A_FRAME: f64 = 2.0;

/// How often what was counted goes to disk, in seconds.
const SAVE_EVERY: f64 = 60.0;

/// What sounded, as much of it as the list needs to say and to find it again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Heard {
    /// A track of the library, by its id and as it was tagged then; `filed`
    /// is the name it is filed under, to find it in the columns again.
    Track {
        id: i64,
        title: String,
        artist: String,
        album: String,
        #[serde(default)]
        filed: String,
    },
    /// A podcast's episode, by the file it plays from.
    Episode { title: String, show: String, path: String },
    /// A station, by its stream's address.
    Station { name: String, url: String },
}

impl Heard {
    /// What makes two of them the same thing.
    pub fn key(&self) -> String {
        match self {
            Heard::Track { id, .. } => format!("t:{id}"),
            Heard::Episode { path, .. } => format!("e:{path}"),
            Heard::Station { url, .. } => format!("s:{url}"),
        }
    }

    /// The first line: the title, or the station's name.
    pub fn title(&self) -> &str {
        match self {
            Heard::Track { title, .. } | Heard::Episode { title, .. } => title,
            Heard::Station { name, .. } => name,
        }
    }

    /// The second: who made it, and from which record or show.
    pub fn who(&self) -> String {
        match self {
            Heard::Track { artist, album, .. } => {
                [artist.as_str(), album.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ")
            }
            Heard::Episode { show, .. } => show.clone(),
            Heard::Station { .. } => String::new(),
        }
    }

    /// What it is, in the word the views have for it.
    pub fn kind(&self) -> &'static str {
        match self {
            Heard::Track { .. } => "musik",
            Heard::Episode { .. } => "podcast",
            Heard::Station { .. } => "radio",
        }
    }
}

/// One thing heard on one day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub heard: Heard,
    /// The day, `YYYY-MM-DD`: one entry per thing a day.
    pub day: String,
    /// When it was last heard that day, in seconds since 1970, for the order
    /// of the list.
    pub last: i64,
    /// How long it sounded that day.
    pub seconds: f64,
}

/// The file as it is written.
#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    entry: Vec<Entry>,
}

fn path() -> PathBuf {
    crate::config::Config::data_dir().join("hoerverlauf.toml")
}

pub struct History {
    entries: Vec<Entry>,
    /// Read from the file only when first needed: counting does not need
    /// the list until something has sounded long enough.
    read: bool,
    last_tick: Option<std::time::Instant>,
    unsaved: f64,
    /// What sounds now, counted before it is long enough to be noted.
    pending: Option<(String, f64)>,
    /// Where it is kept; elsewhere in the tests.
    file: PathBuf,
    /// Counted up with every change to the list, so that what is shown of
    /// it is laid out again only then.
    revision: u64,
    /// The write under way: the next one, and forgetting, wait for it, so
    /// that an older state never lands on top of a newer one.
    writing: Option<std::thread::JoinHandle<()>>,
}

impl Default for History {
    fn default() -> Self {
        Self::at(path())
    }
}

impl History {
    fn at(file: PathBuf) -> Self {
        Self { entries: Vec::new(), read: false, last_tick: None, unsaved: 0.0, pending: None, file, revision: 0, writing: None }
    }

    /// Once a frame: `on` is whether it notes at all, `sounding` what sounds
    /// now, if anything.
    pub fn tick(&mut self, on: bool, sounding: Option<Heard>) {
        let now = std::time::Instant::now();
        let since = self.last_tick.map(|at| now.duration_since(at).as_secs_f64().min(MOST_A_FRAME));
        self.last_tick = sounding.as_ref().map(|_| now);
        let (true, Some(sounding), Some(since)) = (on, sounding, since) else {
            return;
        };
        if since <= 0.0 {
            return;
        }
        self.add(sounding, since, Local::now().timestamp());
    }

    /// `secs` more of `heard`, at `at`.
    fn add(&mut self, heard: Heard, secs: f64, at: i64) {
        self.load();
        let key = heard.key();
        let day = day_of(at);
        if let Some(entry) = self.entries.iter_mut().find(|e| e.day == day && e.heard.key() == key) {
            let minute = (entry.seconds / 60.0) as u64;
            entry.seconds += secs;
            entry.last = at;
            if (entry.seconds / 60.0) as u64 != minute {
                self.revision += 1;
            }
            if entry.heard != heard {
                entry.heard = heard;
                self.revision += 1;
            }
        } else {
            let counted = match &self.pending {
                Some((pending, s)) if *pending == key => s + secs,
                _ => secs,
            };
            if counted < LEAST {
                self.pending = Some((key, counted));
                return;
            }
            self.pending = None;
            self.revision += 1;
            self.entries.push(Entry { heard, day, last: at, seconds: counted });
            self.trim(at);
        }
        self.unsaved += secs;
        if self.unsaved >= SAVE_EVERY {
            self.save();
        }
    }

    /// The entries, the latest heard first.
    pub fn latest(&mut self) -> Vec<Entry> {
        self.load();
        let mut entries = self.entries.clone();
        entries.sort_by_key(|e| std::cmp::Reverse(e.last));
        entries
    }

    /// How many there are.
    pub fn count(&mut self) -> usize {
        self.load();
        self.entries.len()
    }

    /// Which state of the list this is.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Everything gone, at once on disk too.
    pub fn forget(&mut self) {
        self.revision += 1;
        self.entries.clear();
        self.pending = None;
        self.read = true;
        self.unsaved = 0.0;
        self.settle();
        let _ = std::fs::remove_file(&self.file);
    }

    fn load(&mut self) {
        if self.read {
            return;
        }
        self.read = true;
        self.revision += 1;
        let Some(file) = std::fs::read_to_string(&self.file).ok().and_then(|t| toml::from_str::<File>(&t).ok()) else {
            return;
        };
        let now = Local::now().timestamp();
        self.entries = file
            .entry
            .into_iter()
            .filter(|e| e.last <= now + 86_400 && e.seconds.is_finite() && e.seconds >= 0.0)
            .collect();
        self.trim(now);
    }

    fn trim(&mut self, now: i64) {
        let oldest = now - KEPT_DAYS * 86_400;
        self.entries.retain(|e| e.last >= oldest);
        if self.entries.len() > MOST {
            self.entries.sort_by_key(|e| std::cmp::Reverse(e.last));
            self.entries.truncate(MOST);
        }
    }

    /// What was counted, to disk on a thread of its own; `wait` for the
    /// way out, when there is no later to write it in.
    fn write(&mut self, wait: bool) {
        if self.unsaved <= 0.0 || !self.read {
            return;
        }
        self.unsaved = 0.0;
        let file = File { entry: self.entries.clone() };
        let to = self.file.clone();
        let before = self.writing.take();
        let job = move || {
            if let Some(before) = before {
                let _ = before.join();
            }
            let Ok(text) = toml::to_string(&file) else { return };
            if let Some(dir) = to.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let beside = to.with_extension("toml.neu");
            if std::fs::write(&beside, text).is_ok() {
                let _ = std::fs::rename(&beside, &to);
            }
        };
        if wait {
            job();
        } else {
            self.writing = Some(std::thread::spawn(job));
        }
    }

    pub fn save(&mut self) {
        self.write(false);
    }

    /// On the way out: written before the program goes.
    pub fn save_now(&mut self) {
        self.write(true);
        self.settle();
    }

    /// Until the write under way, if any, is on disk.
    fn settle(&mut self) {
        if let Some(writing) = self.writing.take() {
            let _ = writing.join();
        }
    }
}

/// The day of `at`, as the entries keep it.
fn day_of(at: i64) -> String {
    Local
        .timestamp_opt(at, 0)
        .single()
        .map(|t| t.date_naive())
        .unwrap_or_else(|| Local::now().date_naive())
        .format("%Y-%m-%d")
        .to_string()
}

/// The head an entry stands under: „heute", „gestern", „diese woche",
/// „diesen monat", „älter" — untranslated, as keys.
pub fn age(day: &str, today: NaiveDate) -> &'static str {
    let Ok(day) = NaiveDate::parse_from_str(day, "%Y-%m-%d") else {
        return "älter";
    };
    match (today - day).num_days() {
        0 => "heute",
        1 => "gestern",
        2..=6 => "diese woche",
        7..=30 => "diesen monat",
        _ => "älter",
    }
}

/// The day said as the rest of the window says days, for an entry older
/// than yesterday; nothing for today and yesterday, which its head says.
pub fn day_said(day: &str, today: NaiveDate) -> String {
    match age(day, today) {
        "heute" | "gestern" => String::new(),
        _ => crate::gui::text::day(day, today),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: i64) -> Heard {
        Heard::Track { id, title: format!("titel {id}"), artist: "Äänipää".into(), album: "platte".into(), filed: "Äänipää".into() }
    }

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("kessler-hoerverlauf-{name}-{}.toml", std::process::id()))
    }

    #[test]
    fn noted_only_once_it_has_sounded_long_enough() {
        let mut h = History::at(temp("least"));
        h.read = true;
        let at = Local::now().timestamp();
        h.add(track(1), LEAST - 1.0, at);
        assert_eq!(h.count(), 0, "a track skipped early is not noted");
        h.add(track(2), 5.0, at);
        h.add(track(1), 2.0, at);
        assert_eq!(h.count(), 0, "another in between starts the count again");
        h.add(track(2), LEAST, at);
        assert_eq!(h.count(), 1);
        h.add(track(2), 10.0, at + 5);
        let latest = h.latest();
        assert_eq!(latest.len(), 1, "one entry per thing a day");
        assert!((latest[0].seconds - (LEAST + 10.0)).abs() < 1e-9);
        assert_eq!(latest[0].last, at + 5);
    }

    #[test]
    fn written_read_back_and_forgotten() {
        let file = temp("write");
        let mut h = History::at(file.clone());
        h.read = true;
        let at = Local::now().timestamp();
        h.add(track(1), LEAST + 1.0, at);
        h.add(Heard::Station { name: "fip".into(), url: "https://fip".into() }, LEAST + 1.0, at + 1);
        h.add(
            Heard::Episode { title: "folge".into(), show: "sendung".into(), path: "/tmp/e.mp3".into() },
            LEAST + 1.0,
            at + 2,
        );
        h.save_now();
        let mut again = History::at(file.clone());
        let latest = again.latest();
        assert_eq!(latest.len(), 3);
        assert_eq!(latest[0].heard.kind(), "podcast", "the latest first");
        assert_eq!(latest[2].heard, track(1));
        again.forget();
        assert!(!file.exists());
        assert_eq!(History::at(file).count(), 0);
    }

    #[test]
    fn a_write_under_way_does_not_bring_back_what_was_forgotten() {
        let file = temp("forget");
        let mut h = History::at(file.clone());
        h.read = true;
        let at = Local::now().timestamp();
        for id in 0..200 {
            h.add(track(id), LEAST + 1.0, at);
            h.unsaved = 1.0;
            h.save();
        }
        h.forget();
        assert!(!file.exists());
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!file.exists());
    }

    #[test]
    fn switched_off_it_notes_nothing() {
        let mut h = History::at(temp("off"));
        h.read = true;
        for _ in 0..3 {
            h.tick(false, Some(track(1)));
            h.last_tick = Some(std::time::Instant::now() - std::time::Duration::from_secs(1));
        }
        assert_eq!(h.count(), 0);
    }

    #[test]
    fn heads_by_age() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        assert_eq!(age("2026-12-20", today), "heute");
        assert_eq!(age("2026-12-19", today), "gestern");
        assert_eq!(age("2026-12-15", today), "diese woche");
        assert_eq!(age("2026-12-01", today), "diesen monat");
        assert_eq!(age("2026-01-01", today), "älter");
        assert_eq!(age("kaputt", today), "älter");
    }
}
