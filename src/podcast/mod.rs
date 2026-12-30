//! Podcasts, built as the radio is: asleep until the window opens them, nothing
//! read, held or fetched before, and all of it in this folder and its one
//! column, so that it can go again as easily as it came.
//!
//! A search asks Apple's podcast directory (the iTunes Search API: free, no
//! key), a feed is read from its RSS (see [`feed`]), and an episode is fetched
//! whole into a cache before it plays — then it is a file like any other, which
//! can be skipped through and taken up again where it was left. Everything goes
//! through curl, as everything else in kessler reaches the network.
//!
//! What is kept: the podcasts followed and where each episode was left, in
//! `podcasts.toml` beside the settings; the episodes fetched, in a folder of
//! their own beside the library, until they are listened to or let go of.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;

use serde::{Deserialize, Serialize};

pub mod feed;
pub mod marks;
pub mod query;

pub use feed::{Chapter, Episode, Feed};

/// A podcast: what it is called, who makes it, where its feed is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Show {
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// Its RSS feed: what tells one from another.
    pub feed: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub artwork: String,
}

/// Where an episode was left: how far in, and whether it was heard to the
/// end.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Left {
    /// The episode's [`Episode::id`].
    pub id: String,
    pub at: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
}

/// What `podcasts.toml` holds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    #[serde(default)]
    pub show: Vec<Show>,
    #[serde(default)]
    pub left: Vec<Left>,
    /// The episodes fetched, so that „geladen" can list them whether their
    /// podcast is still followed or not.
    #[serde(default)]
    pub fetched: Vec<Fetched>,
    /// The episodes fetched by hand to have them („herunterladen"), by their sound's
    /// address: heard, or older than „löschen nach" says, their
    /// files stay; only deleting or archiving them lets them go.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<String>,
    /// The episodes archived, by [`Episode::id`]: greyed in the lists, or not
    /// shown there.
    #[serde(default)]
    pub archived: Vec<String>,
    /// The podcasts' own queue: what plays once the episode playing is heard to
    /// its end, in order.
    #[serde(default)]
    pub queue: Vec<Fetched>,
    /// What the queue has played, oldest first: shown faint above the
    /// episode playing, as the music's queue keeps its played rows — an
    /// episode heard to its end, or only begun before another was put on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spent: Vec<Fetched>,
    /// When the podcasts were last looked at, in seconds since 1970: episodes
    /// out since then are new.
    #[serde(default)]
    pub seen_at: i64,
    /// When each podcast was followed, by its feed, in seconds since 1970:
    /// „offen" reaches back to then. One followed before this was kept reaches
    /// back [`OPEN_UNKNOWN_DAYS`].
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub followed_at: std::collections::BTreeMap<String, i64>,
    /// The episodes kept on purpose — „merken": listed under „gemerkt", whether
    /// their podcast is followed or not, and never archived or let go of by
    /// themselves.
    #[serde(default)]
    pub starred: Vec<Fetched>,
    /// Whether what was heard before heard came to mean archived too has
    /// been archived with it — once, so an episode taken back stays back.
    #[serde(default)]
    pub heard_archived: bool,
}

/// An episode fetched into the cache: enough of it to list and play it
/// again without its feed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fetched {
    pub id: String,
    pub title: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub published: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chapters_url: String,
    /// Its own picture's address, where it has one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub artwork: String,
    pub show: Show,
}

impl Fetched {
    /// `episode` of `show`, as it is written down.
    pub fn of(episode: &Episode, show: &Show) -> Fetched {
        Fetched {
            id: episode.id.clone(),
            title: episode.title.clone(),
            url: episode.url.clone(),
            published: episode.published.clone(),
            seconds: episode.seconds,
            chapters_url: episode.chapters_url.clone(),
            artwork: episode.artwork.clone(),
            show: show.clone(),
        }
    }

    /// The episode written down, and its podcast.
    pub fn episode(&self) -> (Episode, Show) {
        let episode = Episode {
            id: self.id.clone(),
            title: self.title.clone(),
            url: self.url.clone(),
            published: self.published.clone(),
            seconds: self.seconds,
            chapters_url: self.chapters_url.clone(),
            artwork: self.artwork.clone(),
            at: date_of(&self.published).map_or(0, |d| d.timestamp()),
            ..Default::default()
        };
        (episode, self.show.clone())
    }
}

/// How far back „offen" reaches for a podcast followed before kessler
/// noted when.
pub const OPEN_UNKNOWN_DAYS: i64 = 30;

/// How many played episodes the queue keeps above the one playing.
const SPENT_KEPT: usize = 50;

/// How many places left are kept: the newest, the oldest let go of.
const LEFT_KEPT: usize = 500;

/// Within this much of its end an episode counts as heard.
const DONE_WITHIN_SECS: f64 = 30.0;

impl Kept {
    /// What `podcasts.toml` holds. A file that is there but cannot be read is
    /// put aside first, as `podcasts.toml.unlesbar-<time>`: until then it was
    /// taken for an empty one, and the next write put an empty one in its
    /// place — the podcasts followed, the places left, the episodes fetched,
    /// all gone.
    ///
    /// Read once and then held: as long as the file is the one last read or
    /// written here (by its time and length), the copy held is handed out
    /// instead of reading and parsing it again — the place of the episode
    /// playing is noted every few seconds, and a file of thousands of
    /// archived episodes took a good part of a frame each time.
    pub fn read() -> Kept {
        let path = path();
        if let Some(kept) = held::get(&path) {
            return kept;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { return Kept::default() };
        match toml::from_str::<Kept>(&text) {
            Ok(mut kept) => {
                kept.once_each();
                kept.plain_names();
                if !kept.heard_archived {
                    let heard: Vec<String> = kept.left.iter().filter(|l| l.done).map(|l| l.id.clone()).collect();
                    for id in heard {
                        kept.put_away(&id);
                    }
                    kept.heard_archived = true;
                }
                held::read(&path, &kept);
                kept
            }
            Err(e) => {
                let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                let aside = path.with_extension(format!("toml.unlesbar-{stamp}"));
                tracing::warn!("podcasts.toml cannot be read ({e}); kept as {}", aside.display());
                let _ = std::fs::write(&aside, &text);
                Kept::default()
            }
        }
    }

    /// Written whole beside it first, then put in its place, so no read ever
    /// finds it half written. Waits until it is on disk.
    pub fn write(&self) {
        held::write(path(), self.clone(), true);
    }

    /// Written as [`Self::write`] does, but on the writing thread, without
    /// waiting: for the place of the episode playing, noted every few
    /// seconds. What is read meanwhile is this, and later writes come after
    /// it.
    pub fn write_soon(&self) {
        held::write(path(), self.clone(), false);
    }

    /// Read, with the count of writes the copy is from: for
    /// [`Self::write_if_unchanged`].
    pub fn read_counted() -> (Kept, u64) {
        let mut seen = held::generation();
        let mut kept = Kept::read();
        for _ in 0..5 {
            let now = held::generation();
            if now == seen {
                break;
            }
            seen = now;
            kept = Kept::read();
        }
        (kept, seen)
    }

    /// Written as [`Self::write`] does, but only if nothing else was written
    /// since the copy was read with [`Self::read_counted`]: a matching run on
    /// its own thread would otherwise put back what the window wrote
    /// meanwhile — a place, an episode archived. Whether it was written.
    pub fn write_if_unchanged(&self, seen: u64) -> bool {
        held::write_unless_newer(path(), self.clone(), seen)
    }

    /// Every write handed over is on disk once this returns: on the way out.
    pub fn flush() {
        held::flush();
    }

    pub fn follows(&self, feed: &str) -> bool {
        self.show.iter().any(|s| s.feed == feed)
    }

    /// Follow `show`, or let it go when it is followed already. Whether it is
    /// followed now.
    pub fn toggle(&mut self, show: &Show) -> bool {
        if let Some(at) = self.show.iter().position(|s| s.feed == show.feed) {
            self.show.remove(at);
            self.followed_at.remove(&show.feed);
            false
        } else {
            self.follow(show);
            true
        }
    }

    /// Follow `show`, noting since when.
    pub fn follow(&mut self, show: &Show) {
        self.show.push(show.clone());
        self.followed_at.insert(show.feed.clone(), chrono::Utc::now().timestamp());
    }

    /// Call the podcast at `show`'s feed what `show` says, wherever it is
    /// written down: among those followed, and at every episode of it.
    pub fn call(&mut self, show: &Show) {
        for held in self.shows_mut().filter(|held| held.feed == show.feed) {
            if held != show {
                held.clone_from(show);
            }
        }
    }

    /// Every podcast written down: those followed, and the one beside each
    /// episode.
    fn shows_mut(&mut self) -> impl Iterator<Item = &mut Show> {
        let episodes = [&mut self.fetched, &mut self.queue, &mut self.spent, &mut self.starred];
        self.show.iter_mut().chain(episodes.into_iter().flatten().map(|f| &mut f.show))
    }

    /// The names written down as the feeds' are read now
    /// ([`feed::name_of`]): „a &amp; b" is called „a & b".
    fn plain_names(&mut self) {
        let plain = |name: &mut String| {
            if name.contains('&') {
                *name = feed::name_of(name);
            }
        };
        for show in self.shows_mut() {
            plain(&mut show.title);
            plain(&mut show.author);
        }
        for episode in [&mut self.fetched, &mut self.queue, &mut self.spent, &mut self.starred].into_iter().flatten() {
            plain(&mut episode.title);
        }
    }

    /// Since when „offen" counts a podcast's episodes not begun.
    pub fn open_since(&self, feed: &str) -> i64 {
        self.followed_at.get(feed).copied().unwrap_or_else(|| chrono::Utc::now().timestamp() - OPEN_UNKNOWN_DAYS * 86_400)
    }

    /// Whether `episode` of the podcast at `feed` is „offen": begun and not
    /// heard to the end, or not begun and out since the podcast was followed;
    /// never one archived. `left` is the places left, by id.
    pub fn is_open(&self, episode: &Episode, feed: &str, left: &std::collections::HashMap<&str, &Left>, archived: &std::collections::HashSet<&str>) -> bool {
        if archived.contains(episode.id.as_str()) {
            return false;
        }
        match left.get(episode.id.as_str()) {
            Some(l) if l.done => false,
            Some(l) if l.at > 0.0 => true,
            _ => when(episode) >= self.open_since(feed),
        }
    }

    /// Whether `id` was begun and not heard to the end.
    pub fn is_begun(&self, id: &str) -> bool {
        self.left(id).is_some_and(|l| !l.done && l.at > 0.0)
    }

    /// Whether the episode at `url` was fetched by hand to have it.
    pub fn is_held(&self, url: &str) -> bool {
        self.held.iter().any(|h| h == url)
    }

    /// Whether `file` is the file of an episode fetched by hand.
    pub fn holds_file(&self, file: &Path) -> bool {
        self.held.iter().any(|h| cached(h) == file)
    }

    pub fn hold(&mut self, url: &str) {
        if !self.is_held(url) {
            self.held.push(url.to_string());
        }
    }

    pub fn let_go(&mut self, url: &str) {
        self.held.retain(|h| h != url);
    }

    /// Note that `episode` of `show` was fetched.
    pub fn fetched_now(&mut self, episode: &Episode, show: &Show) {
        self.fetched.retain(|f| f.url != episode.url);
        self.fetched.push(Fetched::of(episode, show));
    }

    pub fn is_archived(&self, id: &str) -> bool {
        self.archived.iter().any(|a| a == id)
    }

    /// Archive episode `id`, or take it out of the archive. Whether it is
    /// archived now; archived, it leaves the queue.
    pub fn toggle_archived(&mut self, id: &str) -> bool {
        if self.is_archived(id) {
            self.archived.retain(|a| a != id);
            false
        } else {
            self.archived.push(id.to_string());
            self.queue.retain(|q| q.id != id);
            true
        }
    }

    pub fn is_starred(&self, id: &str) -> bool {
        self.starred.iter().any(|s| s.id == id)
    }

    /// Keep `episode`, or let it go of being kept. Whether it is kept now.
    pub fn toggle_starred(&mut self, episode: &Episode, show: &Show) -> bool {
        if self.is_starred(&episode.id) {
            self.starred.retain(|s| s.id != episode.id);
            false
        } else {
            self.starred.push(Fetched::of(episode, show));
            true
        }
    }

    /// Episode `id` not heard after all: where it was left let go of, and
    /// back in the lists if being heard had put it away — one archived while
    /// unheard stays archived.
    pub fn unheard(&mut self, id: &str) {
        if self.left(id).is_some_and(|l| l.done) {
            self.archived.retain(|a| a != id);
        }
        self.left.retain(|l| l.id != id);
    }

    /// Archived without a word and without leaving the queue: an episode
    /// heard is done with, but the queue moves on from it by itself.
    fn put_away(&mut self, id: &str) {
        if !self.is_archived(id) {
            self.archived.push(id.to_string());
        }
    }

    pub fn is_queued(&self, id: &str) -> bool {
        self.queue.iter().any(|q| q.id == id)
    }

    /// Put `episode` at the end of the podcasts' queue, or take it out.
    /// Whether it is queued now.
    pub fn toggle_queued(&mut self, episode: &Episode, show: &Show) -> bool {
        if self.is_queued(&episode.id) {
            self.queue.retain(|q| q.id != episode.id);
            false
        } else {
            self.spent.retain(|s| s.id != episode.id);
            self.queue.push(Fetched::of(episode, show));
            true
        }
    }

    /// Each episode once in the queue and its played rows: an episode has
    /// one place it was left at, and two rows of it would share it. The
    /// first of each in the queue stays; a played row of one still to come
    /// goes.
    fn once_each(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.queue.retain(|q| seen.insert(q.id.clone()));
        self.spent.retain(|s| !seen.contains(&s.id));
        let mut spent_seen = std::collections::HashSet::new();
        self.spent.retain(|s| spent_seen.insert(s.id.clone()));
    }

    /// Episode `id` heard to its end — and so archived, out of the lists.
    pub fn heard(&mut self, id: &str) {
        self.left.retain(|l| l.id != id);
        self.left.push(Left { id: id.to_string(), at: 0.0, done: true });
        self.put_away(id);
    }

    /// The episodes fetched whose files are still there, the newest first.
    pub fn fetched_episodes(&self) -> Vec<(Episode, Show)> {
        let mut all: Vec<(Episode, Show)> = self
            .fetched
            .iter()
            .filter(|f| cached(&f.url).is_file())
            .map(Fetched::episode)
            .collect();
        all.sort_by_key(|(e, _)| std::cmp::Reverse(when(e)));
        all
    }

    pub fn left(&self, id: &str) -> Option<&Left> {
        self.left.iter().find(|l| l.id == id)
    }

    /// Remember that episode `id` of `length` seconds was left at `at`.
    /// `episode` of `show` played, put after the others; one already there
    /// moves to the end. The oldest go past [`SPENT_KEPT`].
    fn spend_row(&mut self, row: Fetched) {
        self.spent.retain(|s| s.id != row.id);
        self.queue.retain(|q| q.id != row.id);
        self.spent.push(row);
        if self.spent.len() > SPENT_KEPT {
            let over = self.spent.len() - SPENT_KEPT;
            self.spent.drain(..over);
        }
    }

    /// `episode` starts playing, `before` having played until now: the
    /// queue moves to it as the music's moves its needle. Played before, the
    /// rows after it and `before` come back as what is to come, in their
    /// order; still to come, the rows skipped on the way become played after
    /// `before`; from anywhere else, `before` becomes played.
    pub fn go_to(&mut self, episode: &Episode, before: Option<Fetched>) {
        if let Some(at) = self.spent.iter().position(|s| s.id == episode.id) {
            let mut back = self.spent.split_off(at + 1);
            self.spent.truncate(at);
            back.extend(before);
            self.queue.retain(|q| q.id != episode.id && !back.iter().any(|b| b.id == q.id));
            for (i, row) in back.into_iter().enumerate() {
                self.queue.insert(i, row);
            }
            self.once_each();
        } else if let Some(at) = self.queue.iter().position(|q| q.id == episode.id) {
            let skipped: Vec<Fetched> = self.queue.drain(..at).collect();
            self.queue.remove(0);
            if let Some(before) = before {
                self.spend_row(before);
            }
            for row in skipped {
                self.spend_row(row);
            }
        } else if let Some(before) = before {
            self.spend_row(before);
        }
        self.queue.retain(|q| q.id != episode.id);
        self.spent.retain(|s| s.id != episode.id);
    }

    pub fn leave(&mut self, id: &str, at: f64, length: f64) {
        let done = length > 0.0 && at >= length - DONE_WITHIN_SECS;
        self.left.retain(|l| l.id != id);
        self.left.push(Left { id: id.to_string(), at: if done { 0.0 } else { at }, done });
        if done {
            self.put_away(id);
        }
        if self.left.len() > LEFT_KEPT {
            let over = self.left.len() - LEFT_KEPT;
            self.left.drain(..over);
        }
    }
}

/// The copy of `podcasts.toml` held between reads, and the one thread that
/// writes it, so that writes land in the order they were made.
mod held {
    use super::Kept;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use std::sync::{Mutex, OnceLock};
    use std::time::SystemTime;

    /// The file as last seen: its time and length.
    type Stamp = (SystemTime, u64);

    struct Held {
        path: PathBuf,
        kept: Kept,
        /// `None` while it is still to be written.
        stamp: Option<Stamp>,
        /// Counted up with each write handed over, so that a write done
        /// late does not stamp a newer copy.
        generation: u64,
    }

    enum Job {
        Write { path: PathBuf, kept: Box<Kept>, generation: u64, done: Option<mpsc::Sender<()>> },
        Flush(mpsc::Sender<()>),
    }

    fn held() -> &'static Mutex<Option<Held>> {
        static HELD: OnceLock<Mutex<Option<Held>>> = OnceLock::new();
        HELD.get_or_init(|| Mutex::new(None))
    }

    fn stamp_of(path: &Path) -> Option<Stamp> {
        let meta = std::fs::metadata(path).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    }

    /// The copy held, if the file is still the one it came from or is
    /// still to be written.
    pub fn get(path: &Path) -> Option<Kept> {
        let held = held().lock().ok()?;
        let held = held.as_ref().filter(|h| h.path == path)?;
        match held.stamp {
            None => Some(held.kept.clone()),
            Some(stamp) => (stamp_of(path) == Some(stamp)).then(|| held.kept.clone()),
        }
    }

    /// Just read from the file.
    pub fn read(path: &Path, kept: &Kept) {
        if let (Ok(mut held), Some(stamp)) = (held().lock(), stamp_of(path)) {
            let generation = held.as_ref().map_or(0, |h| h.generation);
            *held = Some(Held { path: path.to_path_buf(), kept: kept.clone(), stamp: Some(stamp), generation });
        }
    }

    fn writer() -> &'static Mutex<mpsc::Sender<Job>> {
        static WRITER: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
        WRITER.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            let _ = std::thread::Builder::new().name("kessler-podcasts-toml".into()).spawn(move || {
                for job in rx {
                    match job {
                        Job::Write { path, kept, generation, done } => {
                            put(&path, &kept);
                            if let Ok(mut held) = held().lock() {
                                if let Some(h) = held.as_mut().filter(|h| h.path == path && h.generation == generation) {
                                    h.stamp = stamp_of(&path);
                                }
                            }
                            if let Some(done) = done {
                                let _ = done.send(());
                            }
                        }
                        Job::Flush(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            });
            Mutex::new(tx)
        })
    }

    /// Written whole beside it first, then put in its place.
    fn put(path: &Path, kept: &Kept) {
        let Ok(text) = toml::to_string(kept) else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let part = path.with_extension("toml.part");
        if std::fs::write(&part, text).is_ok() {
            let _ = std::fs::rename(&part, path);
        }
    }

    /// How many writes were handed over so far.
    pub fn generation() -> u64 {
        held().lock().ok().and_then(|h| h.as_ref().map(|h| h.generation)).unwrap_or(0)
    }

    /// Hand `kept` over to be written; with `wait`, until it is.
    pub fn write(path: PathBuf, kept: Kept, wait: bool) {
        hand_over(path, kept, wait, None);
    }

    /// Hand `kept` over and wait until it is written — unless a write was
    /// handed over since `seen`. Whether it was.
    pub fn write_unless_newer(path: PathBuf, kept: Kept, seen: u64) -> bool {
        hand_over(path, kept, true, Some(seen))
    }

    fn hand_over(path: PathBuf, kept: Kept, wait: bool, unless_since: Option<u64>) -> bool {
        let generation = {
            let Ok(mut held) = held().lock() else {
                put(&path, &kept);
                return true;
            };
            let now = held.as_ref().map_or(0, |h| h.generation);
            if unless_since.is_some_and(|seen| seen != now) {
                return false;
            }
            let generation = now + 1;
            *held = Some(Held { path: path.clone(), kept: kept.clone(), stamp: None, generation });
            generation
        };
        let (done, finished) = if wait { let (tx, rx) = mpsc::channel(); (Some(tx), Some(rx)) } else { (None, None) };
        let sent = writer().lock().is_ok_and(|tx| tx.send(Job::Write { path: path.clone(), kept: Box::new(kept.clone()), generation, done }).is_ok());
        if !sent {
            put(&path, &kept);
            if let Ok(mut held) = held().lock() {
                if let Some(h) = held.as_mut().filter(|h| h.generation == generation) {
                    h.stamp = stamp_of(&path);
                }
            }
            return true;
        }
        if let Some(finished) = finished {
            let _ = finished.recv();
        }
        true
    }

    pub fn flush() {
        let (tx, rx) = mpsc::channel();
        if writer().lock().is_ok_and(|w| w.send(Job::Flush(tx)).is_ok()) {
            let _ = rx.recv();
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// One copy is held for the whole program, so the tests that look
        /// at it take turns.
        static TURN: Mutex<()> = Mutex::new(());

        /// A write that went before the one asked for is not written over
        /// by a copy read before it.
        #[test]
        fn a_copy_read_before_another_write_is_not_written() {
            let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
            let dir = std::env::temp_dir().join(format!("kessler-held-cas-{}", std::process::id()));
            let path = dir.join("podcasts.toml");
            let mut first = Kept::default();
            first.leave("one", 42.0, 3600.0);
            write(path.clone(), first.clone(), true);
            let seen = generation();
            let mut theirs = first.clone();
            theirs.leave("one", 900.0, 3600.0);
            let mut window = first.clone();
            window.leave("two", 60.0, 3600.0);
            write(path.clone(), window.clone(), false);
            assert!(!write_unless_newer(path.clone(), theirs.clone(), seen));
            assert_eq!(get(&path), Some(window));
            assert!(write_unless_newer(path.clone(), theirs.clone(), generation()));
            assert_eq!(get(&path), Some(theirs));
            flush();
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// A write not waited for is what is read at once, and on disk after
        /// the flush; a file changed behind its back is read afresh.
        #[test]
        fn a_write_soon_is_read_at_once_and_on_disk_after_the_flush() {
            let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
            let dir = std::env::temp_dir().join(format!("kessler-held-{}", std::process::id()));
            let path = dir.join("podcasts.toml");
            let mut kept = Kept::default();
            kept.leave("one", 42.0, 3600.0);
            write(path.clone(), kept.clone(), false);
            assert_eq!(get(&path), Some(kept.clone()));
            flush();
            let on_disk: Kept = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            assert_eq!(on_disk, kept);
            assert_eq!(get(&path), Some(kept));
            std::thread::sleep(std::time::Duration::from_millis(20));
            std::fs::write(&path, "seen_at = 7\n").unwrap();
            assert_eq!(get(&path), None);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

/// Where the podcasts followed and the places left are written.
fn path() -> PathBuf {
    crate::config::Config::config_dir().join("podcasts.toml")
}

/// Where fetched episodes are kept: beside the library's database, as the
/// artists' files are.
pub fn cache_dir() -> PathBuf {
    crate::config::Config::data_dir().join("podcasts")
}

/// The file an episode at `url` is fetched into: named by its address, with
/// the extension the address has, so the decoder knows what it is.
pub fn cached(url: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    let bare = url.split(['?', '#']).next().unwrap_or(url);
    let ext = Path::new(bare)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| e.len() <= 4 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("mp3")
        .to_ascii_lowercase();
    cache_dir().join(format!("{:016x}.{ext}", hasher.finish()))
}

/// Apple's directory, where podcasts are searched for.
const DIRECTORY: &str = "https://itunes.apple.com/search?media=podcast&entity=podcast&limit=40";

/// The podcasts Apple's directory finds for `term`, the likeliest first.
/// The directory's turn is waited for by who asks.
fn search_in_turn(term: &str) -> Result<Vec<Show>, String> {
    let url = format!("{DIRECTORY}&term={}", crate::library::coverart::encode(term.trim()));
    let text = crate::library::coverart::fetch_text_in_turn(&url).map_err(|e| e.to_string())?;
    Ok(shows_in(&text))
}

/// The shows in a reply of the search: those with a feed.
pub fn shows_in(text: &str) -> Vec<Show> {
    let Some(json) = crate::json::Json::parse(text) else { return Vec::new() };
    json.list("results")
        .iter()
        .filter_map(|r| {
            let feed = r.text("feedUrl")?.trim().to_string();
            (!feed.is_empty()).then(|| Show {
                title: r.text("collectionName").or(r.text("trackName")).unwrap_or("").trim().to_string(),
                author: r.text("artistName").unwrap_or("").trim().to_string(),
                feed,
                artwork: r.text("artworkUrl600").or(r.text("artworkUrl100")).unwrap_or("").to_string(),
            })
        })
        .collect()
}

/// Read the feed at `url`.
pub fn fetch_feed(url: &str) -> Result<Feed, String> {
    match fetch_feed_since(url, None)? {
        Reading::Fresh { feed, .. } | Reading::Cached { feed, .. } => Ok(feed),
        Reading::Unchanged => Err(tr!("kein podcast-feed: {}", url)),
    }
}

/// What a feed's server said it last was, to ask it next time whether it
/// changed since (as AntennaPod and gPodder do): its `ETag` and its
/// `Last-Modified`, each empty where it gave none — and a print of what came,
/// for the servers that give neither or ignore them: the same print again,
/// and the feed is not read again.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Validators {
    pub etag: String,
    pub modified: String,
    pub digest: String,
}

impl Validators {
    fn any(&self) -> bool {
        !self.etag.is_empty() || !self.modified.is_empty() || !self.digest.is_empty()
    }
}

/// The print of a feed's text, for [`Validators::digest`]: all of it but its
/// `lastBuildDate`, which some servers set anew at every asking whether
/// anything changed or not.
fn feed_digest(text: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut rest = text;
    while let Some(start) = rest.find("<lastBuildDate>") {
        rest[..start].hash(&mut hasher);
        rest = match rest[start..].find("</lastBuildDate>") {
            Some(end) => &rest[start + end + "</lastBuildDate>".len()..],
            None => "",
        };
    }
    rest.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// What reading a feed came to.
#[derive(Debug)]
pub enum Reading {
    /// What was kept of it on the disk, at once, before the network is
    /// asked.
    Cached { feed: Feed, validators: Validators },
    /// Read from its server; `moved` where it has moved for good — a
    /// permanent redirect, or the feed's own `itunes:new-feed-url`.
    Fresh { feed: Feed, validators: Validators, moved: Option<String> },
    /// Not changed since it was last read: nothing came, nothing read.
    Unchanged,
}

/// How long a feed's server may take to answer at all, how long the feed
/// may stand still on its way, and how long the whole of it may take, in
/// seconds, as curl is told them.
const FEED_CONNECT: &str = "15";
const FEED_STALLED: &str = "20";
const FEED_AT_MOST: &str = "180";
/// The most a feed may weigh as it comes: the longest, of thousands of
/// episodes, are some tens of megabytes; a server sending without end does
/// not fill the memory.
const FEED_MOST_BYTES: &str = "100000000";

/// Read `url`, asking its server only for something newer than `since`
/// where that is given. Asked for compressed, so a long feed comes as a
/// fifth of itself.
pub fn fetch_feed_since(url: &str, since: Option<&Validators>) -> Result<Reading, String> {
    let waited = std::time::Instant::now();
    let _turn = FeedSlot::take();
    let began = std::time::Instant::now();
    let answer = fetch_feed_taken(url, since);
    let wait = (began - waited).as_secs_f32();
    let took = began.elapsed().as_secs_f32();
    let said = match &answer {
        Ok(Reading::Fresh { feed, .. }) => format!("{} folgen", feed.episodes.len()),
        Ok(Reading::Unchanged) => "unverändert".to_string(),
        Ok(Reading::Cached { .. }) => String::new(),
        Err(_) => "fehler".to_string(),
    };
    crate::player::watch::note(format!("feed gelesen: {} · {said} · {took:.1} s (gewartet {wait:.1} s)", crate::player::watch::short(url)));
    answer
}

fn fetch_feed_taken(url: &str, since: Option<&Validators>) -> Result<Reading, String> {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let heads_dir = crate::config::Config::data_dir().join("feed-headers");
    let _ = std::fs::create_dir_all(&heads_dir);
    let heads = heads_dir.join(format!(
        "kessler-feed-{}-{}.headers",
        std::process::id(),
        COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let mut command = crate::net::curl();
    command.args(["--silent", "--show-error", "--fail-with-body", "--location", "--compressed"]);
    command.args(["--connect-timeout", FEED_CONNECT, "--speed-limit", "1", "--speed-time", FEED_STALLED, "--max-time", FEED_AT_MOST]);
    command.args(["--max-filesize", FEED_MOST_BYTES]);
    command.arg("--user-agent").arg(crate::library::coverart::agent());
    command.arg("--dump-header").arg(&heads);
    if let Some(since) = since {
        if !since.etag.is_empty() {
            command.arg("--header").arg(format!("If-None-Match: {}", since.etag));
        }
        if !since.modified.is_empty() {
            command.arg("--header").arg(format!("If-Modified-Since: {}", since.modified));
        }
    }
    crate::net::address(&mut command, url);
    let output = command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output()
        .map_err(|e| tr!("curl lässt sich nicht starten: {}", e))?;
    let said = std::fs::read_to_string(&heads).unwrap_or_default();
    let _ = std::fs::remove_file(&heads);
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if err.is_empty() { tr!("{} antwortet nicht", url) } else { err });
    }
    let answers = answers_in(&said);
    if answers.last().is_some_and(|(code, _)| *code == 304) {
        return Ok(Reading::Unchanged);
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let digest = feed_digest(&text);
    let mut moved = moved_for_good(url, &answers);
    if moved.is_none() && since.is_some_and(|since| !since.digest.is_empty() && since.digest == digest) {
        return Ok(Reading::Unchanged);
    }
    let parsing = std::time::Instant::now();
    let feed = feed::read(&text).ok_or_else(|| tr!("kein podcast-feed: {}", url))?;
    crate::player::watch::note(format!(
        "feed gelesen: {} · {:.1} mb · gelesen in {:.0} ms",
        crate::player::watch::short(url),
        output.stdout.len() as f64 / 1e6,
        parsing.elapsed().as_secs_f64() * 1000.0
    ));
    let last = answers.last().map(|(_, heads)| heads.clone()).unwrap_or_default();
    let head = |name: &str| last.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()).unwrap_or_default();
    let validators = Validators { etag: head("etag"), modified: head("last-modified"), digest };
    let new_url = feed.new_url.trim();
    if moved.is_none() && new_url.starts_with("http") && new_url != url {
        moved = Some(new_url.to_string());
    }
    Ok(Reading::Fresh { feed, validators, moved })
}

/// The answers in what curl wrote of the headers, one for each address it
/// went to: the status and the headers, their names in lower case.
fn answers_in(said: &str) -> Vec<(u16, Vec<(String, String)>)> {
    let mut answers: Vec<(u16, Vec<(String, String)>)> = Vec::new();
    for line in said.lines() {
        let line = line.trim_end();
        if line.starts_with("HTTP/") {
            let code = line.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
            answers.push((code, Vec::new()));
        } else if let (Some((name, value)), Some((_, heads))) = (line.split_once(':'), answers.last_mut()) {
            heads.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
        }
    }
    answers
}

/// Where a feed has moved for good: as far as its server's redirects are
/// permanent (301, 308) from the start, the last address they lead to.
fn moved_for_good(url: &str, answers: &[(u16, Vec<(String, String)>)]) -> Option<String> {
    let mut at = url.to_string();
    let mut moved = None;
    for (code, heads) in answers {
        if !matches!(code, 301 | 308) {
            break;
        }
        let Some(location) = heads.iter().find(|(k, _)| k == "location").map(|(_, v)| v.clone()) else { break };
        let next = if location.starts_with("http") {
            location
        } else if let Some(path) = location.strip_prefix('/') {
            let origin: String = at.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
            format!("{origin}/{path}")
        } else {
            break;
        };
        at = next.clone();
        moved = Some(next);
    }
    moved
}

/// Where what is kept of a feed lies: by its address, beside the
/// podcasts' pictures.
pub fn cached_feed_path(url: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    crate::config::Config::data_dir().join("podcast-feeds").join(format!("{:016x}.toml", hasher.finish()))
}

/// What is kept of a feed on the disk.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct KeptFeed {
    validators: Validators,
    feed: Feed,
    /// How the feed was read when it was kept: see [`FEED_READ`].
    read: u32,
}

/// How feeds are read, counted up when what is read out of them changes —
/// the notes' entities, a picture taken from another tag. A feed kept before
/// is still shown at once, but its server is asked for all of it again, not
/// only whether it changed, so what it says is read the new way.
const FEED_READ: u32 = 2;

/// What was kept of `url`, where anything was.
pub fn read_cached_feed(url: &str) -> Option<(Feed, Validators)> {
    let text = std::fs::read_to_string(cached_feed_path(url)).ok()?;
    let kept: KeptFeed = toml::from_str(&text).ok()?;
    let validators = if kept.read >= FEED_READ { kept.validators } else { Validators::default() };
    Some((kept.feed, validators))
}

/// Keep `feed` of `url` on the disk, with what its server said of it, on
/// a thread of its own.
pub fn write_cached_feed(url: &str, feed: Feed, validators: Validators) {
    let path = cached_feed_path(url);
    std::thread::spawn(move || {
        let Ok(text) = toml::to_string(&KeptFeed { validators, feed, read: FEED_READ }) else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let part = path.with_extension("part");
        if std::fs::write(&part, text).is_ok() {
            let _ = std::fs::rename(&part, &path);
        }
    });
}

/// How many feeds are read at once. Sixty podcasts followed were sixty
/// feeds read side by side as kessler started, each whole in memory with
/// everything worked out of it, several megabytes for a long one.
const FEEDS_AT_ONCE: usize = 4;

/// One of the [`FEEDS_AT_ONCE`] turns at reading a feed, given back when
/// dropped.
struct FeedSlot;

static FEED_SLOTS: (std::sync::Mutex<usize>, std::sync::Condvar) = (std::sync::Mutex::new(0), std::sync::Condvar::new());

impl FeedSlot {
    fn take() -> FeedSlot {
        let (taken, freed) = &FEED_SLOTS;
        let mut taken = taken.lock().unwrap_or_else(|e| e.into_inner());
        while *taken >= FEEDS_AT_ONCE {
            taken = freed.wait(taken).unwrap_or_else(|e| e.into_inner());
        }
        *taken += 1;
        FeedSlot
    }
}

impl Drop for FeedSlot {
    fn drop(&mut self) {
        let (taken, freed) = &FEED_SLOTS;
        *taken.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        freed.notify_one();
    }
}

/// Read a feed on a thread of its own, the answers to be taken up as they
/// come. With `from_disk`, what was kept of it comes first, at once, and
/// its server is then asked only for something newer; `since` asks that of
/// a feed already in memory.
pub fn fetch_feed_later(url: &str, since: Option<Validators>, from_disk: bool) -> mpsc::Receiver<Result<Reading, String>> {
    let (tx, rx) = mpsc::channel();
    let url = url.to_string();
    std::thread::spawn(move || {
        let mut since = since.filter(Validators::any);
        if from_disk {
            let reading = std::time::Instant::now();
            let cached = read_cached_feed(&url);
            if let Some((feed, _)) = &cached {
                crate::player::watch::note(format!(
                    "feed von der platte: {} · {} folgen · {:.0} ms",
                    crate::player::watch::short(&url),
                    feed.episodes.len(),
                    reading.elapsed().as_secs_f64() * 1000.0
                ));
            }
            if let Some((feed, validators)) = cached {
                if validators.any() {
                    since = Some(validators.clone());
                }
                if tx.send(Ok(Reading::Cached { feed, validators })).is_err() {
                    return;
                }
            }
        }
        let _ = tx.send(fetch_feed_since(&url, since.as_ref()));
    });
    rx
}

/// An episode's chapters from the file its feed points at, on a thread.
pub fn chapters_later(url: &str, feed: &str) -> mpsc::Receiver<Vec<Chapter>> {
    let (tx, rx) = mpsc::channel();
    let url = url.to_string();
    let reachable = crate::net::reachable_from(feed, &url);
    std::thread::spawn(move || {
        let found = if reachable { crate::library::coverart::fetch_text(&url).map(|text| feed::chapters_in(&text)).unwrap_or_default() } else { Vec::new() };
        let _ = tx.send(found);
    });
    rx
}

/// When an episode came out, as its feed writes it (RFC 822) — read without
/// the day of the week, which feeds get wrong often enough that the strict
/// reading gave up on whole feeds.
pub fn date_of(published: &str) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    let text = published.trim();
    let text = match text.split_once(',') {
        Some((day, rest)) if day.trim().chars().all(|c| c.is_ascii_alphabetic()) => rest.trim(),
        _ => text,
    };
    chrono::DateTime::parse_from_str(text, "%d %b %Y %H:%M:%S %z")
        .or_else(|_| chrono::DateTime::parse_from_rfc2822(text))
        .or_else(|_| chrono::DateTime::parse_from_str(&text.replace("GMT", "+0000").replace("UTC", "+0000"), "%d %b %Y %H:%M:%S %z"))
        .ok()
}

/// When an episode came out, for putting episodes of several podcasts in
/// one order: seconds since 1970, 0 where the feed's date cannot be read.
pub fn when(episode: &Episode) -> i64 {
    if episode.at != 0 {
        return episode.at;
    }
    date_of(&episode.published).map_or(0, |at| at.timestamp())
}

/// The same for a search. The podcast at a feed's address, as a search would
/// have found it, on a thread of its own.
pub fn show_at_later(url: &str) -> mpsc::Receiver<Result<Vec<Show>, String>> {
    let (tx, rx) = mpsc::channel();
    let url = url.trim().to_string();
    std::thread::spawn(move || {
        let found = fetch_feed(&url).map(|feed| {
            let title = if feed.title.is_empty() { url.clone() } else { feed.title.clone() };
            vec![Show { title, author: feed.author.clone(), feed: url.clone(), artwork: feed.artwork.clone() }]
        });
        let _ = tx.send(found);
    });
    rx
}

/// Whether what was typed is a feed's address rather than words to search
/// for.
pub fn is_address(typed: &str) -> bool {
    let typed = typed.trim();
    (typed.starts_with("https://") || typed.starts_with("http://") || typed.starts_with("feed://")) && !typed.contains(' ')
}

/// What waits for a turn, only the newest of it: a search typed on while the
/// one before still waits takes that one's place, rather than a turn of its
/// own after it.
struct Newest<T> {
    waiting: bool,
    held: Option<T>,
}

impl<T> Newest<T> {
    /// Put `new` in the place of what waits. Whether nobody waits yet, and
    /// the one asking has to.
    fn put(&mut self, new: T) -> bool {
        self.held = Some(new);
        !std::mem::replace(&mut self.waiting, true)
    }

    /// The turn has come: what waits now.
    fn take(&mut self) -> Option<T> {
        self.waiting = false;
        self.held.take()
    }
}

type Asked = (String, mpsc::Sender<Result<Vec<Show>, String>>);
static SEARCHES: std::sync::Mutex<Newest<Asked>> = std::sync::Mutex::new(Newest { waiting: false, held: None });

/// [`search_in_turn`] on a thread of its own. One overtaken by the next while it
/// waits for the directory's turn is never asked, and its channel closes.
pub fn search_later(term: &str) -> mpsc::Receiver<Result<Vec<Show>, String>> {
    let (tx, rx) = mpsc::channel();
    let first = SEARCHES.lock().unwrap_or_else(|e| e.into_inner()).put((term.to_string(), tx));
    if !first {
        return rx;
    }
    std::thread::spawn(move || {
        let began = std::time::Instant::now();
        crate::library::coverart::wait_for_turn(DIRECTORY);
        let Some((term, tx)) = SEARCHES.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        let found = search_in_turn(&term);
        let said = found.as_ref().map_or_else(|_| "fehler".to_string(), |f| format!("{} gefunden", f.len()));
        crate::player::watch::note(format!("podcast-suche: {said} · {:.1} s", began.elapsed().as_secs_f32()));
        let _ = tx.send(found);
    });
    rx
}

/// How a fetch of an episode stands.
#[derive(Debug, Clone, PartialEq)]
pub enum Fetching {
    /// So many bytes of so many (0 where the server does not say).
    Under(u64, u64),
    Done(PathBuf),
    Failed(String),
}

/// The most an episode's file may weigh: hours of sound are some hundreds
/// of megabytes; a server sending without end does not fill the disk.
const EPISODE_MOST_BYTES: &str = "4000000000";

/// Fetch the episode at `url` into its file in the cache, on a thread of its
/// own: into a file beside it first, renamed once whole, so a broken fetch
/// never passes for an episode. Already there, it is done at once. Begun
/// before and broken off — the program quit, the machine went to sleep — it
/// goes on where it stopped, where the server can send a part.
pub fn fetch_episode(url: &str, bytes: u64, feed: &str) -> mpsc::Receiver<Fetching> {
    let (tx, rx) = mpsc::channel();
    let target = cached(url);
    if target.is_file() {
        let _ = tx.send(Fetching::Done(target));
        return rx;
    }
    if !crate::net::reachable_from(feed, url) {
        let _ = tx.send(Fetching::Failed(tr!("die folge liegt im heimnetz, ihr podcast nicht: nicht geladen").to_string()));
        return rx;
    }
    let url = url.to_string();
    std::thread::spawn(move || {
        let part = target.with_extension("part");
        if let Err(e) = std::fs::create_dir_all(cache_dir()) {
            let _ = tx.send(Fetching::Failed(e.to_string()));
            return;
        }
        let start = |go_on: bool| {
            let mut command = crate::net::curl();
            command
                .args(["--connect-timeout", "15", "--speed-limit", "1", "--speed-time", "60"])
                .args(["--silent", "--show-error", "--fail", "--location"])
                .args(["--max-filesize", EPISODE_MOST_BYTES])
                .arg("--user-agent")
                .arg(crate::library::coverart::agent());
            if go_on {
                command.args(["--continue-at", "-"]);
            }
            command.arg("--output").arg(&part);
            crate::net::address(&mut command, &url).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()
        };
        let mut going_on = part.is_file();
        let mut child = match start(going_on) {
            Ok(child) => child,
            Err(e) => {
                let _ = tx.send(Fetching::Failed(tr!("curl lässt sich nicht starten: {}", e)));
                return;
            }
        };
        loop {
            match child.try_wait() {
                Ok(Some(status)) if going_on && status.code() == Some(CURL_NO_RANGES) => {
                    going_on = false;
                    let _ = std::fs::remove_file(&part);
                    match start(false) {
                        Ok(again) => child = again,
                        Err(e) => {
                            let _ = tx.send(Fetching::Failed(tr!("curl lässt sich nicht starten: {}", e)));
                            return;
                        }
                    }
                    continue;
                }
                Ok(Some(status)) => {
                    let said = if status.success() {
                        match std::fs::rename(&part, &target) {
                            Ok(()) => {
                                fetched_changed();
                                Fetching::Done(target)
                            }
                            Err(e) => Fetching::Failed(e.to_string()),
                        }
                    } else {
                        let mut why = String::new();
                        if let Some(mut err) = child.stderr.take() {
                            let _ = std::io::Read::read_to_string(&mut err, &mut why);
                        }
                        Fetching::Failed(if why.trim().is_empty() { tr!("{} antwortet nicht", url) } else { why.trim().to_string() })
                    };
                    let _ = tx.send(said);
                    return;
                }
                Ok(None) => {
                    let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                    if tx.send(Fetching::Under(have, bytes)).is_err() {
                        let _ = child.kill();
                        let _ = child.wait();
                        let _ = std::fs::remove_file(&part);
                        return;
                    }
                }
                Err(e) => {
                    let _ = tx.send(Fetching::Failed(e.to_string()));
                    return;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    });
    rx
}

/// The chapters in a fetched episode's own tag — see
/// [`feed::chapters_in_id3`]. Only the tag is read, and no more of it than
/// sixteen megabytes.
pub fn chapters_in_file(file: &Path) -> Vec<Chapter> {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(file) else { return Vec::new() };
    let mut head = [0u8; 10];
    if f.read_exact(&mut head).is_err() || &head[..3] != b"ID3" {
        return Vec::new();
    }
    let size = head[6..10].iter().fold(0usize, |n, &x| (n << 7) | usize::from(x & 0x7f)).min(16 << 20);
    let mut tag = head.to_vec();
    tag.resize(10 + size, 0);
    if f.read_exact(&mut tag[10..]).is_err() {
        return Vec::new();
    }
    feed::chapters_in_id3(&tag)
}

/// curl's answer where a server will not send part of a file.
const CURL_NO_RANGES: i32 = 33;

/// How long an episode's broken-off fetch is kept to go on from.
const PART_KEPT_DAYS: u64 = 7;

/// Throw away the fetches broken off more than [`PART_KEPT_DAYS`] ago: the
/// program quit or fell over in the middle of one, and nothing else lets go of
/// a `.part` — the others are gone on from when asked for again. At the start,
/// before anything is fetched.
pub fn sweep_parts() {
    let Ok(dir) = std::fs::read_dir(cache_dir()) else { return };
    let limit = std::time::Duration::from_secs(PART_KEPT_DAYS * 86_400);
    for entry in dir.flatten() {
        let path = entry.path();
        let old = entry.metadata().and_then(|m| m.modified()).ok().and_then(|at| at.elapsed().ok()).is_some_and(|age| age > limit);
        if is_part(&path) && old {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Whether a `.part` stands still: nothing has been written to it for longer
/// than a fetch may stand still before it is given up (curl's minute), so no
/// fetch is under way into it.
fn standing_still(entry: &std::fs::DirEntry) -> bool {
    entry
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|at| at.elapsed().ok())
        .is_some_and(|age| age > std::time::Duration::from_secs(120))
}

/// Let go of an episode fetched, once heard to its end: the place kept
/// says it was heard, and it would only take room.
pub fn forget(file: &Path) {
    fetched_changed();
    if file.starts_with(cache_dir()) {
        let _ = std::fs::remove_file(file);
    }
}

/// Let go of every episode fetched — except the file `but`, the one playing.
pub fn forget_all(but: Option<&Path>) {
    fetched_changed();
    let Ok(dir) = std::fs::read_dir(cache_dir()) else { return };
    for entry in dir.flatten() {
        let path = entry.path();
        if Some(path.as_path()) != but && (!is_part(&path) || standing_still(&entry)) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Let go of the episodes fetched more than `days` ago — „geladene behalten"
/// under podcasts — except the file `but`, the one playing.
pub fn forget_older(days: u64, but: &[PathBuf]) -> usize {
    fetched_changed();
    let Ok(dir) = std::fs::read_dir(cache_dir()) else { return 0 };
    let mut gone = 0;
    let limit = std::time::Duration::from_secs(days * 86_400);
    for entry in dir.flatten() {
        let path = entry.path();
        let old = entry.metadata().and_then(|m| m.modified()).ok().and_then(|at| at.elapsed().ok()).is_some_and(|age| age > limit);
        if old && !but.contains(&path) && !is_part(&path) && std::fs::remove_file(&path).is_ok() {
            gone += 1;
        }
    }
    gone
}

/// Whether the episode at `url` is fetched — asked for every row on every
/// frame, so the answer is kept for two seconds.
pub fn is_fetched(url: &str) -> bool {
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    let mut known = FETCHED_KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let known = known.get_or_insert_with(HashMap::new);
    if let Some((here, at)) = known.get(url) {
        if at.elapsed() < Duration::from_secs(2) {
            return *here;
        }
    }
    let here = cached(url).is_file();
    known.insert(url.to_string(), (here, Instant::now()));
    here
}

/// What [`is_fetched`] last found, by address, and when.
type FetchedKnown = std::collections::HashMap<String, (bool, std::time::Instant)>;
static FETCHED_KNOWN: std::sync::Mutex<Option<FetchedKnown>> = std::sync::Mutex::new(None);

/// Forget what [`is_fetched`] found, as files come and go.
fn fetched_changed() {
    *FETCHED_KNOWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Whether `path` is an episode still being fetched.
fn is_part(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "part")
}

/// A podcast list as OPML, for any podcast app to read.
pub fn opml(shows: &[Show]) -> String {
    let escape = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n  <head><title>kessler</title></head>\n  <body>\n");
    for show in shows {
        out.push_str(&format!(
            "    <outline type=\"rss\" text=\"{}\" title=\"{}\" xmlUrl=\"{}\"/>\n",
            escape(&show.title),
            escape(&show.title),
            escape(&show.feed)
        ));
    }
    out.push_str("  </body>\n</opml>\n");
    out
}

/// The podcasts an OPML file names.
pub fn shows_in_opml(text: &str) -> Vec<Show> {
    feed::opml_shows(text).into_iter().map(|(title, feed)| Show { title, feed, ..Default::default() }).collect()
}

/// Where a podcast's picture is kept: by its feed's address, beside the
/// episodes' folder.
pub fn artwork_path(show: &Show) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    show.feed.hash(&mut hasher);
    crate::config::Config::data_dir().join("podcast-art").join(format!("{:016x}", hasher.finish()))
}

/// Fetch a podcast's picture on a thread of its own, where it has one and
/// it is not there yet; from `artwork`, else the feed's own.
pub fn fetch_artwork(show: &Show, artwork: &str) {
    let path = artwork_path(show);
    let url = if show.artwork.is_empty() { artwork.to_string() } else { show.artwork.clone() };
    if path.is_file() || url.is_empty() || !crate::net::reachable_from(&show.feed, &url) {
        return;
    }
    picture_worker(url, path);
}

/// How big a podcast's picture is kept, on its longer side: twice the largest
/// it is shown at, enough for a Retina screen. Until then they were kept as
/// they came, often three thousand points a side.
pub const PICTURE_SIDE: u32 = 600;

/// `url` asked for no bigger than it is needed, where the server it is on
/// makes a picture at another size on asking: Apple's — most podcasts' —
/// name the size in the address (`…/3000x3000bb.jpg`), Simplecast's too
/// (`…/3000x3000/1/image.jpg`); imgix (Megaphone and others), Acast, NPR,
/// Squarespace and Substack take it as a parameter. Screened into dots a
/// picture is never shown finer than a few hundred of them, and the
/// difference is the network's time and the memory it is decoded in.
/// Addresses that are signed — imgix with an `s=`, Transistor's — are left
/// as they are: changed, they are refused. Any other server's too.
pub fn smaller_picture_url(url: &str) -> String {
    let side = PICTURE_SIDE;
    let (address, query) = match url.split_once('?') {
        Some((a, q)) => (a, Some(q)),
        None => (url, None),
    };
    let host = address.split("://").nth(1).and_then(|rest| rest.split('/').next()).unwrap_or_default();
    let sized_part = |at: &str| -> Option<String> {
        let mut parts: Vec<&str> = address.split('/').collect();
        let n = parts.len();
        let at_index = if at == "last" { n.checked_sub(1)? } else { n.checked_sub(3)? };
        let part = parts[at_index];
        let (size, rest) = match part.split_once("bb.") {
            Some((size, rest)) if at == "last" => (size, format!("bb.{rest}")),
            _ if at != "last" => (part, String::new()),
            _ => return None,
        };
        let (w, h) = size.split_once('x')?;
        if w.parse::<u32>().is_err() || h.parse::<u32>().is_err() {
            return None;
        }
        let made = if at == "last" { format!("{side}x{side}bb.jpg") } else { format!("{side}x{side}{rest}") };
        parts[at_index] = &made;
        let mut out = parts.join("/");
        if let Some(q) = query {
            out.push('?');
            out.push_str(q);
        }
        Some(out)
    };
    let with_params = |sets: &[(&str, String)]| -> String {
        let mut pairs: Vec<(String, String)> = query
            .unwrap_or_default()
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|p| match p.split_once('=') {
                Some((k, v)) => (k.to_string(), v.to_string()),
                None => (p.to_string(), String::new()),
            })
            .collect();
        for (key, value) in sets {
            match pairs.iter_mut().find(|(k, _)| k == key) {
                Some(pair) => pair.1 = value.clone(),
                None => pairs.push((key.to_string(), value.clone())),
            }
        }
        let joined: Vec<String> = pairs.into_iter().map(|(k, v)| if v.is_empty() { k } else { format!("{k}={v}") }).collect();
        format!("{address}?{}", joined.join("&"))
    };
    let signed = query.is_some_and(|q| q.split('&').any(|p| p.starts_with("s=")));
    if host.ends_with("mzstatic.com") {
        sized_part("last").map(|u| u.split('?').next().unwrap_or(&u).to_string()).unwrap_or_else(|| url.to_string())
    } else if host == "image.simplecastcdn.com" {
        sized_part("before").unwrap_or_else(|| url.to_string())
    } else if host.ends_with(".imgix.net") && !signed {
        with_params(&[("max-w", side.to_string()), ("max-h", side.to_string())])
    } else if host == "open-images.acast.com" {
        with_params(&[("height", side.to_string())])
    } else if host == "media.npr.org" && query.is_some_and(|q| q.contains("s=")) {
        with_params(&[("s", side.to_string())])
    } else if host == "images.squarespace-cdn.com" {
        with_params(&[("format", "750w".into())])
    } else if host == "substackcdn.com" && address.contains("/image/fetch/") {
        let mut out = String::new();
        for (n, part) in address.split('/').enumerate() {
            if n > 0 {
                out.push('/');
            }
            if part.split(',').any(|p| p.starts_with("w_")) {
                let changed: Vec<String> = part.split(',').filter(|p| !p.starts_with("h_")).map(|p| if p.starts_with("w_") { format!("w_{side}") } else { p.to_string() }).collect();
                out.push_str(&changed.join(","));
            } else {
                out.push_str(part);
            }
        }
        if let Some(q) = query {
            out.push('?');
            out.push_str(q);
        }
        out
    } else {
        url.to_string()
    }
}

/// Hand a picture to fetch to the one thread that fetches them all, in turn.
///
/// fifteen podcasts followed at once came to half a gigabyte, still there after
/// the podcasts were switched off again. One thread reuses its own.
fn picture_worker(url: String, path: PathBuf) {
    use std::sync::{mpsc, Mutex, OnceLock};
    static WORK: OnceLock<Mutex<mpsc::Sender<(String, PathBuf)>>> = OnceLock::new();
    let send = WORK.get_or_init(|| {
        let (send, take) = mpsc::channel::<(String, PathBuf)>();
        std::thread::Builder::new()
            .name("podcast-pictures".into())
            .spawn(move || {
                while let Ok((url, path)) = take.recv() {
                    save_picture(&url, &path);
                    give_back_memory();
                }
            })
            .ok();
        Mutex::new(send)
    });
    let _ = send.lock().unwrap_or_else(|e| e.into_inner()).send((url, path));
}

/// Hand what the allocator holds free back to the system: a big picture
/// unpacked and let go otherwise stays with the program.
pub fn give_back_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        unsafe {
            malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
        }
    }
}

/// Fetch the picture at `url` and keep it at `path`, made small — on
/// [`picture_worker`]'s thread, one at a time, so thirty podcasts' pictures
/// fetched together are not thirty big ones decoded at once.
fn save_picture(url: &str, path: &Path) {
    let smaller = smaller_picture_url(url);
    let picture = |address: &str| crate::library::coverart::fetch(address).ok().filter(|b| image::guess_format(b).is_ok());
    let Some(bytes) = picture(&smaller).or_else(|| (smaller != url).then(|| picture(url)).flatten()) else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let bytes = small_picture(&bytes).unwrap_or(bytes);
    let part = path.with_extension("part");
    if std::fs::write(&part, bytes).is_ok() {
        let _ = std::fs::rename(&part, path);
    }
}

/// `bytes`, a picture, made no bigger than [`PICTURE_SIDE`] and written as
/// a JPEG — `None` where it is small enough already, or is no picture.
pub fn small_picture(bytes: &[u8]) -> Option<Vec<u8>> {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let image = image::load_from_memory(bytes).ok()?;
    if image.width().max(image.height()) <= PICTURE_SIDE {
        return None;
    }
    let small = image.thumbnail(PICTURE_SIDE, PICTURE_SIDE).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88).encode_image(&small).ok()?;
    Some(out)
}

/// Where an episode's own picture is kept: by its address, beside the podcasts'
/// — one picture that many episodes share is kept once.
pub fn episode_art_path(url: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    crate::config::Config::data_dir().join("podcast-art").join(format!("e{:016x}", hasher.finish()))
}

/// Fetch an episode's own picture, once a session at most, where it is not
/// there yet — for the one looked at and the one playing, not for every row
/// in a list.
pub fn fetch_episode_art(url: &str, feed: &str) {
    use std::sync::Mutex;
    static ASKED: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let path = episode_art_path(url);
    if url.is_empty() || path.is_file() || !crate::net::reachable_from(feed, url) {
        return;
    }
    {
        let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
        if asked.iter().any(|a| a == url) {
            return;
        }
        asked.push(url.to_string());
    }
    let url = url.to_string();
    picture_worker(url, path);
}

/// The picture to show for `episode` of `show`: its own where it has one
/// and it is here, else the podcast's.
pub fn picture_for(episode: &Episode, show: &Show) -> PathBuf {
    if !episode.artwork.is_empty() {
        let own = episode_art_path(&episode.artwork);
        if own.is_file() {
            return own;
        }
    }
    artwork_path(show)
}

/// Let go of every podcast's picture, to be fetched again (menu → podcasts
/// → „bilder neu laden").
pub fn forget_artwork() {
    let _ = std::fs::remove_dir_all(crate::config::Config::data_dir().join("podcast-art"));
}

/// How much the fetched episodes take on the disk, in bytes.
///
/// Asked on every frame the first column or the podcasts' tab is drawn, so
/// counted again only every two seconds.
pub fn cache_size() -> u64 {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static KNOWN: Mutex<Option<(Instant, u64)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, size)) = *known {
        if at.elapsed() < Duration::from_secs(2) {
            return size;
        }
    }
    let size = std::fs::read_dir(cache_dir())
        .map(|dir| dir.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum())
        .unwrap_or(0);
    *known = Some((Instant::now(), size));
    size
}

#[cfg(test)]
mod tests {

    /// The same feed with only its build date changed has the same print;
    /// another episode, another print.
    #[test]
    fn a_feed_built_anew_but_the_same_is_the_same() {
        let a = "<rss><channel><lastBuildDate>Mon, 01 Jan 2024</lastBuildDate><item>1</item></channel></rss>";
        let b = "<rss><channel><lastBuildDate>Tue, 02 Jan 2024</lastBuildDate><item>1</item></channel></rss>";
        let c = "<rss><channel><lastBuildDate>Tue, 02 Jan 2024</lastBuildDate><item>1</item><item>2</item></channel></rss>";
        assert_eq!(feed_digest(a), feed_digest(b));
        assert_ne!(feed_digest(b), feed_digest(c));
        assert!(Validators { digest: feed_digest(a), ..Validators::default() }.any());
    }

    /// What curl writes of the headers, one block per address, read back.
    #[test]
    fn answers_and_moves_are_read() {
        let said = "HTTP/1.1 301 Moved Permanently\r\nLocation: /new/feed.xml\r\n\r\nHTTP/2 200\r\netag: \"abc\"\r\nlast-modified: Mon, 01 Jan 2024 10:00:00 GMT\r\n\r\n";
        let answers = answers_in(said);
        assert_eq!(answers.len(), 2);
        assert_eq!(answers[1].0, 200);
        assert!(answers[1].1.contains(&("etag".to_string(), "\"abc\"".to_string())));
        assert_eq!(moved_for_good("https://a.example/old.xml", &answers).as_deref(), Some("https://a.example/new/feed.xml"));
        let passing = answers_in("HTTP/1.1 302 Found\r\nLocation: https://b.example/x\r\n\r\nHTTP/1.1 200 OK\r\n\r\n");
        assert_eq!(moved_for_good("https://a.example/old.xml", &passing), None);
    }

    /// What is kept of a feed on the disk comes back as it went.
    #[test]
    fn a_kept_feed_comes_back_whole() {
        let feed = Feed {
            title: "t".into(),
            episodes: vec![Episode {
                id: "a".into(),
                seconds: None,
                season: Some(2),
                links: vec![("w".into(), "https://w".into())],
                chapters: vec![Chapter { start: 1.5, title: "c".into() }],
                ..Default::default()
            }],
            older: 7,
            ..Default::default()
        };
        let kept = KeptFeed { validators: Validators { etag: "e".into(), modified: String::new(), digest: String::new() }, feed: feed.clone(), read: FEED_READ };
        let back: KeptFeed = toml::from_str(&toml::to_string(&kept).expect("written")).expect("read");
        assert_eq!(back.feed, feed);
        assert_eq!(back.validators.etag, "e");
        assert_eq!(back.read, FEED_READ);
        let old: KeptFeed = toml::from_str("[validators]\netag = \"e\"\n").expect("read");
        assert_eq!(old.read, 0);
    }
    use super::*;

    #[test]
    fn heard_puts_an_episode_away_and_unheard_brings_it_back() {
        let mut kept = Kept::default();
        kept.heard("a");
        assert!(kept.is_archived("a"));
        kept.unheard("a");
        assert!(!kept.is_archived("a"));
        kept.leave("b", 595.0, 600.0);
        assert!(kept.is_archived("b"));
        kept.toggle_archived("c");
        kept.unheard("c");
        assert!(kept.is_archived("c"));
    }

    /// What was fetched by hand is kept by its address, written only where
    /// there is any, and a file older than the field reads as none.
    #[test]
    fn an_episode_fetched_by_hand_is_held() {
        let old: Kept = toml::from_str("seen_at = 1").expect("read");
        assert!(old.held.is_empty());
        let mut kept = Kept::default();
        assert!(!toml::to_string(&kept).expect("written").contains("held"));
        kept.hold("https://example.org/a.mp3");
        kept.hold("https://example.org/a.mp3");
        assert_eq!(kept.held.len(), 1);
        assert!(kept.is_held("https://example.org/a.mp3"));
        assert!(kept.holds_file(&cached("https://example.org/a.mp3")));
        assert!(!kept.holds_file(&cached("https://example.org/b.mp3")));
        let back: Kept = toml::from_str(&toml::to_string(&kept).expect("written")).expect("read");
        assert!(back.is_held("https://example.org/a.mp3"));
        kept.let_go("https://example.org/a.mp3");
        assert!(kept.held.is_empty());
    }

    /// Twice in the queue, the first stays; a played row of one to come
    /// goes; the one that starts is in neither.
    #[test]
    fn an_episode_stands_in_the_queue_once() {
        let show = Show { title: "p".into(), feed: "f".into(), ..Default::default() };
        let episode = |id: &str| Episode { id: id.into(), title: id.into(), ..Default::default() };
        let row = |id: &str| Fetched::of(&episode(id), &show);
        let ids = |rows: &[Fetched]| rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        let mut kept = Kept { spent: vec![row("a"), row("b")], queue: vec![row("b"), row("c"), row("b")], ..Default::default() };
        kept.once_each();
        assert_eq!(ids(&kept.spent), ["a"]);
        assert_eq!(ids(&kept.queue), ["b", "c"]);
        kept.go_to(&episode("c"), Some(row("x")));
        assert!(!kept.queue.iter().chain(&kept.spent).any(|r| r.id == "c"));
        kept.toggle_queued(&episode("a"), &show);
        assert_eq!(ids(&kept.spent).iter().filter(|i| *i == "a").count(), 0);
    }

    /// Going to a played row brings what came after it back as what is
    /// to come, the one playing with it; going forward past rows to come
    /// makes them played — as the music's queue moves its needle.
    #[test]
    fn the_queue_goes_back_and_forward_as_the_musics_does() {
        let show = Show { title: "p".into(), feed: "f".into(), ..Default::default() };
        let episode = |id: &str| Episode { id: id.into(), title: id.into(), ..Default::default() };
        let row = |id: &str| Fetched::of(&episode(id), &show);
        let ids = |rows: &[Fetched]| rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        let mut kept = Kept { spent: vec![row("a"), row("b"), row("c")], queue: vec![row("e"), row("f")], ..Default::default() };
        kept.go_to(&episode("b"), Some(row("d")));
        assert_eq!(ids(&kept.spent), ["a"]);
        assert_eq!(ids(&kept.queue), ["c", "d", "e", "f"]);
        kept.go_to(&episode("e"), Some(row("b")));
        assert_eq!(ids(&kept.spent), ["a", "b", "c", "d"]);
        assert_eq!(ids(&kept.queue), ["f"]);
        kept.go_to(&episode("x"), Some(row("e")));
        assert_eq!(ids(&kept.spent), ["a", "b", "c", "d", "e"]);
        assert_eq!(ids(&kept.queue), ["f"]);
    }

    /// A played episode goes after the others; played again it moves to
    /// the end, not in twice; the oldest go past the most kept.
    #[test]
    fn played_episodes_line_up_once_and_the_oldest_go() {
        let show = Show { title: "p".into(), feed: "f".into(), ..Default::default() };
        let episode = |id: &str| Episode { id: id.into(), title: id.into(), ..Default::default() };
        let mut kept = Kept::default();
        kept.spend_row(Fetched::of(&episode("a"), &show));
        kept.spend_row(Fetched::of(&episode("b"), &show));
        kept.spend_row(Fetched::of(&episode("a"), &show));
        assert_eq!(kept.spent.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        for n in 0..SPENT_KEPT + 3 {
            kept.spend_row(Fetched::of(&episode(&n.to_string()), &show));
        }
        assert_eq!(kept.spent.len(), SPENT_KEPT);
        assert_eq!(kept.spent.last().map(|s| s.id.clone()), Some((SPENT_KEPT + 2).to_string()));
    }

    /// Apple's pictures asked for at the size they are kept at; others as they
    /// are.
    #[test]
    fn pictures_are_asked_for_small() {
        assert_eq!(
            smaller_picture_url("https://is1-ssl.mzstatic.com/image/thumb/Podcasts/ab/cd/3000x3000bb.jpg"),
            format!("https://is1-ssl.mzstatic.com/image/thumb/Podcasts/ab/cd/{PICTURE_SIDE}x{PICTURE_SIDE}bb.jpg")
        );
        assert_eq!(smaller_picture_url("https://example.org/cover/3000x3000bb.jpg"), "https://example.org/cover/3000x3000bb.jpg");
        assert_eq!(smaller_picture_url("https://is1-ssl.mzstatic.com/image/x/cover.png"), "https://is1-ssl.mzstatic.com/image/x/cover.png");
        let side = PICTURE_SIDE;
        assert_eq!(
            smaller_picture_url("https://image.simplecastcdn.com/images/a1/b2/3000x3000/1/image.jpg?aid=rss_feed"),
            format!("https://image.simplecastcdn.com/images/a1/b2/{side}x{side}/1/image.jpg?aid=rss_feed")
        );
        assert_eq!(
            smaller_picture_url("https://megaphone.imgix.net/podcasts/x/image/cover.jpg?ixlib=rails-4.3.1&max-w=3000&max-h=3000&fit=crop&auto=format,compress"),
            format!("https://megaphone.imgix.net/podcasts/x/image/cover.jpg?ixlib=rails-4.3.1&max-w={side}&max-h={side}&fit=crop&auto=format,compress")
        );
        let signed = "https://x.imgix.net/a.jpg?w=3000&s=abc123";
        assert_eq!(smaller_picture_url(signed), signed);
        assert_eq!(smaller_picture_url("https://open-images.acast.com/shows/1/cover.jpg?height=1500"), format!("https://open-images.acast.com/shows/1/cover.jpg?height={side}"));
        assert_eq!(smaller_picture_url("https://media.npr.org/assets/img/a.jpg?s=1400&c=66&f=jpg"), format!("https://media.npr.org/assets/img/a.jpg?s={side}&c=66&f=jpg"));
        assert_eq!(smaller_picture_url("https://images.squarespace-cdn.com/content/a.jpg?format=1500w"), "https://images.squarespace-cdn.com/content/a.jpg?format=750w");
        assert_eq!(
            smaller_picture_url("https://substackcdn.com/image/fetch/w_1400,h_1400,c_fill,f_auto/https%3A%2F%2Fx.png"),
            format!("https://substackcdn.com/image/fetch/w_{side},c_fill,f_auto/https%3A%2F%2Fx.png")
        );
        let transistor = "https://img.transistor.fm/abc/rs:fill:3000:3000:1/g:ce/aHR0.jpg";
        assert_eq!(smaller_picture_url(transistor), transistor);
    }

    /// A big picture kept small; a small one left as it is.
    #[test]
    fn a_big_picture_is_kept_small() {
        let encode = |side: u32| {
            let mut out = Vec::new();
            image::DynamicImage::new_rgb8(side, side).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
            out
        };
        let small = small_picture(&encode(1600)).expect("made small");
        let read = image::load_from_memory(&small).unwrap();
        assert_eq!((read.width(), read.height()), (PICTURE_SIDE, PICTURE_SIDE));
        assert!(small_picture(&encode(300)).is_none());
    }

    /// „offen": begun and not finished, or out since following and not begun;
    /// never heard to the end, never archived.
    #[test]
    fn what_is_open() {
        let show = Show { title: "s".into(), feed: "https://x/feed".into(), ..Default::default() };
        let mut kept = Kept::default();
        kept.follow(&show);
        let since = kept.open_since(&show.feed);
        let at = |id: &str, at: i64| Episode { id: id.into(), at, url: format!("https://x/{id}.mp3"), ..Default::default() };
        let (new, old, begun, heard, gone) = (at("new", since + 10), at("old", since - 10), at("begun", since - 99), at("heard", since + 5), at("gone", since + 5));
        kept.left.push(Left { id: "begun".into(), at: 60.0, done: false });
        kept.left.push(Left { id: "heard".into(), at: 600.0, done: true });
        kept.archived.push("gone".into());
        let left: std::collections::HashMap<&str, &Left> = kept.left.iter().map(|l| (l.id.as_str(), l)).collect();
        let archived: std::collections::HashSet<&str> = kept.archived.iter().map(String::as_str).collect();
        let open = |e: &Episode| kept.is_open(e, &show.feed, &left, &archived);
        assert!(open(&new) && open(&begun));
        assert!(!open(&old) && !open(&heard) && !open(&gone));
        assert!(kept.is_begun("begun") && !kept.is_begun("heard"));
        let other = kept.open_since("https://y/feed");
        assert!((chrono::Utc::now().timestamp() - other - OPEN_UNKNOWN_DAYS * 86_400).abs() < 5);
    }

    #[test]
    fn an_address_is_told_from_words() {
        assert!(is_address("https://example.org/feed.xml"));
        assert!(is_address(" feed://example.org/rss "));
        assert!(!is_address("john gruber"));
        assert!(!is_address("https://example.org/a feed"));
    }

    #[test]
    fn an_episode_is_kept_and_let_go() {
        let mut kept = Kept::default();
        let episode = Episode { id: "e1".into(), title: "eins".into(), url: "https://x/1.mp3".into(), ..Default::default() };
        let show = Show { title: "x".into(), feed: "https://x/feed".into(), ..Default::default() };
        assert!(kept.toggle_starred(&episode, &show));
        assert!(kept.is_starred("e1"));
        kept.heard("e1");
        assert!(kept.left("e1").is_some_and(|l| l.done));
        kept.unheard("e1");
        assert!(kept.left("e1").is_none());
        assert!(!kept.toggle_starred(&episode, &show));
        assert!(kept.starred.is_empty());
    }

    #[test]
    fn the_search_reply_is_read() {
        let reply = r#"{"resultCount":2,"results":[
            {"collectionName":"Kessler Radio","artistName":"Radio Rauschen","feedUrl":"https://example.org/feed.xml","artworkUrl600":"https://example.org/a.jpg"},
            {"collectionName":"Without a feed","artistName":"Nobody"}
        ]}"#;
        let shows = shows_in(reply);
        assert_eq!(shows.len(), 1);
        assert_eq!(shows[0].title, "Kessler Radio");
        assert_eq!(shows[0].author, "Radio Rauschen");
        assert_eq!(shows[0].feed, "https://example.org/feed.xml");
        assert_eq!(shows[0].artwork, "https://example.org/a.jpg");
        assert!(shows_in("not json").is_empty());
    }

    /// Only the newest search waits for the directory's turn.
    #[test]
    fn a_search_typed_on_takes_the_waiting_ones_place() {
        let mut searches = Newest { waiting: false, held: None };
        assert!(searches.put("k"), "the first waits");
        assert!(!searches.put("kunst") && !searches.put("kunst und"), "the next leave the waiting to it");
        assert_eq!(searches.take(), Some("kunst und"));
        assert!(searches.put("krempel"), "asked meanwhile: the next waits itself");
    }

    /// Names written down before feeds were read twice over are read so now,
    /// wherever they stand; the rest stays as it was.
    #[test]
    fn names_written_down_escaped_are_read_plain() {
        let show = Show { title: "Kunst &amp; Krempel".into(), author: "A &amp; B".into(), feed: "f".into(), ..Default::default() };
        let episode = Fetched { id: "1".into(), title: "Q&amp;A".into(), url: "https://x/a&amp;b.mp3".into(), show: show.clone(), ..Default::default() };
        let mut kept = Kept { show: vec![show], queue: vec![episode.clone()], starred: vec![episode], ..Default::default() };
        kept.plain_names();
        assert_eq!((kept.show[0].title.as_str(), kept.show[0].author.as_str()), ("Kunst & Krempel", "A & B"));
        assert_eq!((kept.queue[0].title.as_str(), kept.queue[0].show.title.as_str()), ("Q&A", "Kunst & Krempel"));
        assert_eq!(kept.starred[0].url, "https://x/a&amp;b.mp3", "an address is no name");
        let again = kept.clone();
        kept.plain_names();
        assert_eq!(kept, again);
        let new = Show { title: "Kunst und Krempel".into(), feed: "f".into(), ..Default::default() };
        kept.call(&new);
        assert_eq!((&kept.show[0], &kept.queue[0].show, &kept.starred[0].show), (&new, &new, &new));
    }

    #[test]
    fn following_and_leaving() {
        let mut kept = Kept::default();
        let show = Show { title: "a".into(), feed: "https://x/feed".into(), ..Default::default() };
        assert!(kept.toggle(&show));
        assert!(kept.follows("https://x/feed"));
        assert!(!kept.toggle(&show));
        assert!(!kept.follows("https://x/feed"));

        kept.leave("ep", 600.0, 3600.0);
        assert_eq!(kept.left("ep").map(|l| (l.at, l.done)), Some((600.0, false)));
        kept.leave("ep", 3590.0, 3600.0);
        assert_eq!(kept.left("ep").map(|l| (l.at, l.done)), Some((0.0, true)), "near the end counts as heard");
        assert_eq!(kept.left.len(), 1);

        let text = toml::to_string(&kept).unwrap();
        assert_eq!(toml::from_str::<Kept>(&text).unwrap(), kept);
    }

    #[test]
    fn a_list_goes_out_and_comes_back_as_opml() {
        let shows = vec![
            Show { title: "Kessler & Freunde".into(), feed: "https://x/a.xml?b=1&c=2".into(), ..Default::default() },
            Show { title: "Testfunk".into(), feed: "https://x/t.xml".into(), ..Default::default() },
        ];
        let back = shows_in_opml(&opml(&shows));
        assert_eq!(back, shows);
        let other = r#"<opml><body><outline text="Gruppe"><outline title="Eins" xmlUrl="https://e/1"/></outline></body></opml>"#;
        assert_eq!(shows_in_opml(other), vec![Show { title: "Eins".into(), feed: "https://e/1".into(), ..Default::default() }]);
    }

    #[test]
    fn a_date_is_read_whatever_its_weekday() {
        let at = |s: &str| date_of(s).map(|d| d.format("%Y-%m-%d").to_string());
        assert_eq!(at("Sat, 31 Oct 2026 10:00:00 +0000").as_deref(), Some("2026-10-31"));
        assert_eq!(at("Fri, 31 Oct 2026 10:00:00 +0000").as_deref(), Some("2026-10-31"), "the wrong day of the week");
        assert_eq!(at("31 Oct 2026 10:00:00 GMT").as_deref(), Some("2026-10-31"));
        assert_eq!(at("nonsense"), None);
    }

    #[test]
    fn an_episode_keeps_its_kind_in_the_cache() {
        assert!(cached("https://x/a/ep.MP3?token=1").to_string_lossy().ends_with(".mp3"));
        assert!(cached("https://x/a/ep.m4a").to_string_lossy().ends_with(".m4a"));
        assert!(cached("https://x/a/episode").to_string_lossy().ends_with(".mp3"));
        assert_ne!(cached("https://x/1.mp3"), cached("https://x/2.mp3"));
    }
}
