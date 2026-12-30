//! The podcasts in the window: what their view holds, and what the window does
//! for it — searching through the search field, reading feeds, fetching an
//! episode and playing it, its chapters, and keeping where it was left. See
//! [`crate::podcast`] for the rest; the columns are `library::podcast_col`.

use crate::db::models::Track;
use crate::gui::*;
use crate::podcast::{Chapter, Episode, Feed, Fetching, Kept, Show};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Receiver;
use std::time::Instant;

/// The id an episode plays under: no row of the library, so nothing that
/// counts plays or scrobbles takes it for one. The radio's songs are -1.
pub const EPISODE_ID: i64 = -2;

/// How long the search field has to stand still before it is asked.
const TYPED_SECS: f32 = 0.6;

/// How often where an episode stands is written down while it plays.
const KEEP_EVERY_SECS: u64 = 15;

/// How long an episode just started is tried to be put where it is to go.
const SEEK_GIVE_UP_SECS: u64 = 5;

/// How many episodes the second column lists at first, and fetches more of each
/// time it is scrolled to its end, as „zuletzt" in the library does. The sleep
/// timer: at a time, or at the episode's end. `At` keeps the minutes it was set
/// to, for the next step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sleep {
    At(Instant, u64),
    EpisodeEnd,
}

/// Over how many seconds the sound fades before the sleep timer pauses it.
const SLEEP_FADE_SECS: f32 = 8.0;

/// Seconds as minutes, rounded up — „12 min", or „1 min" for the last.
fn text_minutes(seconds: u64) -> String {
    format!("{} min", seconds.div_ceil(60).max(1))
}

/// The second column's order as it was worked out, and for what — see
/// `PodcastPanel::order`.
type KeptOrder = (u64, Vec<(u32, u32)>);

/// How much of an episode has to have come in before it plays as it is fetched:
/// a megabyte, a minute or so of speech.
const STREAM_FROM_BYTES: u64 = 1_000_000;

/// The decoder on an episode's file while it is still being fetched.
type GrowingDecoder = rodio::Decoder<std::io::BufReader<crate::player::growing::Growing>>;

/// How long ago the last look may be for the view to read the feeds again
/// as it opens.
const LOOK_AGAIN_ON_OPEN_SECS: u64 = 5 * 60;

pub const EPISODES_PAGE: usize = 80;

/// An episode and its podcast as the column draws them: where they lie in
/// the feeds, or made for the occasion (the fetched, the starred).
pub type Seen<'a> = (std::borrow::Cow<'a, Episode>, std::borrow::Cow<'a, Show>);

/// An episode under way: of which podcast, the fetch, and how far it is
/// (bytes, of so many).
pub type Underway = (Episode, Show, Receiver<Fetching>, (u64, u64));

type Answer<T> = Receiver<std::result::Result<T, String>>;

/// A podcast followed the search found something in, as the first column
/// lists it.
pub struct FoundShow {
    pub show: Show,
    /// How many of its episodes match.
    pub episodes: usize,
}

/// What the view holds.
#[derive(Default)]
pub struct PodcastPanel {
    /// Counted up whenever a feed is read in, so the list's order kept in
    /// `order` knows when it is old.
    pub feeds_version: u64,
    /// The order of the episodes the second column lists, kept from frame to
    /// frame with what it was worked out for: the podcast's place among those
    /// followed (or 0 for the one chosen) and the episode's place in its feed,
    /// the newest first.
    order: std::cell::RefCell<Option<KeptOrder>>,
    /// How many are „offen", and when that was counted.
    open_counted: std::cell::Cell<Option<(Instant, usize)>>,
    /// Whether the columns show the podcasts.
    pub open: bool,
    /// The podcasts followed and the places left, read when the view opens.
    pub kept: Kept,
    /// What the last search found, while there is one in the field.
    pub found: Option<Vec<Show>>,
    pub searching: Option<Answer<Vec<Show>>>,
    pub typed_at: Option<Instant>,
    /// What the search field asks of the podcasts, read as it is typed: the
    /// followed and their episodes are looked through at once, the directory
    /// once the typing stops.
    pub search: Option<crate::podcast::query::Query>,
    /// Whether each episode looked at so far matches `search`, by its id —
    /// its words folded once, not on every frame.
    matched: std::cell::RefCell<HashMap<String, bool>>,
    /// The podcast whose episodes are shown; none, the newest of all those
    /// followed.
    pub chosen: Option<Show>,
    /// How many more than [`EPISODES_PAGE`] the second column lists, for
    /// having been scrolled to its end.
    pub more: usize,
    /// „heruntergeladen" chosen: the episodes fetched, of whichever podcast.
    pub only_fetched: bool,
    /// „gemerkt": the episodes kept on purpose.
    pub only_starred: bool,
    /// „offen" chosen: what is begun and not finished, and what is out since
    /// the podcast was followed and not begun.
    pub only_open: bool,
    /// „alle abos" chosen in the filters' own column, no podcast yet: the
    /// podcasts followed stand beside it, as the names do beside „alle
    /// künstler:innen".
    pub all_shows: bool,
    /// „informationen" open in the queue's place, `i`.
    pub info_open: bool,
    /// The column with the keyboard, or clicked last — the podcasts 0, the
    /// episodes 1, the episode 2, the queue or what is open in its place 3 —,
    /// which wears the darker plate on what is chosen in it, as the column with
    /// the keyboard does in the music.
    pub focus: usize,
    /// The last of the first three it was, where a narrow window slides back to
    /// as the fourth closes.
    pub before_the_fourth: usize,
    /// Nothing pressed or clicked since the view opened: what it opens on is
    /// chosen (its arrow) but wears no plate, as over the artists when the
    /// window opens — nobody has put a hand anywhere yet.
    pub untouched: bool,
    /// The keyboard on a podcast beside the view that holds, that podcast not
    /// chosen.
    pub(in crate::gui) doorstep: super::doorstep::Doorstep,
    /// The episode the third column held last, drawn while it slides out.
    pub(in crate::gui) page_left: Option<(Episode, Show)>,
    /// The click that just brought a column in, for the second of a double one.
    pub(in crate::gui) opening_click: Option<crate::gui::library::OpeningClick>,
    /// The sleep timer, while it runs: when the episode stops, and the volume
    /// it began fading from.
    pub sleep: Option<Sleep>,
    pub sleep_fade_from: Option<u8>,
    /// The feeds read this session, by their address, and those under way.
    pub feeds: HashMap<String, Feed>,
    pub reading: Vec<(String, Answer<crate::podcast::Reading>)>,
    /// What each feed's server said it last was, to ask next time whether
    /// it changed since.
    pub validators: HashMap<String, crate::podcast::Validators>,
    /// The episode looked at in the third column, and of which podcast.
    pub episode: Option<(Episode, Show)>,
    /// The episodes picked together, as tracks are: with a held command key one
    /// more, with shift all from the one looked at. Two or more, and the third
    /// column does to them all at once.
    pub picked: Vec<(Episode, Show)>,
    /// The queue's own cursor, by episode id, as the music's queue has its
    /// own: stepping through the queue moves only this, not the episode
    /// looked at in the episodes and on its page.
    pub queue_cursor: Option<String>,
    /// Its chapters, by the episode's id, once known; and those being read.
    pub chapters: Option<(String, Vec<Chapter>)>,
    pub chapters_reading: Option<(String, Receiver<Vec<Chapter>>)>,
    /// Moved by the keyboard: the row it went to — an episode's id, or a
    /// podcast's feed — to be scrolled into sight, once, as the list draws
    /// it.
    pub follow: std::cell::RefCell<Option<String>>,
    /// The podcast whose older episodes were asked for, held whole while
    /// it is the one chosen (see `Feed::keep_newest`).
    pub whole: Option<String>,
    /// The podcasts whose feeds would not answer in the round being read, said
    /// together at the foot once it is done.
    pub unreached: Vec<String>,
    /// The feeds the log has as not answering, until they answer again.
    silent: HashSet<String>,
    /// The episode being fetched, of which podcast, and how far.
    pub fetching: Option<Underway>,
    /// Episodes asked to be fetched without playing („herunterladen"), each in
    /// turn, and the one under way — beside a fetch to play, not instead.
    pub to_fetch: std::collections::VecDeque<(Episode, Show)>,
    pub keeping: Option<Underway>,
    /// Where to start the episode being fetched: a chapter clicked before it
    /// was there.
    pub start_at: Option<f64>,
    /// Where the episode just started is to go, once it plays: asked at
    /// once, the seek came before the sound and was lost.
    pub seek_once_playing: Option<(f64, Instant)>,
    /// The episode playing: its id, and its file.
    pub playing: Option<(String, std::path::PathBuf)>,
    pub kept_at: Option<Instant>,
    /// Where the episode playing stood when its place was last written:
    /// paused, it is not written again, so a place the abgleich brought
    /// meanwhile is not undone by the old one standing still here.
    pub kept_place: Option<f64>,
    /// Since when the episode playing sounds without a pause: just played
    /// on, it may still stand where it was left before another device went
    /// further, and the abgleich moves it.
    pub sounding_since: Option<Instant>,
    /// When the feeds were last read again to look for new episodes.
    pub checked_at: Option<Instant>,
    /// How many new episodes each podcast has, by its feed — counted again
    /// when `recount` is set.
    pub new_by_show: HashMap<String, usize>,
    pub recount: bool,
    /// A list asked for to be read in, while the picker is open.
    pub import: Option<Receiver<Option<std::path::PathBuf>>>,
    /// The episode played while it is still fetched: the flag its file's reader
    /// waits on, set once the fetch is over, and its id.
    pub streaming: Option<(std::sync::Arc<std::sync::atomic::AtomicBool>, String)>,
    /// What kind of thing was sounding when the episode being fetched was asked
    /// for — music, the radio, an episode, nothing — and whether it played.
    /// Something else put on since, the episode does not take over when it
    /// arrives; the music's next track is not that.
    pub fetch_asked_over: Option<(u8, bool)>,
    /// When the episode being fetched was asked for, and when the round of
    /// feeds now being read began — for the measurement.
    pub fetch_began: Option<Instant>,
    pub round_began: Option<Instant>,
    /// The round of feeds read as kessler starts: not said at the foot unless
    /// the podcasts show, so starting on the music stays quiet.
    pub quiet_round: bool,
    /// The episode playing as it was asked for, and where it last stood and
    /// how long it is — for putting it back at the head of the queue when
    /// music or the radio takes over.
    pub playing_from: Option<(Episode, Show)>,
    pub last_place: (f64, f64),
    /// The chapters of the episode playing, for the timeline — whichever
    /// episode the third column is looking at.
    pub playing_chapters: Vec<Chapter>,
}

impl PodcastPanel {
    /// A new search, or none: what was matched against the last goes.
    pub fn set_search(&mut self, search: Option<crate::podcast::query::Query>) {
        if self.search != search {
            self.search = search;
            self.matched.borrow_mut().clear();
        }
    }

    /// The search while it looks through the episodes.
    fn episode_search(&self) -> Option<&crate::podcast::query::Query> {
        self.search.as_ref().filter(|q| q.at_home())
    }

    /// Whether `episode` is listed under the search: always, where it does
    /// not look through the episodes.
    fn passes(&self, episode: &Episode, show: &Show) -> bool {
        let Some(search) = self.episode_search() else { return true };
        *self.matched.borrow_mut().entry(episode.id.clone()).or_insert_with(|| search.episode_matches(episode, show))
    }

    /// How many episodes of every podcast followed match the search, the
    /// archived among them only where they are shown — what „alle" would
    /// list under it.
    pub fn matching_total(&self, archived: bool) -> usize {
        self.kept.show.iter().map(|show| self.matching_in(show, archived)).sum()
    }

    /// How many of `show`'s episodes held match the search, the archived
    /// only where they are shown.
    pub fn matching_in(&self, show: &Show, archived: bool) -> usize {
        let Some(feed) = self.feeds.get(&show.feed) else { return 0 };
        feed.episodes.iter().filter(|e| (archived || !self.kept.is_archived(&e.id)) && self.passes(e, show)).count()
    }

    /// Whether the episodes listed are narrowed by the search.
    pub fn narrowed(&self) -> bool {
        self.episode_search().is_some()
    }

    /// Whether anything is under way that the view has to be drawn again
    /// for.
    fn waiting(&self) -> bool {
        self.searching.is_some()
            || !self.reading.is_empty()
            || self.fetching.is_some()
            || self.keeping.is_some()
            || !self.to_fetch.is_empty()
            || self.typed_at.is_some()
            || self.chapters_reading.is_some()
            || self.seek_once_playing.is_some()
            || self.import.is_some()
    }

    /// The episodes the second column lists, each with its podcast: the one
    /// chosen's in its feed's order, or under „alle" those of all followed, the
    /// newest first — so many of them as have been asked for so far — and how
    /// many there are in all.
    ///
    /// With `archived` false, the episodes archived are left out.
    ///
    /// Copied, for the keys and the actions; the column draws from
    /// [`PodcastPanel::episodes_seen`], which copies nothing.
    pub fn episodes(&self, archived: bool) -> (Vec<(Episode, Show)>, usize) {
        let (page, total) = self.episodes_seen(archived);
        (page.into_iter().map(|(e, s)| (e.into_owned(), s.into_owned())).collect(), total)
    }

    /// The same, where they lie: asked on every frame by the column, which
    /// copied eighty episodes and more — their notes with them — each time.
    pub fn episodes_seen(&self, archived: bool) -> (Vec<Seen<'_>>, usize) {
        use std::borrow::Cow;
        if self.only_fetched || self.only_starred || self.only_open {
            let all = self.listed(archived);
            let total = all.len();
            let page = all.into_iter().take(EPISODES_PAGE + self.more).collect();
            return (page, total);
        }
        let shows: Vec<&Show> = match &self.chosen {
            Some(show) => vec![show],
            None => self.kept.show.iter().collect(),
        };
        let key = self.order_key(archived);
        let mut order = self.order.borrow_mut();
        if order.as_ref().is_none_or(|(k, _)| *k != key) {
            let gone: std::collections::HashSet<&str> =
                if archived { std::collections::HashSet::new() } else { self.kept.archived.iter().map(String::as_str).collect() };
            let mut all: Vec<(i64, u32, u32)> = Vec::new();
            for (s, show) in shows.iter().enumerate() {
                let Some(feed) = self.feeds.get(&show.feed) else { continue };
                for (i, e) in feed.episodes.iter().enumerate() {
                    if !gone.contains(e.id.as_str()) && self.passes(e, show) {
                        all.push((crate::podcast::when(e), s as u32, i as u32));
                    }
                }
            }
            all.sort_by_key(|(at, ..)| std::cmp::Reverse(*at));
            if let Some(feed) = self.chosen.as_ref().and_then(|s| self.feeds.get(&s.feed)).filter(|f| f.serial) {
                all.sort_by_key(|&(at, _, i)| {
                    let e = &feed.episodes[i as usize];
                    (e.season.unwrap_or(0), e.number.unwrap_or(0), at)
                });
            }
            *order = Some((key, all.into_iter().map(|(_, s, i)| (s, i)).collect()));
        }
        let Some((_, indices)) = order.as_ref() else { return (Vec::new(), 0) };
        let page = indices
            .iter()
            .take(EPISODES_PAGE + self.more)
            .filter_map(|&(s, i)| {
                let show = shows.get(s as usize)?;
                let episode = self.feeds.get(&show.feed)?.episodes.get(i as usize)?;
                Some((Cow::Borrowed(episode), Cow::Borrowed(*show)))
            })
            .collect();
        (page, indices.len())
    }

    /// What the kept order depends on: which list, whether the archived
    /// are in it, which feeds have been read, which podcasts are followed
    /// and which episodes archived.
    fn order_key(&self, archived: bool) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        archived.hash(&mut h);
        self.feeds_version.hash(&mut h);
        self.chosen.as_ref().map(|s| s.feed.as_str()).hash(&mut h);
        for show in &self.kept.show {
            show.feed.hash(&mut h);
        }
        if !archived {
            self.kept.archived.hash(&mut h);
        }
        self.episode_search().hash(&mut h);
        h.finish()
    }

    /// An episode as its feed has it, where the feed is read and has it:
    /// what is written down of one fetched or bookmarked is only enough to
    /// list and play it — no notes, no wide picture — and its page would
    /// read otherwise than the same episode's reached through „alle".
    fn as_in_feed(&self, episode: Episode, show: Show) -> (std::borrow::Cow<'_, Episode>, std::borrow::Cow<'_, Show>) {
        use std::borrow::Cow;
        let live = self.feeds.get(&show.feed).and_then(|feed| feed.episodes.iter().find(|e| e.id == episode.id));
        match live {
            Some(live) if live.url == episode.url => (Cow::Borrowed(live), Cow::Owned(show)),
            Some(live) => {
                let mut kept = live.clone();
                kept.url = episode.url;
                (Cow::Owned(kept), Cow::Owned(show))
            }
            None => (Cow::Owned(episode), Cow::Owned(show)),
        }
    }

    /// The list the second column shows, the newest first, borrowed where it
    /// can be; with `archived` false, without the archived — known by a set,
    /// not by looking through the archive for each.
    pub(in crate::gui) fn listed(&self, archived: bool) -> Vec<(std::borrow::Cow<'_, Episode>, std::borrow::Cow<'_, Show>)> {
        use std::borrow::Cow;
        let mut all: Vec<(Cow<'_, Episode>, Cow<'_, Show>)> = if self.only_fetched {
            self.kept.fetched_episodes().into_iter().map(|(e, s)| self.as_in_feed(e, s)).collect()
        } else if self.only_starred {
            self.kept.starred.iter().map(crate::podcast::Fetched::episode).map(|(e, s)| self.as_in_feed(e, s)).collect()
        } else if self.only_open {
            let mut open = self.open_episodes();
            open.retain(|(e, s)| self.passes(e, s));
            open.sort_by_key(|(e, _)| (!self.kept.is_begun(&e.id), std::cmp::Reverse(crate::podcast::when(e))));
            return open;
        } else if let Some(show) = &self.chosen {
            self.feeds
                .get(&show.feed)
                .map(|feed| feed.episodes.iter().map(|e| (Cow::Borrowed(e), Cow::Borrowed(show))).collect())
                .unwrap_or_default()
        } else {
            self.kept
                .show
                .iter()
                .filter_map(|show| self.feeds.get(&show.feed).map(|feed| (feed, show)))
                .flat_map(|(feed, show)| feed.episodes.iter().map(move |e| (Cow::Borrowed(e), Cow::Borrowed(show))))
                .collect()
        };
        if !archived && !self.kept.archived.is_empty() {
            let gone: std::collections::HashSet<&str> = self.kept.archived.iter().map(String::as_str).collect();
            all.retain(|(e, _)| !gone.contains(e.id.as_str()));
        }
        all.retain(|(e, s)| self.passes(e, s));
        all.sort_by_key(|(e, _)| std::cmp::Reverse(crate::podcast::when(e)));
        all
    }

    /// The fetched episodes that are archived, while the archived are not
    /// shown: how many, and what they take on the disk. „heruntergeladen" then
    /// says so, rather than a size beside an empty list.
    pub fn fetched_hidden(&self, show_archived: bool) -> (usize, u64) {
        if show_archived {
            return (0, 0);
        }
        let archived: std::collections::HashSet<&str> = self.kept.archived.iter().map(String::as_str).collect();
        self.kept
            .fetched
            .iter()
            .filter(|f| archived.contains(f.id.as_str()))
            .filter_map(|f| std::fs::metadata(crate::podcast::cached(&f.url)).ok())
            .fold((0, 0), |(n, bytes), m| (n + 1, bytes + m.len()))
    }

    /// The episodes „offen", of every podcast followed, in no order.
    fn open_episodes(&self) -> Vec<(std::borrow::Cow<'_, Episode>, std::borrow::Cow<'_, Show>)> {
        use std::borrow::Cow;
        let left: HashMap<&str, &crate::podcast::Left> = self.kept.left.iter().map(|l| (l.id.as_str(), l)).collect();
        let archived: std::collections::HashSet<&str> = self.kept.archived.iter().map(String::as_str).collect();
        self.kept
            .show
            .iter()
            .filter_map(|show| self.feeds.get(&show.feed).map(|feed| (feed, show)))
            .flat_map(|(feed, show)| feed.episodes.iter().map(move |e| (e, show)))
            .filter(|(e, show)| self.kept.is_open(e, &show.feed, &left, &archived))
            .map(|(e, s)| (Cow::Borrowed(e), Cow::Borrowed(s)))
            .collect()
    }

    /// How many are „offen", counted once a second at most.
    pub fn open_count(&self) -> usize {
        let now = std::time::Instant::now();
        if let Some((at, n)) = self.open_counted.get() {
            if now.duration_since(at) < std::time::Duration::from_secs(1) {
                return n;
            }
        }
        let n = self.open_episodes().len();
        self.open_counted.set(Some((now, n)));
        n
    }

    pub(in crate::gui) fn every_episode(&self) -> Vec<(Episode, Show)> {
        self.listed(true).into_iter().map(|(e, s)| (e.into_owned(), s.into_owned())).collect()
    }

    /// Whether `episode` is new: out since the podcasts were last looked at,
    /// and neither begun, heard nor archived.
    pub fn is_new(&self, episode: &Episode) -> bool {
        crate::podcast::when(episode) > self.kept.seen_at && self.kept.left(&episode.id).is_none() && !self.kept.is_archived(&episode.id)
    }

    /// How many new episodes there are, of all podcasts followed.
    pub fn new_total(&self) -> usize {
        self.new_by_show.values().sum()
    }

    /// Count the new episodes of each podcast followed again.
    fn count_new(&mut self) {
        self.recount = false;
        let counts: HashMap<String, usize> = self
            .kept
            .show
            .iter()
            .filter_map(|show| {
                let feed = self.feeds.get(&show.feed)?;
                let n = feed.episodes.iter().filter(|e| self.is_new(e)).count();
                (n > 0).then(|| (show.feed.clone(), n))
            })
            .collect();
        self.new_by_show = counts;
    }

    /// How many episodes `fresh` brings that were not in the feed held of `url`,
    /// and are new; none where nothing was held of it. Not told from the count
    /// of new ones: that grows as well when the program starts and reads what
    /// the disk kept, and when an episode is taken out of the archive.
    fn come_in(&self, url: &str, fresh: &Feed) -> usize {
        let Some(held) = self.feeds.get(url) else { return 0 };
        let known: HashSet<&str> = held.episodes.iter().map(|e| e.id.as_str()).collect();
        fresh.episodes.iter().filter(|e| !known.contains(e.id.as_str()) && self.is_new(e)).count()
    }

    /// Whether the feed at `url` is being read.
    pub fn reading_feed(&self, url: &str) -> bool {
        self.reading.iter().any(|(u, _)| u == url)
    }
}

impl GuiApp {
    /// Whether the columns show the podcasts.
    pub fn showing_podcasts(&self) -> bool {
        self.podcasts.open
    }

    /// „podcasts" in the masthead's switch: the radio and the iPod put
    /// away, the search field let go of, and every feed followed read.
    pub fn show_podcasts(&mut self) {
        self.read_from(false, false);
        if let Err(e) = self.close_filter() {
            self.set_status(format!("{e}"));
        }
        self.podcasts.kept = Kept::read();
        if self.podcasts.kept.seen_at == 0 {
            self.podcasts.kept.seen_at = chrono::Utc::now().timestamp();
            self.podcasts.kept.write();
        }
        self.podcasts.open = true;
        self.podcasts.untouched = true;
        self.switch_sides(View::Music, View::Podcasts);
        let shows: Vec<Show> = self.podcasts.kept.show.iter().filter(|s| self.with_all(&s.feed)).cloned().collect();
        for show in &shows {
            self.read_feed(show);
        }
        let stale = self.podcasts.checked_at.is_none_or(|at| at.elapsed().as_secs() >= LOOK_AGAIN_ON_OPEN_SECS);
        if stale && self.check_every().is_some() {
            self.check_for_episodes();
        }
        self.podcasts.recount = true;
        self.archive_episodes();
    }

    /// Let go of the episodes fetched longer ago than „geladene behalten" says,
    /// as the view opens.
    pub(in crate::gui) fn archive_episodes(&mut self) {
        let Ok(days) = self.config.ui.podcast_keep.parse::<u64>() else { return };
        let mut spared: Vec<std::path::PathBuf> = self.podcasts.playing.iter().map(|(_, path)| path.clone()).collect();
        let kept = Kept::read();
        spared.extend(kept.starred.iter().map(|s| crate::podcast::cached(&s.url)));
        spared.extend(kept.held.iter().map(|url| crate::podcast::cached(url)));
        let gone = crate::podcast::forget_older(days, &spared);
        if gone > 0 {
            self.note(crate::gui::log::Kind::Podcast, tr!("{} heruntergeladene folgen nach {} tagen gelöscht", gone, days));
        }
    }

    /// Every episode fetched let go of (menu → podcasts), the one playing
    /// aside.
    pub(in crate::gui) fn forget_all_episodes(&mut self) {
        let playing = self.podcasts.playing.as_ref().map(|(_, path)| path.clone());
        crate::podcast::forget_all(playing.as_deref());
        let mut kept = Kept::read();
        kept.held.clear();
        kept.write();
        self.podcasts.kept = kept;
        self.set_notice(tr!("heruntergeladene folgen gelöscht"));
        self.note(crate::gui::log::Kind::Podcast, tr!("heruntergeladene folgen gelöscht"));
    }

    /// Back or ahead in the episode playing by `seconds`.
    pub fn skip_episode(&mut self, seconds: f64) {
        if !self.playing_episode() {
            return;
        }
        let length = self.player.duration().as_secs_f64();
        let at = (self.player.position().as_secs_f64() + seconds).clamp(0.0, (length - 1.0).max(0.0));
        self.player.seek_to(at);
    }

    /// The podcasts followed as an OPML file on the desktop (else in the home
    /// folder), shown where it lies.
    pub(in crate::gui) fn export_podcasts(&mut self) {
        let kept = Kept::read();
        if kept.show.is_empty() {
            self.set_status(tr!("keinem podcast gefolgt"));
            return;
        }
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
        let desktop = home.join("Desktop");
        let dir = if desktop.is_dir() { desktop } else { home };
        let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M");
        let path = dir.join(format!("kessler-podcasts-{stamp}.opml"));
        match std::fs::write(&path, crate::podcast::opml(&kept.show)) {
            Ok(()) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.set_notice(tr!("podcasts gespeichert: {}", name));
                self.note(crate::gui::log::Kind::Podcast, tr!("podcasts gespeichert: {}", path.display().to_string()));
                let _ = crate::gui::reveal::show(&path);
            }
            Err(e) => self.set_status(format!("{e}")),
        }
    }

    /// Ask for an OPML file, and follow every podcast it names.
    pub(in crate::gui) fn import_podcasts(&mut self) {
        if self.podcasts.import.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let prompt = tr!("podcast-liste wählen (opml)");
        std::thread::spawn(move || {
            let _ = tx.send(crate::gui::folder::ask_playlist(prompt));
        });
        self.podcasts.import = Some(rx);
    }

    /// Take in the list asked for, once the picker has answered.
    fn take_podcast_import(&mut self) {
        let Some(asking) = &self.podcasts.import else { return };
        let picked = match asking.try_recv() {
            Ok(picked) => picked,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        self.podcasts.import = None;
        let Some(path) = picked else { return };
        let shows = match std::fs::read(&path) {
            Ok(bytes) => crate::podcast::shows_in_opml(&String::from_utf8_lossy(&bytes)),
            Err(e) => {
                self.set_status(format!("{e}"));
                return;
            }
        };
        if shows.is_empty() {
            self.set_status(tr!("keine podcasts in der datei"));
            return;
        }
        let mut kept = Kept::read();
        let found = shows.len();
        let mut added = 0;
        for show in shows {
            if !kept.follows(&show.feed) {
                kept.follow(&show);
                added += 1;
                if self.podcasts.open && self.with_all(&show.feed) {
                    self.read_feed(&show);
                }
            }
        }
        kept.write();
        self.podcasts.kept = kept;
        self.set_status(tr!("{} von {} podcasts neu gefolgt", added, found));
        self.note(crate::gui::log::Kind::Podcast, tr!("{} von {} podcasts neu gefolgt", added, found));
    }

    /// Every podcast's picture let go of and fetched again.
    pub(in crate::gui) fn reload_podcast_pictures(&mut self) {
        crate::podcast::forget_artwork();
        crate::gui::library::forget_decoded_pictures();
        let shows = Kept::read().show;
        for show in &shows {
            let artwork = self.podcasts.feeds.get(&show.feed).map(|f| f.artwork.clone()).unwrap_or_default();
            let mut show = show.clone();
            if !artwork.is_empty() {
                show.artwork = artwork.clone();
            }
            crate::podcast::fetch_artwork(&show, &artwork);
        }
        self.set_notice(tr!("bilder werden neu geladen"));
    }

    /// Back to the library (or wherever the switch goes): what was found
    /// and what was read is let go of, the episode playing plays on.
    pub(in crate::gui) fn leave_podcasts(&mut self) {
        if !self.podcasts.open {
            return;
        }
        self.podcasts.open = false;
        self.switch_sides(View::Podcasts, View::Music);
        self.podcasts.found = None;
        self.podcasts.searching = None;
        self.podcasts.typed_at = None;
        self.podcasts.set_search(None);
        let mut kept = Kept::read();
        kept.seen_at = chrono::Utc::now().timestamp();
        kept.write_soon();
        self.podcasts.kept = kept;
        self.podcasts.recount = true;
        if self.query().is_some() {
            if let Err(e) = self.close_filter() {
                self.set_status(format!("{e}"));
            }
        }
    }

    /// The podcasts switched off: what was read of the feeds goes, every
    /// episode of every one with all it says, and the memory with it —
    /// switched on again, they are read afresh at once. Off they stayed in
    /// memory as long as kessler ran.
    pub(in crate::gui) fn forget_feeds(&mut self) {
        self.podcasts.feeds = HashMap::new();
        self.podcasts.reading = Vec::new();
        self.podcasts.found = None;
        self.let_the_episode_go();
        self.podcasts.page_left = None;
        self.podcasts.picked = Vec::new();
        self.podcasts.chapters = None;
        self.podcasts.chapters_reading = None;
        self.podcasts.whole = None;
        self.podcasts.validators = HashMap::new();
        self.podcasts.checked_at = None;
        self.podcasts.feeds_version += 1;
        crate::podcast::give_back_memory();
    }

    /// „ältere folgen laden": `show`'s feed read again and held whole while
    /// it is the one chosen.
    pub(in crate::gui) fn load_older(&mut self, show: &Show) {
        self.podcasts.whole = Some(show.feed.clone());
        if !self.podcasts.reading_feed(&show.feed) {
            self.podcasts.reading.push((show.feed.clone(), crate::podcast::fetch_feed_later(&show.feed, None, false)));
        }
    }

    /// A feed followed has moved for good, to `to`: everything kept by its
    /// old address takes the new one, so nobody has to follow it again
    /// (as AntennaPod does on a permanent redirect; `itunes:new-feed-url`
    /// too). Returns the new address.
    fn feed_moved(&mut self, from: &str, to: &str) -> String {
        let mut kept = Kept::read();
        if !kept.follows(from) || kept.follows(to) {
            return from.to_string();
        }
        let mut name = from.to_string();
        for show in &mut kept.show {
            if show.feed == from {
                show.feed = to.to_string();
                name = show.title.clone();
            }
        }
        for f in kept.fetched.iter_mut().chain(kept.queue.iter_mut()).chain(kept.starred.iter_mut()) {
            if f.show.feed == from {
                f.show.feed = to.to_string();
            }
        }
        if let Some(at) = kept.followed_at.remove(from) {
            kept.followed_at.insert(to.to_string(), at);
        }
        kept.write();
        self.podcasts.kept = kept;
        if let Some(chosen) = self.podcasts.chosen.as_mut().filter(|c| c.feed == from) {
            chosen.feed = to.to_string();
        }
        if let Some(feed) = self.podcasts.feeds.remove(from) {
            self.podcasts.feeds.insert(to.to_string(), feed);
        }
        self.podcasts.validators.remove(from);
        if self.podcasts.whole.as_deref() == Some(from) {
            self.podcasts.whole = Some(to.to_string());
        }
        let _ = std::fs::remove_file(crate::podcast::cached_feed_path(from));
        self.note(crate::gui::log::Kind::Podcast, tr!("{} ist umgezogen: {}", name, to));
        to.to_string()
    }

    /// The search field changed while the podcasts show: asked once it
    /// stands still.
    pub(in crate::gui) fn podcasts_typed(&mut self) {
        let search = self.query().and_then(|q| crate::podcast::query::Query::parse(&q));
        self.podcasts.set_search(search);
        self.podcasts.typed_at = Some(Instant::now());
    }

    /// Nothing found, neither among the podcasts followed nor in the
    /// directory: perhaps a slip, and those followed are looked through for
    /// what was probably meant.
    fn forgive_a_slip(&mut self) {
        let archived = self.config.ui.podcast_show_archived;
        let Some(search) = self.podcasts.search.clone().filter(|q| q.at_home()) else { return };
        let found = self.podcasts_found();
        if found.is_none_or(|(followed, directory)| !followed.is_empty() || !directory.is_empty()) {
            return;
        }
        let mut lines = Vec::new();
        for show in &self.podcasts.kept.show {
            lines.push(crate::db::sought::line(&[&show.title, &show.author]));
            let Some(feed) = self.podcasts.feeds.get(&show.feed) else { continue };
            let shown = feed.episodes.iter().filter(|e| archived || !self.podcasts.kept.is_archived(&e.id));
            lines.extend(shown.map(|e| crate::db::sought::line(&[&e.title, &show.title])));
        }
        if let Some(meant) = crate::db::sought::meant(&search.term, &lines) {
            self.podcasts.set_search(Some(search.meaning(&meant)));
        }
    }

    /// Every feed followed read again, quietly, for new episodes: at the start,
    /// every half hour while kessler runs, and as the view opens after a while.
    /// What was read stays shown until the new comes.
    ///
    /// Also asked for by hand: menu → podcasts, or „aktualisieren" at the head
    /// of the podcasts' column.
    pub(in crate::gui) fn check_for_episodes(&mut self) {
        self.podcasts.checked_at = Some(Instant::now());
        self.podcasts.quiet_round = false;
        self.archive_episodes();
        if !self.podcasts.open {
            self.podcasts.kept = Kept::read();
        }
        let shows: Vec<Show> = self.podcasts.kept.show.iter().filter(|s| self.with_all(&s.feed)).cloned().collect();
        let before = self.podcasts.reading.len();
        for show in &shows {
            if !self.podcasts.reading_feed(&show.feed) {
                let held = self.podcasts.feeds.contains_key(&show.feed);
                let since = held.then(|| self.podcasts.validators.get(&show.feed).cloned()).flatten();
                self.podcasts.reading.push((show.feed.clone(), crate::podcast::fetch_feed_later(&show.feed, since, !held)));
            }
        }
        let asked = self.podcasts.reading.len() - before;
        if asked > 0 {
            crate::player::watch::note(format!("neue folgen suchen: {asked} feeds"));
            self.podcasts.round_began = Some(Instant::now());
        }
    }

    /// How often new episodes are looked for, as the podcasts' tab says; `None`
    /// for only when asked.
    fn check_every(&self) -> Option<u64> {
        self.config.ui.podcast_check.parse::<u64>().ok().map(|minutes| minutes.max(1) * 60)
    }

    /// Whether the feeds are being read just now.
    pub fn checking_for_episodes(&self) -> bool {
        !self.podcasts.reading.is_empty()
    }

    /// What the podcasts are doing out of sight, for the foot's line where
    /// last.fm says its: an episode being fetched and how far, or feeds being
    /// read; nothing while neither.
    pub fn podcast_standing(&self) -> Option<String> {
        if !self.config.ui.podcasts {
            return None;
        }
        if let Some((_, _, _, (have, of))) = &self.podcasts.fetching {
            let how_far = if *of > 0 { format!("{} %", have * 100 / of) } else { format!("{:.1} mb", *have as f64 / 1_000_000.0) };
            return Some(tr!("podcasts  lädt {}", how_far));
        }
        if let Some((_, _, _, (have, of))) = &self.podcasts.keeping {
            let how_far = if *of > 0 { format!("{} %", have * 100 / of) } else { format!("{:.1} mb", *have as f64 / 1_000_000.0) };
            return Some(match self.podcasts.to_fetch.len() {
                0 => tr!("podcasts  lädt herunter {}", how_far),
                n => tr!("podcasts  lädt herunter {} · noch {} folgen", how_far, n),
            });
        }
        match self.podcasts.reading.len() {
            0 => None,
            _ if self.podcasts.quiet_round && !self.podcasts.open => None,
            1 => Some(tr!("podcasts  sehe nach neuen folgen").to_string()),
            n => Some(tr!("podcasts  sehe nach neuen folgen · {} feeds", n)),
        }
    }

    /// Whether `feed` is read with all the others: not where it points into
    /// the home network ([`crate::net::in_home_network`]), unless its podcast
    /// is the one open. An address from the sync file could otherwise have
    /// this machine call on the router or another box at home, again and
    /// again; such a feed is read when its podcast is chosen.
    fn with_all(&self, feed: &str) -> bool {
        !crate::net::in_home_network(feed) || self.podcasts.chosen.as_ref().is_some_and(|c| c.feed == feed)
    }

    /// Read `show`'s feed, unless it is read or being read.
    fn read_feed(&mut self, show: &Show) {
        if self.podcasts.feeds.contains_key(&show.feed) || self.podcasts.reading_feed(&show.feed) {
            return;
        }
        self.podcasts.reading.push((show.feed.clone(), crate::podcast::fetch_feed_later(&show.feed, None, true)));
    }

    /// A podcast chosen in the first column, or „alle" (`None`).
    pub fn choose_podcast(&mut self, show: Option<Show>) {
        if let Some(show) = &show {
            self.read_feed(show);
        }
        if let Some(whole) = self.podcasts.whole.take_if(|w| show.as_ref().is_none_or(|s| s.feed != *w)) {
            let kept = &self.podcasts.kept;
            if let Some(feed) = self.podcasts.feeds.get_mut(&whole) {
                feed.keep_newest(|e| kept.is_begun(&e.id));
            }
            self.podcasts.feeds_version += 1;
            crate::podcast::give_back_memory();
        }
        if let Some(show) = &show {
            self.podcasts.doorstep.last = Some(show.feed.clone());
        }
        self.podcasts.doorstep.standing = false;
        self.nav_hand = None;
        self.podcasts.chosen = show;
        self.podcasts.all_shows = false;
        self.podcasts.only_fetched = false;
        self.podcasts.only_starred = false;
        self.podcasts.only_open = false;
        self.podcasts.more = 0;
        self.podcasts.picked.clear();
        self.keep_the_episode_listed();
    }

    /// `i` in the podcasts: „informationen" in the queue's place, about the
    /// podcast playing, or put away again. It takes the log's place too, as the
    /// log takes its.
    pub fn podcast_info(&mut self) {
        if self.in_sight(Fourth::Artist) {
            self.close_podcast_info();
            return;
        }
        self.put_sides(Sides::default());
        self.podcasts.info_open = true;
        let show = self.podcasts.playing_from.clone().filter(|(e, _)| self.playing_this_episode(&e.id)).map(|(_, s)| s).or_else(|| self.podcasts.chosen.clone());
        if let Some(show) = show.filter(|s| !self.podcasts.feeds.contains_key(&s.feed)) {
            self.read_feed(&show);
        }
    }

    /// „informationen" put away, and the place it had with it.
    pub fn close_podcast_info(&mut self) {
        self.podcasts.info_open = false;
        self.close_beneath();
    }

    /// „heruntergeladen" chosen in the first column: the episodes fetched.
    pub fn choose_fetched(&mut self) {
        self.podcasts.chosen = None;
        self.podcasts.all_shows = false;
        self.podcasts.only_fetched = true;
        self.podcasts.only_starred = false;
        self.podcasts.only_open = false;
        self.podcasts.more = 0;
        self.podcasts.picked.clear();
        self.keep_the_episode_listed();
    }

    /// Let go of an episode's file, to have the room back; not of the one
    /// playing.
    pub fn forget_episode(&mut self, episode: &Episode) {
        if self.playing_this_episode(&episode.id) {
            return;
        }
        let file = crate::podcast::cached(&episode.url);
        if file.is_file() {
            crate::podcast::forget(&file);
            self.note(crate::gui::log::Kind::Podcast, tr!("datei gelöscht: {}", episode.title));
        }
        if self.podcasts.kept.is_held(&episode.url) {
            let mut kept = Kept::read();
            kept.let_go(&episode.url);
            kept.write();
            self.podcasts.kept = kept;
        }
    }

    /// „datei löschen", asked for: playing, it stops first — where it was
    /// is kept, so played again it is fetched anew and goes on from there —
    /// and still coming in, its fetch is let go of with what came. The
    /// one asked for wants the room back; only by itself, archived, is a
    /// playing one's file left alone (see [`Self::forget_episode`]).
    pub fn delete_episode_file(&mut self, episode: &Episode) {
        if self.playing_this_episode(&episode.id) {
            self.keep_episode_place();
            self.player.stop();
            self.podcasts.playing = None;
        }
        if self.podcasts.fetching.as_ref().is_some_and(|(e, ..)| e.id == episode.id) {
            if let Some((done, _)) = self.podcasts.streaming.take() {
                done.store(true, std::sync::atomic::Ordering::Release);
            }
            self.podcasts.fetching = None;
            self.player.set_reach(None);
            let _ = std::fs::remove_file(crate::podcast::cached(&episode.url).with_extension("part"));
        }
        let waiting = self.podcasts.to_fetch.len();
        self.podcasts.to_fetch.retain(|(e, _)| e.id != episode.id);
        let mut called_off = self.podcasts.to_fetch.len() < waiting;
        if self.podcasts.keeping.take_if(|(e, ..)| e.id == episode.id).is_some() {
            let _ = std::fs::remove_file(crate::podcast::cached(&episode.url).with_extension("part"));
            called_off = true;
        }
        if called_off {
            self.set_notice(tr!("„{}“ wird nicht heruntergeladen", episode.title));
        }
        self.forget_episode(episode);
        self.podcasts.recount = true;
    }

    /// Archive `episode`, or take it out of the archive. Archived, its file
    /// goes too where the podcasts' tab says so — not while it plays.
    pub fn archive_episode(&mut self, episode: &Episode) {
        let mut kept = Kept::read();
        let now = kept.toggle_archived(&episode.id);
        kept.write();
        self.podcasts.kept = kept;
        if now && self.config.ui.podcast_archive_forgets && !self.podcasts.kept.is_starred(&episode.id) {
            self.forget_episode(episode);
        }
        self.podcasts.recount = true;
        self.note(crate::gui::log::Kind::Podcast, if now { tr!("archiviert: {}", episode.title) } else { tr!("nicht mehr archiviert: {}", episode.title) });
        self.set_notice(if now { tr!("archiviert") } else { tr!("nicht mehr archiviert") });
    }

    /// The episodes picked archived all — or, were they all archived already,
    /// all taken out of the archive.
    pub fn archive_picked(&mut self) {
        let picked = std::mem::take(&mut self.podcasts.picked);
        let mut kept = Kept::read();
        let all_in = picked.iter().all(|(e, _)| kept.is_archived(&e.id));
        for (episode, _) in &picked {
            if kept.is_archived(&episode.id) == all_in {
                kept.toggle_archived(&episode.id);
            }
        }
        kept.write();
        self.podcasts.kept = kept;
        if !all_in && self.config.ui.podcast_archive_forgets {
            for (episode, _) in &picked {
                if !self.podcasts.kept.is_starred(&episode.id) {
                    self.forget_episode(episode);
                }
            }
        }
        self.podcasts.recount = true;
        let n = picked.len();
        let said = if all_in { tr!("{} folgen nicht mehr archiviert", n) } else { tr!("{} folgen archiviert", n) };
        self.note(crate::gui::log::Kind::Podcast, said.clone());
        self.set_notice(said);
    }

    /// The episodes picked into the podcasts' queue, in the list's order, those
    /// not in it already.
    pub fn queue_picked(&mut self) {
        let picked = std::mem::take(&mut self.podcasts.picked);
        let mut kept = Kept::read();
        let mut added = 0;
        for (episode, show) in &picked {
            if !kept.is_queued(&episode.id) && !self.playing_this_episode(&episode.id) {
                kept.toggle_queued(episode, show);
                added += 1;
            }
        }
        kept.write();
        self.podcasts.kept = kept;
        self.set_notice(tr!("{} folgen in der warteschlange", added));
    }

    /// The files of the episodes picked let go of; not the one playing.
    /// The episodes picked that are neither there nor being fetched.
    pub(in crate::gui) fn picked_to_fetch(&self) -> Vec<(Episode, Show)> {
        self.podcasts.picked.iter().filter(|(e, _)| !crate::podcast::cached(&e.url).is_file() && !self.fetching_now(&e.id)).cloned().collect()
    }

    pub fn forget_picked(&mut self) {
        let picked = std::mem::take(&mut self.podcasts.picked);
        for (episode, _) in &picked {
            self.forget_episode(episode);
        }
    }

    /// What a right click on an episode in the second column offers — for the
    /// ones picked, where it landed on one of several.
    pub(in crate::gui) fn episode_menu(&self, at: usize) -> Vec<(&'static str, bool)> {
        let archived = self.config.ui.podcast_show_archived;
        let (list, _) = self.podcasts.episodes(archived);
        let Some((episode, _)) = list.get(at) else { return Vec::new() };
        let kept = &self.podcasts.kept;
        if self.among_the_picked(&episode.id) {
            let all_archived = self.podcasts.picked.iter().all(|(e, _)| kept.is_archived(&e.id));
            let mut entries = vec![
                (tr!("markierte in die warteschlange"), true),
                (if all_archived { tr!("markierte zurückholen") } else { tr!("markierte archivieren") }, true),
            ];
            entries.extend(self.picked_marks_menu());
            return entries;
        }
        let mut entries = vec![
            (tr!("abspielen"), true),
            (if kept.is_queued(&episode.id) { tr!("aus der warteschlange") } else { tr!("in die warteschlange") }, true),
            (if kept.is_archived(&episode.id) { tr!("zurückholen") } else { tr!("archivieren") }, true),
            (tr!("ab hier archivieren"), true),
        ];
        entries.extend(self.marks_menu(episode));
        entries
    }

    /// The same on a row of the podcasts' queue: played, taken out, all of it
    /// emptied, and the episode's own as in the list. The one playing stays
    /// where it is.
    pub(in crate::gui) fn queued_episode_menu(&self, at: usize) -> Vec<(&'static str, bool)> {
        let rows = self.podcast_queue_rows();
        let Some((episode, _)) = rows.get(at) else { return Vec::new() };
        let kept = &self.podcasts.kept;
        let empty = (tr!("warteschlange leeren"), !kept.queue.is_empty() || !kept.spent.is_empty());
        if self.among_the_picked(&episode.id) {
            let mut entries = vec![(tr!("markierte entfernen"), true), empty];
            entries.extend(self.picked_marks_menu());
            return entries;
        }
        let waits = !self.playing_this_episode(&episode.id);
        let mut entries = vec![(tr!("abspielen"), waits), (tr!("entfernen"), waits), empty];
        entries.extend(self.marks_menu(episode));
        entries
    }

    /// Whether a menu on this episode is about all those picked: several are,
    /// and it is one of them.
    fn among_the_picked(&self, id: &str) -> bool {
        self.podcasts.picked.len() > 1 && self.podcasts.picked.iter().any(|(e, _)| e.id == id)
    }

    /// What both menus end with for the episodes picked: their files, the
    /// bookmark, heard or not. [`Self::picked_marks_chosen`] does them.
    fn picked_marks_menu(&self) -> [(&'static str, bool); 3] {
        let (picked, kept) = (&self.podcasts.picked, &self.podcasts.kept);
        let all_starred = picked.iter().all(|(e, _)| kept.is_starred(&e.id));
        let all_heard = picked.iter().all(|(e, _)| kept.left(&e.id).is_some_and(|l| l.done));
        [
            if self.picked_to_fetch().is_empty() {
                (tr!("dateien der markierten löschen"), picked.iter().any(|(e, _)| crate::podcast::cached(&e.url).is_file()))
            } else {
                (tr!("markierte herunterladen"), true)
            },
            (if all_starred { tr!("markierte nicht mehr merken") } else { tr!("markierte merken") }, true),
            (if all_heard { tr!("markierte als ungehört") } else { tr!("markierte als gehört") }, true),
        ]
    }

    fn picked_marks_chosen(&mut self, chosen: usize) {
        match chosen {
            0 => {
                let to_fetch = self.picked_to_fetch();
                if to_fetch.is_empty() {
                    self.forget_picked();
                } else {
                    self.fetch_to_keep(to_fetch);
                }
            }
            1 => self.star_picked(),
            _ => self.mark_picked_heard(),
        }
    }

    /// The same three for one episode. [`Self::marks_chosen`] does them.
    fn marks_menu(&self, episode: &Episode) -> [(&'static str, bool); 3] {
        let kept = &self.podcasts.kept;
        [
            if crate::podcast::cached(&episode.url).is_file() {
                (tr!("datei löschen"), true)
            } else if self.keeping_said(&episode.id).is_some() {
                (tr!("herunterladen abbrechen"), true)
            } else {
                (tr!("herunterladen"), !self.fetching_now(&episode.id))
            },
            (if kept.is_starred(&episode.id) { tr!("nicht mehr merken") } else { tr!("merken|folge") }, true),
            (if kept.left(&episode.id).is_some_and(|l| l.done) { tr!("als ungehört markieren") } else { tr!("als gehört markieren") }, true),
        ]
    }

    fn marks_chosen(&mut self, episode: Episode, show: Show, chosen: usize) {
        match chosen {
            0 if crate::podcast::cached(&episode.url).is_file() || self.keeping_said(&episode.id).is_some() => self.delete_episode_file(&episode),
            0 => self.fetch_to_keep(vec![(episode, show)]),
            1 => self.star_episode(&episode, &show),
            _ => {
                let heard = self.podcasts.kept.left(&episode.id).is_some_and(|l| l.done);
                self.mark_heard(&episode, !heard);
            }
        }
    }

    /// What was chosen in that menu.
    pub(in crate::gui) fn episode_menu_chosen(&mut self, at: usize, chosen: usize) {
        let archived = self.config.ui.podcast_show_archived;
        let (list, _) = self.podcasts.episodes(archived);
        let Some((episode, show)) = list.get(at).cloned() else { return };
        if self.among_the_picked(&episode.id) {
            match chosen {
                0 => self.queue_picked(),
                1 => self.archive_picked(),
                n => self.picked_marks_chosen(n - 2),
            }
            return;
        }
        match chosen {
            0 => {
                self.choose_episode(episode.clone(), show.clone());
                self.fetch_and_play(episode, show, None);
            }
            1 => self.queue_episode(&episode, &show),
            2 => self.archive_episode(&episode),
            3 => self.archive_from(at),
            n => self.marks_chosen(episode, show, n - 4),
        }
    }

    /// What was chosen in the queue's.
    pub(in crate::gui) fn queued_episode_menu_chosen(&mut self, at: usize, chosen: usize) {
        let Some((episode, show)) = self.podcast_queue_rows().get(at).cloned() else { return };
        if self.among_the_picked(&episode.id) {
            match chosen {
                0 => self.take_picked_out_of_episode_queue(),
                1 => self.clear_episode_queue(),
                n => self.picked_marks_chosen(n - 2),
            }
            return;
        }
        match chosen {
            0 => self.play_queued_episode(episode, show),
            1 => self.take_out_of_episode_queue(&episode.id),
            2 => self.clear_episode_queue(),
            n => self.marks_chosen(episode, show, n - 3),
        }
    }

    /// The episode at `at` in the list and every one after it — older —
    /// archived, so a long „alle" can be cleared down.
    fn archive_from(&mut self, at: usize) {
        let archived = self.config.ui.podcast_show_archived;
        let mut all = self.podcasts.every_episode();
        if !archived {
            all.retain(|(e, _)| !self.podcasts.kept.is_archived(&e.id));
        }
        let mut kept = Kept::read();
        let mut newly: Vec<Episode> = Vec::new();
        for (episode, _) in all.into_iter().skip(at) {
            if !kept.is_archived(&episode.id) && !kept.is_starred(&episode.id) {
                kept.toggle_archived(&episode.id);
                newly.push(episode);
            }
        }
        kept.write();
        self.podcasts.kept = kept;
        self.podcasts.recount = true;
        self.podcasts.picked.clear();
        if self.config.ui.podcast_archive_forgets {
            for episode in &newly {
                self.forget_episode(episode);
            }
        }
        self.note(crate::gui::log::Kind::Podcast, tr!("{} folgen archiviert", newly.len()));
        self.set_notice(tr!("{} folgen archiviert", newly.len()));
    }

    /// The episode playing where it lives: the podcasts open, it among the
    /// newest or else among those of its podcast, and looked at in the third
    /// column. The keyboard goes to its row, or to its page where neither list
    /// has it.
    pub(in crate::gui) fn show_playing_episode(&mut self) {
        let Some((episode, show)) = self.podcasts.playing_from.clone() else { return };
        if !self.showing_podcasts() {
            self.show_podcasts();
        } else if let Err(e) = self.close_filter() {
            self.set_status(format!("{e}"));
        }
        let archived = self.config.ui.podcast_show_archived;
        let listed = |app: &Self| app.podcasts.episodes_seen(archived).0.iter().any(|(e, _)| e.id == episode.id);
        self.choose_podcast(None);
        let mut found = listed(self);
        if !found && self.podcasts.kept.follows(&show.feed) {
            self.choose_podcast(Some(show.clone()));
            found = listed(self);
            if !found {
                self.choose_podcast(None);
            }
        }
        self.podcasts.untouched = false;
        self.podcasts.focus = if found { 1 } else { 2 };
        if found {
            self.podcasts.follow.replace(Some(episode.id.clone()));
        }
        self.choose_episode(episode, show);
    }

    /// Whether the episode looked at has gone from everywhere it could be shown
    /// from: its podcast not followed nor chosen, not fetched, queued, kept or
    /// playing.
    fn looked_at_is_gone(&self) -> bool {
        let Some((episode, show)) = &self.podcasts.episode else { return false };
        let kept = &self.podcasts.kept;
        !kept.follows(&show.feed)
            && self.podcasts.chosen.as_ref().is_none_or(|c| c.feed != show.feed)
            && !crate::podcast::cached(&episode.url).is_file()
            && !kept.is_queued(&episode.id)
            && !kept.is_starred(&episode.id)
            && !self.playing_this_episode(&episode.id)
    }

    /// The podcasts followed in the order the first column's head asks for:
    /// whose newest episode came out last first, or by name.
    pub(in crate::gui) fn shows_in_order(&self) -> Vec<Show> {
        let mut shows = self.podcasts.kept.show.clone();
        match self.config.ui.podcast_order.as_str() {
            "a-z" => shows.sort_by_key(|s| s.title.to_lowercase()),
            "z-a" => shows.sort_by_key(|s| std::cmp::Reverse(s.title.to_lowercase())),
            _ => {
                let newest = |s: &Show| self.podcasts.feeds.get(&s.feed).map_or(0, |f| f.episodes.iter().map(crate::podcast::when).max().unwrap_or(0));
                shows.sort_by_cached_key(|s| std::cmp::Reverse(newest(s)));
            }
        }
        shows
    }

    /// The first column under a search: the podcasts followed the search
    /// found anything in — its name or author, or so many of its episodes —
    /// in the column's order, and what the directory found besides them,
    /// without those followed. The rest are left out: with a long list of
    /// them, the directory's were pushed out of sight. `None` while the
    /// column shows its own list, with nothing typed.
    pub(in crate::gui) fn podcasts_found(&self) -> Option<(Vec<FoundShow>, Vec<Show>)> {
        let search = self.podcasts.search.as_ref()?;
        let archived = self.config.ui.podcast_show_archived;
        let followed: Vec<FoundShow> = if search.at_home() {
            self.shows_in_order()
                .into_iter()
                .filter_map(|show| {
                    let episodes = self.podcasts.matching_in(&show, archived);
                    let lit = episodes > 0 || search.show_matches(&show);
                    lit.then_some(FoundShow { show, episodes })
                })
                .collect()
        } else {
            Vec::new()
        };
        let directory: Vec<Show> = match &self.podcasts.found {
            Some(found) => found.iter().filter(|s| !self.podcasts.kept.follows(&s.feed)).cloned().collect(),
            _ => Vec::new(),
        };
        Some((followed, directory))
    }

    /// The podcasts the first column lists, in its order: those followed, or
    /// under a search those it found something in and then the directory's.
    /// What a podcast's right-click menu counts by.
    pub(in crate::gui) fn podcasts_listed(&self) -> Vec<Show> {
        match self.podcasts_found() {
            Some((followed, directory)) => followed.into_iter().map(|f| f.show).chain(directory).collect(),
            None => self.shows_in_order(),
        }
    }

    /// How many episodes of the podcasts followed match the search, for
    /// „folgen" among what it found; `None` where it does not look through the
    /// episodes or none matches.
    pub(in crate::gui) fn found_episodes(&self) -> Option<usize> {
        if !self.podcasts.narrowed() {
            return None;
        }
        Some(self.podcasts.matching_total(self.config.ui.podcast_show_archived)).filter(|n| *n > 0)
    }

    /// The first column's order one step on: zuletzt, a–z, z–a.
    pub(in crate::gui) fn turn_podcast_order(&mut self) {
        self.config.ui.podcast_order = match self.config.ui.podcast_order.as_str() {
            "zuletzt" => "a-z",
            "a-z" => "z-a",
            _ => "zuletzt",
        }
        .to_string();
        self.save_config();
    }

    /// Back to the newest where the view shown has been switched off (`[ui]
    /// podcast_open` and the others): the columns would go on showing a view
    /// nobody can see chosen.
    pub(in crate::gui) fn leave_hidden_podcast_view(&mut self) {
        let ui = &self.config.ui;
        let panel = &self.podcasts;
        if (panel.only_open && !ui.podcast_open) || (panel.only_fetched && !ui.podcast_fetched) || (panel.only_starred && !ui.podcast_starred) {
            self.choose_podcast(None);
        }
    }

    /// Whether „gemerkt" stands over the podcasts: asked for, and something is
    /// kept or it is the one shown.
    pub(in crate::gui) fn starred_row(&self) -> bool {
        self.config.ui.podcast_starred && (!self.podcasts.kept.starred.is_empty() || self.podcasts.only_starred)
    }

    /// „offen" chosen in the first column.
    pub fn choose_open(&mut self) {
        self.podcasts.chosen = None;
        self.podcasts.all_shows = false;
        self.podcasts.only_fetched = false;
        self.podcasts.only_starred = false;
        self.podcasts.only_open = true;
        self.podcasts.more = 0;
        self.podcasts.picked.clear();
        self.keep_the_episode_listed();
    }

    /// Put `episode` of `show` on the clipboard to be passed on: its title and
    /// podcast, and an address anyone can open — its page, where the feed names
    /// one, else its sound.
    pub fn share_episode(&mut self, ctx: &egui::Context, episode: &Episode, show: &Show) {
        let page = self
            .podcasts
            .feeds
            .get(&show.feed)
            .and_then(|feed| feed.episodes.iter().find(|e| e.id == episode.id))
            .map(|e| e.link.clone())
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| episode.link.clone());
        let address = if page.is_empty() { episode.url.clone() } else { page };
        ctx.copy_text(format!("„{}“ — {}\n{}", episode.title, show.title, address));
        self.set_status(tr!("link kopiert"));
    }

    /// „gemerkt" chosen in the first column.
    pub fn choose_starred(&mut self) {
        self.podcasts.chosen = None;
        self.podcasts.all_shows = false;
        self.podcasts.only_fetched = false;
        self.podcasts.only_starred = true;
        self.podcasts.only_open = false;
        self.podcasts.more = 0;
        self.podcasts.picked.clear();
        self.keep_the_episode_listed();
    }

    /// Keep `episode` on purpose, or not any more.
    pub fn star_episode(&mut self, episode: &Episode, show: &Show) {
        let mut kept = Kept::read();
        let now = kept.toggle_starred(episode, show);
        kept.write();
        self.podcasts.kept = kept;
        self.set_notice(if now { tr!("gemerkt: {}", episode.title) } else { tr!("nicht mehr gemerkt: {}", episode.title) });
    }

    /// The episodes picked kept on purpose — or, were they all, not any
    /// more.
    pub fn star_picked(&mut self) {
        let picked = std::mem::take(&mut self.podcasts.picked);
        let mut kept = Kept::read();
        let all_in = picked.iter().all(|(e, _)| kept.is_starred(&e.id));
        for (episode, show) in &picked {
            if kept.is_starred(&episode.id) == all_in {
                kept.toggle_starred(episode, show);
            }
        }
        kept.write();
        self.podcasts.kept = kept;
    }

    /// `episode` heard to its end, or not heard after all.
    pub fn mark_heard(&mut self, episode: &Episode, heard: bool) {
        let mut kept = Kept::read();
        if heard {
            kept.heard(&episode.id);
        } else {
            kept.unheard(&episode.id);
        }
        kept.write();
        self.podcasts.kept = kept;
        self.podcasts.recount = true;
    }

    /// The episodes picked heard — or, were they all, not heard.
    pub fn mark_picked_heard(&mut self) {
        let picked = std::mem::take(&mut self.podcasts.picked);
        let mut kept = Kept::read();
        let all_heard = picked.iter().all(|(e, _)| kept.left(&e.id).is_some_and(|l| l.done));
        for (episode, _) in &picked {
            if all_heard {
                kept.unheard(&episode.id);
            } else {
                kept.heard(&episode.id);
            }
        }
        kept.write();
        self.podcasts.kept = kept;
        self.podcasts.recount = true;
    }

    /// The sleep timer one step on: off, 15, 30, 60 minutes, the episode's end,
    /// off.
    pub fn step_sleep(&mut self) {
        let minutes = |m: u64| Sleep::At(Instant::now() + std::time::Duration::from_secs(m * 60), m);
        self.podcasts.sleep = match self.podcasts.sleep {
            None => Some(minutes(15)),
            Some(Sleep::At(_, 15)) => Some(minutes(30)),
            Some(Sleep::At(_, 30)) => Some(minutes(60)),
            Some(Sleep::At(..)) => Some(Sleep::EpisodeEnd),
            Some(Sleep::EpisodeEnd) => None,
        };
        if let Some(from) = self.podcasts.sleep_fade_from.take() {
            self.player.set_volume(from);
        }
    }

    /// Five minutes more on the sleep timer, from the foot. Set for the
    /// episode's end, it becomes what is left of the episode and five
    /// minutes. Fading out already, the sound comes back.
    pub fn sleep_longer(&mut self) {
        let five = std::time::Duration::from_secs(5 * 60);
        self.podcasts.sleep = match self.podcasts.sleep {
            Some(Sleep::At(at, chosen)) => Some(Sleep::At(at.max(Instant::now()) + five, chosen)),
            Some(Sleep::EpisodeEnd) => {
                let left = self.player.duration().saturating_sub(self.player.position());
                Some(Sleep::At(Instant::now() + left + five, 0))
            }
            None => None,
        };
        if let Some(from) = self.podcasts.sleep_fade_from.take() {
            self.player.set_volume(from);
        }
    }

    /// The sleep timer off, from the foot; fading out already, the sound
    /// comes back.
    pub fn sleep_off(&mut self) {
        self.podcasts.sleep = None;
        if let Some(from) = self.podcasts.sleep_fade_from.take() {
            self.player.set_volume(from);
        }
    }

    /// What the sleep timer says, for its row.
    pub fn sleep_said(&self) -> String {
        match self.podcasts.sleep {
            None => tr!("einschlafen: aus").to_string(),
            Some(Sleep::EpisodeEnd) => tr!("einschlafen: am ende der folge").to_string(),
            Some(Sleep::At(at, _)) => {
                let left = at.saturating_duration_since(Instant::now()).as_secs();
                tr!("einschlafen in {}", text_minutes(left))
            }
        }
    }

    /// How long the sleep timer has left, short enough to stand small beside
    /// „einschlafen" on the episode's page: „15 min", „am ende"; empty while
    /// it is off.
    pub fn sleep_note(&self) -> String {
        match self.podcasts.sleep {
            None => String::new(),
            Some(Sleep::EpisodeEnd) => tr!("am ende").to_string(),
            Some(Sleep::At(at, _)) => text_minutes(at.saturating_duration_since(Instant::now()).as_secs()),
        }
    }

    /// How far a download to keep has come, short, to stand small beside
    /// „abbrechen": „9 %", or „wartet" while it waits its turn.
    pub fn keeping_note(&self, id: &str) -> Option<String> {
        if let Some((_, _, _, (have, of))) = self.podcasts.keeping.as_ref().filter(|(e, ..)| e.id == id) {
            return Some(if *of > 0 { format!("{} %", have * 100 / of) } else { format!("{:.1} mb", *have as f64 / 1_000_000.0) });
        }
        self.podcasts.to_fetch.iter().any(|(e, _)| e.id == id).then(|| tr!("wartet").to_string())
    }

    /// The sleep timer at the foot, while it runs: how long is left, in the
    /// words of its own row — seen from every view, not only beside the
    /// episode.
    pub fn sleep_standing(&self) -> Option<String> {
        self.podcasts.sleep.as_ref().map(|_| self.sleep_said())
    }

    /// Fade out over the last seconds and pause, once the time is up.
    fn tend_sleep(&mut self, ctx: &egui::Context) {
        if self.podcasts.sleep.is_some() && self.podcasts.playing.is_none() && !self.playing_episode() && self.podcasts.fetching.is_none() {
            self.podcasts.sleep = None;
            if let Some(from) = self.podcasts.sleep_fade_from.take() {
                self.player.set_volume(from);
            }
            return;
        }
        let Some(Sleep::At(at, _)) = self.podcasts.sleep else { return };
        let left = at.saturating_duration_since(Instant::now()).as_secs_f32();
        if left <= SLEEP_FADE_SECS {
            let from = *self.podcasts.sleep_fade_from.get_or_insert(self.player.volume());
            if left <= 0.0 {
                if self.player.state() == crate::player::PlaybackState::Playing {
                    self.player.toggle_pause();
                }
                self.player.set_volume(from);
                self.podcasts.sleep = None;
                self.podcasts.sleep_fade_from = None;
                self.set_notice(tr!("eingeschlafen"));
                return;
            }
            self.player.set_volume((f32::from(from) * left / SLEEP_FADE_SECS).round() as u8);
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
    }

    /// Let go of the files of every episode archived (the podcasts' tab,
    /// as „archivierte löschen" is switched on).
    pub(in crate::gui) fn forget_archived(&mut self) {
        let kept = Kept::read();
        let playing = self.podcasts.playing.as_ref().map(|(id, _)| id.clone());
        for fetched in &kept.fetched {
            if kept.is_archived(&fetched.id) && playing.as_deref() != Some(fetched.id.as_str()) {
                crate::podcast::forget(&crate::podcast::cached(&fetched.url));
            }
        }
    }

    /// Put `episode` into the podcasts' queue, or take it out.
    pub fn queue_episode(&mut self, episode: &Episode, show: &Show) {
        if self.playing_this_episode(&episode.id) && !self.podcasts.kept.is_queued(&episode.id) {
            self.set_notice(tr!("läuft gerade: {}", episode.title));
            return;
        }
        let mut kept = Kept::read();
        let now = kept.toggle_queued(episode, show);
        kept.write();
        self.podcasts.kept = kept;
        self.set_notice(if now { tr!("in der warteschlange: {}", episode.title) } else { tr!("aus der warteschlange: {}", episode.title) });
    }

    /// Put down the episodes carried, or a row of the podcasts' queue, at `at`
    /// in that queue. Ones already in it move there.
    pub(in crate::gui) fn drop_episodes(&mut self, at: usize) {
        let Some(carried) = self.dragging.take() else { return };
        let mut kept = Kept::read();
        match carried {
            crate::gui::Dragged::QueuedEpisode(from) => {
                if from >= kept.queue.len() {
                    return;
                }
                let to = if at > from { at - 1 } else { at };
                let row = kept.queue.remove(from);
                kept.queue.insert(to.min(kept.queue.len()), row);
            }
            crate::gui::Dragged::Episodes(episodes) => {
                let mut at = at.min(kept.queue.len());
                let mut added = 0;
                for (episode, show) in episodes {
                    if self.playing_this_episode(&episode.id) {
                        continue;
                    }
                    kept.spent.retain(|s| s.id != episode.id);
                    if let Some(was) = kept.queue.iter().position(|q| q.id == episode.id) {
                        kept.queue.remove(was);
                        if was < at {
                            at -= 1;
                        }
                    }
                    kept.queue.insert(at.min(kept.queue.len()), crate::podcast::Fetched::of(&episode, &show));
                    at += 1;
                    added += 1;
                }
                self.set_notice(match added {
                    1 => tr!("1 folge eingereiht").to_string(),
                    n => tr!("{} folgen eingereiht", n),
                });
                if added > 0 {
                    self.put_sides(Sides::default());
                    self.podcasts.info_open = false;
                    if !self.config.ui.podcast_queue {
                        self.config.ui.podcast_queue = true;
                        self.save_config();
                    }
                }
            }
            _ => return,
        }
        kept.write();
        self.podcasts.kept = kept;
    }

    /// A row of the podcasts' queue carried up or down by `by`, from the
    /// keyboard, as the music's queue carries its rows.
    pub fn carry_queued_episode(&mut self, id: &str, by: i32) {
        let mut kept = Kept::read();
        let Some(from) = kept.queue.iter().position(|q| q.id == id) else { return };
        let to = (from as i64 + i64::from(by)).clamp(0, kept.queue.len() as i64 - 1) as usize;
        if to == from {
            return;
        }
        let row = kept.queue.remove(from);
        kept.queue.insert(to, row);
        kept.write();
        self.podcasts.kept = kept;
    }

    /// The rows of what comes, among `ids`, carried together up or down
    /// by `by`, each keeping its place among the others; at an end they
    /// stop.
    pub fn carry_queued_episodes(&mut self, ids: &[String], by: i32) {
        let mut kept = Kept::read();
        let mut moved = false;
        for _ in 0..by.unsigned_abs() {
            let mut at: Vec<usize> = kept.queue.iter().enumerate().filter(|(_, q)| ids.contains(&q.id)).map(|(i, _)| i).collect();
            if at.is_empty() {
                return;
            }
            if by > 0 {
                if at.last().is_some_and(|&last| last + 1 >= kept.queue.len()) {
                    break;
                }
                at.reverse();
                for i in at {
                    kept.queue.swap(i, i + 1);
                }
            } else {
                if at.first() == Some(&0) {
                    break;
                }
                for i in at {
                    kept.queue.swap(i, i - 1);
                }
            }
            moved = true;
        }
        if moved {
            kept.write();
            self.podcasts.kept = kept;
        }
    }

    /// Take a played episode out of the queue's played rows.
    pub fn forget_spent(&mut self, id: &str) {
        let mut kept = Kept::read();
        kept.spent.retain(|s| s.id != id);
        kept.write();
        self.podcasts.kept = kept;
    }

    /// Empty the podcasts' queue, what it has played with it.
    pub fn clear_episode_queue(&mut self) {
        let mut kept = Kept::read();
        kept.queue.clear();
        kept.spent.clear();
        kept.write();
        self.podcasts.kept = kept;
    }

    /// The next in the podcasts' queue played. It stays in the queue, saying
    /// „lädt", until it starts — see [`Self::play_episode`]. Whether there was
    /// one.
    fn play_next_queued(&mut self) -> bool {
        let Some((episode, show)) = Kept::read().queue.first().map(crate::podcast::Fetched::episode) else {
            return false;
        };
        self.fetch_and_play(episode, show, None);
        true
    }

    /// A queued episode played now. It keeps its place in the queue while
    /// it is fetched, saying so, and leaves the queue once it starts; one
    /// that cannot be fetched stays where it was.
    pub fn play_queued_episode(&mut self, episode: Episode, show: Show) {
        self.choose_episode(episode.clone(), show.clone());
        self.fetch_and_play(episode, show, None);
    }

    /// Follow `show`, or let it go.
    pub fn follow_podcast(&mut self, show: &Show) {
        let mut kept = Kept::read();
        let now = kept.toggle(show);
        kept.write();
        self.podcasts.kept = kept;
        if now {
            self.read_feed(show);
        } else {
            let _ = std::fs::remove_file(crate::podcast::cached_feed_path(&show.feed));
        }
        let said = if now { tr!("{} gefolgt", show.title) } else { tr!("{} nicht mehr gefolgt", show.title) };
        self.note(crate::gui::log::Kind::Podcast, said.clone());
        self.set_notice(said);
    }

    /// An episode looked at in the third column: its chapters, from the feed
    /// or from the file it points at.
    pub fn choose_episode(&mut self, episode: Episode, show: Show) {
        if !episode.chapters.is_empty() {
            self.podcasts.chapters = Some((episode.id.clone(), episode.chapters.clone()));
            self.podcasts.chapters_reading = None;
        } else if !episode.chapters_url.is_empty() {
            let known = self.podcasts.chapters.as_ref().is_some_and(|(id, _)| *id == episode.id);
            if !known {
                self.podcasts.chapters = None;
                self.podcasts.chapters_reading = Some((episode.id.clone(), crate::podcast::chapters_later(&episode.chapters_url, &show.feed)));
            }
        } else {
            let file = crate::podcast::cached(&episode.url);
            let in_file = if file.is_file() { crate::podcast::chapters_in_file(&file) } else { Vec::new() };
            self.podcasts.chapters = (!in_file.is_empty()).then(|| (episode.id.clone(), in_file));
            self.podcasts.chapters_reading = None;
        }
        self.podcasts.episode = Some((episode, show));
    }

    /// „herunterladen": episodes fetched in the background, without playing, one
    /// after the other, and kept once there — heard, their files stay (see
    /// [`Kept::held`]). One there already is only marked to be kept.
    pub fn fetch_to_keep(&mut self, episodes: Vec<(Episode, Show)>) {
        let mut kept = Kept::read();
        let mut asked: Vec<String> = Vec::new();
        for (episode, show) in episodes {
            kept.hold(&episode.url);
            if crate::podcast::cached(&episode.url).is_file() {
                kept.fetched_now(&episode, &show);
            } else if !self.fetching_now(&episode.id) {
                asked.push(episode.title.clone());
                self.podcasts.to_fetch.push_back((episode, show));
            }
        }
        kept.write();
        self.podcasts.kept = kept;
        match asked.as_slice() {
            [] => {}
            [one] => self.set_notice(tr!("„{}“ wird heruntergeladen", one)),
            many => self.set_notice(tr!("{} folgen werden heruntergeladen", many.len())),
        }
    }

    /// Whether the episode `id` is being fetched, to play or to keep, or
    /// waits to be.
    pub fn fetching_now(&self, id: &str) -> bool {
        let panel = &self.podcasts;
        panel.fetching.as_ref().is_some_and(|(e, ..)| e.id == id) || panel.keeping.as_ref().is_some_and(|(e, ..)| e.id == id) || panel.to_fetch.iter().any(|(e, _)| e.id == id)
    }

    /// Where an episode asked for with „herunterladen" stands, for its row and its
    /// page: how far, or that it waits its turn. `None` where it is not
    /// among them.
    pub fn keeping_said(&self, id: &str) -> Option<String> {
        if let Some((_, _, _, (have, of))) = self.podcasts.keeping.as_ref().filter(|(e, ..)| e.id == id) {
            let how_far = if *of > 0 { format!("{} %", have * 100 / of) } else { format!("{:.1} mb", *have as f64 / 1_000_000.0) };
            return Some(tr!("lädt herunter {}", how_far));
        }
        self.podcasts.to_fetch.iter().any(|(e, _)| e.id == id).then(|| tr!("lädt gleich herunter").to_string())
    }

    /// Once a frame: the next episode asked for with „herunterladen" started once
    /// the one before is in, and the one under way followed — whether the
    /// podcasts show or not.
    fn tend_fetches_to_keep(&mut self) {
        if self.podcasts.keeping.is_none() {
            while let Some((episode, show)) = self.podcasts.to_fetch.pop_front() {
                if crate::podcast::cached(&episode.url).is_file() || self.podcasts.fetching.as_ref().is_some_and(|(e, ..)| e.id == episode.id) {
                    continue;
                }
                let rx = crate::podcast::fetch_episode(&episode.url, episode.bytes, &show.feed);
                self.podcasts.keeping = Some((episode, show, rx, (0, 0)));
                break;
            }
        }
        let Some((episode, show, rx, progress)) = &mut self.podcasts.keeping else { return };
        let mut ended: Option<std::result::Result<(), String>> = None;
        while let Ok(said) = rx.try_recv() {
            match said {
                Fetching::Under(have, of) => *progress = (have, of),
                Fetching::Done(_) => ended = Some(Ok(())),
                Fetching::Failed(why) => ended = Some(Err(why)),
            }
        }
        let (episode, show) = (episode.clone(), show.clone());
        match ended {
            Some(Ok(())) => {
                self.podcasts.keeping = None;
                let mut kept = Kept::read();
                kept.fetched_now(&episode, &show);
                kept.write();
                self.podcasts.kept = kept;
                self.note(crate::gui::log::Kind::Podcast, tr!("heruntergeladen: {} — {}", show.title, episode.title));
            }
            Some(Err(why)) => {
                self.podcasts.keeping = None;
                tracing::warn!("podcast episode {}: {why}", episode.url);
                let said = tr!("„{}“ lässt sich gerade nicht herunterladen", episode.title);
                self.note(crate::gui::log::Kind::Podcast, format!("{said} ({why})"));
                self.set_notice(said);
            }
            None => {}
        }
    }

    /// An episode asked for: fetched into the cache, then played (see
    /// [`Self::tend_podcasts`]) — from `at` seconds, else where it was left.
    pub fn fetch_and_play(&mut self, episode: Episode, show: Show, at: Option<f64>) {
        if let Some((_, id)) = self.podcasts.streaming.take() {
            if self.playing_this_episode(&id) {
                self.keep_episode_place();
                self.podcasts.playing = None;
                if self.player.state() == crate::player::PlaybackState::Playing {
                    self.player.toggle_pause();
                }
            }
        }
        self.podcasts.to_fetch.retain(|(e, _)| e.id != episode.id);
        let rx = match self.podcasts.keeping.take_if(|(e, ..)| e.id == episode.id) {
            Some((_, _, rx, _)) => rx,
            None => crate::podcast::fetch_episode(&episode.url, episode.bytes, &show.feed),
        };
        let there = crate::podcast::cached(&episode.url).is_file();
        crate::player::watch::note(format!(
            "folge laden: {} — {}{}",
            show.title,
            episode.title,
            if there {
                " · schon da".to_string()
            } else if episode.bytes > 0 {
                format!(" · {:.0} mb", episode.bytes as f64 / 1e6)
            } else {
                String::new()
            }
        ));
        self.podcasts.fetch_began = Some(Instant::now());
        self.podcasts.start_at = at;
        self.podcasts.fetch_asked_over = Some(self.sounding_now());
        self.podcasts.fetching = Some((episode, show, rx, (0, 0)));
    }

    /// What kind of thing sounds now — 0 nothing, 1 music, 2 the radio,
    /// 3 an episode — and whether it plays.
    fn sounding_now(&self) -> (u8, bool) {
        let kind = if self.player.on_air().is_some() {
            2
        } else if self.playing_episode() {
            3
        } else if self.player.library_track().is_some() {
            1
        } else {
            0
        };
        (kind, self.player.state() == crate::player::PlaybackState::Playing)
    }

    /// Whether music or the radio was put on since the episode being fetched
    /// was asked for: then it is not to take over as it arrives.
    fn something_else_put_on(&self) -> bool {
        let now = self.sounding_now();
        let other = now.1 && now.0 != 3;
        other && self.podcasts.fetch_asked_over.as_ref().is_some_and(|before| *before != now)
    }

    /// Whether an episode of the podcast at `feed` is playing — its row in
    /// the first column lit as an artist's is while their track plays.
    pub fn sounding_podcast(&self, feed: &str) -> bool {
        self.playing_episode() && self.podcasts.playing_from.as_ref().is_some_and(|(_, show)| show.feed == feed)
    }

    /// Whether `id` is the episode playing.
    pub fn playing_this_episode(&self, id: &str) -> bool {
        self.playing_episode() && self.podcasts.playing.as_ref().is_some_and(|(playing, _)| playing == id)
    }

    /// A chapter clicked: there at once in the episode playing, else the
    /// episode fetched and started there.
    pub fn play_chapter(&mut self, episode: Episode, show: Show, start: f64) {
        if self.playing_this_episode(&episode.id) {
            self.player.seek_to(start);
            if self.player.state() != crate::player::PlaybackState::Playing {
                self.player.toggle_pause();
            }
            return;
        }
        self.fetch_and_play(episode, show, Some(start));
    }

    /// Play a fetched episode beside the queue, taken up where it was left.
    ///
    /// `growing`, the decoder on its file while that is still being fetched:
    /// then it plays from the start, as far as has come in.
    fn play_episode(&mut self, episode: &Episode, show: &Show, path: std::path::PathBuf, growing: Option<GrowingDecoder>) {
        let played_before = self.podcasts.playing_from.clone();
        if let Some((before, file)) = self.podcasts.playing.take() {
            let kept = Kept::read();
            if before != episode.id && self.config.ui.podcast_keep == "gehört" && kept.left(&before).is_some_and(|l| l.done) && !kept.is_starred(&before) && !kept.holds_file(&file) {
                crate::podcast::forget(&file);
            }
        }
        let now = chrono::Local::now().naive_local();
        let track = Track {
            id: EPISODE_ID,
            path: path.clone(),
            title: episode.title.clone(),
            artist: if show.author.is_empty() { show.title.clone() } else { crate::podcast::feed::unescape(&show.author) },
            album_artist: String::new(),
            album: show.title.clone(),
            genre: "podcast".into(),
            year: None,
            track_number: None,
            disc_number: None,
            duration_secs: episode.seconds.unwrap_or(0) as f64,
            bitrate: None,
            sample_rate: None,
            file_size: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
            format: "podcast".into(),
            rating: 0,
            play_count: 0,
            last_played: None,
            date_added: now,
            date_modified: now,
            file_hash: None,
            has_artwork: false,
        };
        let streaming = growing.is_some();
        crate::player::watch::note(format!(
            "folge: {} — {} · {} · {} · {}",
            show.title,
            episode.title,
            episode.url,
            if streaming { "spielt beim laden" } else { "ganz geladen" },
            path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
        ));
        match growing {
            Some(source) => self.player.play_aside_growing(track, source),
            None => {
                if let Err(e) = self.player.play_aside(track) {
                    self.set_notice(e.to_string());
                    return;
                }
                let left = Kept::read().left(&episode.id).filter(|l| !l.done && l.at > 0.0).map(|l| l.at);
                self.podcasts.seek_once_playing = self.podcasts.start_at.take().or(left).map(|at| (at, Instant::now()));
            }
        }
        let tagged = if streaming { path.with_extension("part") } else { path.clone() };
        self.podcasts.playing_chapters = if !episode.chapters.is_empty() {
            episode.chapters.clone()
        } else if let Some((_, known)) = self.podcasts.chapters.as_ref().filter(|(id, _)| *id == episode.id) {
            known.clone()
        } else {
            let in_file = crate::podcast::chapters_in_file(&tagged);
            let looked = self.podcasts.episode.as_ref().is_some_and(|(e, _)| e.id == episode.id);
            if looked && !in_file.is_empty() && self.podcasts.chapters_reading.is_none() {
                self.podcasts.chapters = Some((episode.id.clone(), in_file.clone()));
            }
            in_file
        };
        self.podcasts.playing = Some((episode.id.clone(), path));
        self.podcasts.playing_from = Some((episode.clone(), show.clone()));
        self.podcasts.last_place = (0.0, 0.0);
        self.podcasts.kept_at = Some(Instant::now());
        self.podcasts.kept_place = None;
        self.podcasts.sounding_since = None;
        crate::podcast::fetch_episode_art(&episode.artwork, &show.feed);
        let mut kept = Kept::read();
        let was = (kept.queue.clone(), kept.spent.clone());
        let before = played_before.filter(|(e, _)| e.id != episode.id);
        kept.go_to(episode, before.as_ref().map(|(e, s)| crate::podcast::Fetched::of(e, s)));
        let moved = (kept.queue.clone(), kept.spent.clone()) != was;
        let unbegun = kept.left(&episode.id).is_none();
        if unbegun {
            kept.leave(&episode.id, 0.0, 0.0);
        }
        if moved || unbegun {
            kept.write();
            self.podcasts.kept = kept;
            self.podcasts.recount = true;
        }
    }

    /// Start the episode being fetched once enough of it is in, where it is
    /// to start from its start — one to be taken up further in waits for
    /// all of it, as a seek past what has come in would wait for the fetch
    /// — and while it plays, tell the player how far it may be skipped.
    fn stream_what_comes_in(&mut self) {
        let Some((episode, show, _, (have, of))) = &self.podcasts.fetching else { return };
        let (episode, show, have, of) = (episode.clone(), show.clone(), *have, *of);
        if self.podcasts.streaming.as_ref().is_some_and(|(_, id)| *id == episode.id) {
            if self.playing_this_episode(&episode.id) {
                let length = self.player.duration().as_secs_f64();
                let reach = if of > 0 { length * (have as f64 / of as f64).min(1.0) } else { 0.0 };
                self.player.set_reach(Some(reach));
            }
            return;
        }
        let from_start = self.podcasts.start_at.is_none() && !Kept::read().left(&episode.id).is_some_and(|l| !l.done && l.at > 0.0);
        if !from_start || have < STREAM_FROM_BYTES || self.something_else_put_on() {
            return;
        }
        let path = crate::podcast::cached(&episode.url);
        let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("mp3").to_string();
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let Ok(source) = crate::player::growing::open(&path.with_extension("part"), std::sync::Arc::clone(&done), of, &kind) else {
            self.podcasts.streaming = Some((done, String::new()));
            return;
        };
        self.keep_episode_place();
        self.podcasts.streaming = Some((done, episode.id.clone()));
        self.play_episode(&episode, &show, path, Some(source));
    }

    /// Where the chapters of the episode playing start, as shares of its length
    /// — none for anything else.
    pub fn playing_chapter_starts(&self) -> Vec<f32> {
        if !self.playing_episode() || self.podcasts.playing.is_none() {
            return Vec::new();
        }
        let length = self.player.duration().as_secs_f64();
        if length <= 0.0 {
            return Vec::new();
        }
        self.podcasts.playing_chapters.iter().map(|c| (c.start / length).clamp(0.0, 1.0) as f32).collect()
    }

    /// On to the beginning of a chapter of the episode playing; false where
    /// its file cannot be sought in.
    pub(in crate::gui) fn go_to_chapter(&mut self, chapter: usize) -> bool {
        self.podcasts.playing_chapters.get(chapter).is_none_or(|chapter| self.player.seek_to(chapter.start))
    }

    /// Whether what plays is an episode.
    pub fn playing_episode(&self) -> bool {
        self.player.current_track().is_some_and(|t| t.id == EPISODE_ID)
    }

    /// Once a frame: a search whose typing has stopped goes out, what came
    /// back is taken in, a fetched episode starts, and where the one playing
    /// stands is written down now and then.
    pub(in crate::gui) fn tend_podcasts(&mut self, ctx: &egui::Context) {
        self.take_podcast_import();
        self.tend_sleep(ctx);
        if self.podcasts.open && self.looked_at_is_gone() {
            self.let_the_episode_go();
            self.podcasts.chapters = None;
        }
        if let (true, Some(every)) = (self.config.ui.podcasts, self.check_every()) {
            match self.podcasts.checked_at {
                Some(at) if at.elapsed().as_secs() < every => {
                    ctx.request_repaint_after(std::time::Duration::from_secs(every.saturating_sub(at.elapsed().as_secs()) + 1));
                }
                at => {
                    self.check_for_episodes();
                    self.podcasts.quiet_round = at.is_none();
                }
            }
        }
        if self.podcasts.recount {
            self.podcasts.count_new();
        }
        self.tend_fetches_to_keep();
        if !self.podcasts.open && self.podcasts.playing.is_none() && self.podcasts.fetching.is_none() && self.podcasts.reading.is_empty() {
            return;
        }
        if let Some(at) = self.podcasts.typed_at {
            if at.elapsed().as_secs_f32() >= TYPED_SECS {
                self.podcasts.typed_at = None;
                match self.podcasts.search.clone().map(|q| q.term) {
                    Some(term) if crate::podcast::is_address(&term) => {
                        let url = term.trim().replacen("feed://", "https://", 1);
                        self.podcasts.searching = Some(crate::podcast::show_at_later(&url));
                    }
                    Some(term) => self.podcasts.searching = Some(crate::podcast::search_later(&term)),
                    None => {
                        self.podcasts.found = None;
                        self.podcasts.searching = None;
                    }
                }
            }
        }
        if let Some(rx) = &self.podcasts.searching {
            match rx.try_recv() {
                Ok(Ok(found)) => {
                    self.podcasts.found = Some(found);
                    self.podcasts.searching = None;
                    self.forgive_a_slip();
                }
                Ok(Err(e)) => {
                    self.set_notice(e);
                    self.podcasts.searching = None;
                    self.forgive_a_slip();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.podcasts.searching = None,
            }
        }
        let mut read: Vec<(String, std::result::Result<crate::podcast::Reading, String>)> = Vec::new();
        self.podcasts.reading.retain(|(url, rx)| match rx.try_recv() {
            Ok(Ok(cached @ crate::podcast::Reading::Cached { .. })) => {
                read.push((url.clone(), Ok(cached)));
                true
            }
            Ok(answer) => {
                read.push((url.clone(), answer));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
        });
        let mut grown = Vec::new();
        for (url, answer) in read {
            if matches!(answer, Ok(crate::podcast::Reading::Unchanged | crate::podcast::Reading::Fresh { .. })) {
                self.podcasts.silent.remove(&url);
            }
            match answer {
                Ok(crate::podcast::Reading::Unchanged) => {}
                Ok(crate::podcast::Reading::Cached { feed, validators }) => {
                    if !self.podcasts.feeds.contains_key(&url) {
                        self.podcasts.validators.insert(url.clone(), validators);
                        self.podcasts.feeds.insert(url, feed);
                        self.podcasts.feeds_version += 1;
                        self.podcasts.recount = true;
                    }
                }
                Ok(crate::podcast::Reading::Fresh { feed, validators, moved }) => {
                    let url = match moved {
                        Some(to) if to != url => self.feed_moved(&url, &to),
                        _ => url,
                    };
                    let show = self.podcasts.kept.show.iter().chain(self.podcasts.chosen.iter()).find(|s| s.feed == url).cloned();
                    if let Some(show) = show {
                        crate::podcast::fetch_artwork(&show, &feed.artwork);
                    }
                    let mut feed = feed;
                    let kept = &self.podcasts.kept;
                    let whole = self.podcasts.whole.as_deref() == Some(url.as_str());
                    let mut on_disk = if whole { feed.clone() } else { Feed::default() };
                    if whole {
                        on_disk.keep_newest(|e| kept.is_begun(&e.id));
                    } else {
                        feed.keep_newest(|e| kept.is_begun(&e.id));
                        on_disk = feed.clone();
                    }
                    if self.podcasts.kept.follows(&url) {
                        let n = self.podcasts.come_in(&url, &on_disk);
                        if let Some(show) = self.podcasts.kept.show.iter().find(|s| n > 0 && s.feed == url) {
                            grown.push(format!("{} ({n})", show.title));
                        }
                        crate::podcast::write_cached_feed(&url, on_disk, validators.clone());
                    }
                    self.podcasts.validators.insert(url.clone(), validators);
                    self.podcasts.feeds.insert(url, feed);
                    self.podcasts.feeds_version += 1;
                    self.podcasts.recount = true;
                }
                Err(e) => {
                    tracing::warn!("podcast feed {url}: {e}");
                    let name = self.podcasts.kept.show.iter().chain(self.podcasts.chosen.iter()).find(|s| s.feed == url).map_or(url.clone(), |s| s.title.clone());
                    let said = tr!("{} ist gerade nicht zu erreichen", name);
                    if self.podcasts.silent.insert(url) {
                        self.note(crate::gui::log::Kind::Podcast, format!("{said} ({e})"));
                    }
                    if self.podcasts.open {
                        self.podcasts.unreached.push(name);
                    }
                }
            }
        }
        if !grown.is_empty() {
            self.note(crate::gui::log::Kind::Podcast, tr!("neue folgen: {}", grown.join(", ")));
        }
        if self.podcasts.reading.is_empty() {
            self.podcasts.quiet_round = false;
            if let Some(began) = self.podcasts.round_began.take() {
                crate::player::watch::note(format!("neue folgen suchen: fertig in {:.1} s · {} neu", began.elapsed().as_secs_f32(), self.podcasts.new_total()));
            }
        }
        if self.podcasts.reading.is_empty() && !self.podcasts.unreached.is_empty() {
            let unreached = std::mem::take(&mut self.podcasts.unreached);
            let said = match unreached.as_slice() {
                [one] => tr!("{} ist gerade nicht zu erreichen", one),
                many => tr!("{} podcasts sind gerade nicht zu erreichen", many.len()),
            };
            self.set_notice(said);
        }
        if let Some((id, rx)) = &self.podcasts.chapters_reading {
            match rx.try_recv() {
                Ok(chapters) => {
                    if self.podcasts.playing.as_ref().is_some_and(|(playing, _)| playing == id) {
                        self.podcasts.playing_chapters = chapters.clone();
                    }
                    self.podcasts.chapters = Some((id.clone(), chapters));
                    self.podcasts.chapters_reading = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.podcasts.chapters_reading = None,
            }
        }
        let mut arrived: Option<(Episode, Show, std::path::PathBuf)> = None;
        if let Some((episode, show, rx, progress)) = &mut self.podcasts.fetching {
            let mut ended: Option<std::result::Result<std::path::PathBuf, String>> = None;
            while let Ok(said) = rx.try_recv() {
                match said {
                    Fetching::Under(have, of) => *progress = (have, of),
                    Fetching::Done(path) => ended = Some(Ok(path)),
                    Fetching::Failed(why) => ended = Some(Err(why)),
                }
            }
            match ended {
                Some(Ok(path)) => arrived = Some((episode.clone(), show.clone(), path)),
                Some(Err(why)) => {
                    tracing::warn!("podcast episode {}: {why}", episode.url);
                    let said = tr!("„{}“ lässt sich gerade nicht herunterladen", episode.title);
                    self.note(crate::gui::log::Kind::Podcast, format!("{said} ({why})"));
                    self.set_notice(said);
                    self.podcasts.fetching = None;
                    if self.podcasts.playing.is_none() && self.playing_episode() {
                        self.player.stop();
                    }
                    if let Some((done, id)) = self.podcasts.streaming.take() {
                        done.store(true, std::sync::atomic::Ordering::Release);
                        if self.podcasts.playing.as_ref().is_some_and(|(playing, _)| *playing == id) {
                            self.podcasts.playing = None;
                            self.player.stop();
                        }
                    }
                }
                None => {}
            }
        }
        self.stream_what_comes_in();
        if let Some((done, _)) = &self.podcasts.streaming {
            if arrived.is_some() {
                done.store(true, std::sync::atomic::Ordering::Release);
            }
        }
        if let Some((_, _, path)) = &arrived {
            let took = self.podcasts.fetch_began.take().map_or(0.0, |at| at.elapsed().as_secs_f32());
            let size = std::fs::metadata(path).map_or(0, |m| m.len());
            crate::player::watch::note(format!("folge geladen: {:.0} mb in {took:.1} s", size as f64 / 1e6));
        }
        let streamed = arrived.as_ref().is_some_and(|(e, ..)| self.podcasts.streaming.as_ref().is_some_and(|(_, id)| *id == e.id));
        if streamed {
            let (episode, show, _) = arrived.take().expect("arrived");
            self.podcasts.fetching = None;
            self.podcasts.streaming = None;
            self.player.set_reach(None);
            let mut kept = Kept::read();
            kept.fetched_now(&episode, &show);
            self.note(crate::gui::log::Kind::Podcast, tr!("heruntergeladen: {} — {}", show.title, episode.title));
            kept.write();
            self.podcasts.kept = kept;
        }
        if let Some((episode, show, path)) = arrived {
            self.podcasts.fetching = None;
            self.podcasts.streaming = None;
            let mut kept = Kept::read();
            kept.fetched_now(&episode, &show);
            self.note(crate::gui::log::Kind::Podcast, tr!("heruntergeladen: {} — {}", show.title, episode.title));
            kept.write();
            self.podcasts.kept = kept;
            if self.something_else_put_on() {
                self.set_notice(tr!("heruntergeladen: {}", episode.title));
            } else {
                self.keep_episode_place();
                self.play_episode(&episode, &show, path, None);
            }
            self.podcasts.fetch_asked_over = None;
        }
        if let Some((at, since)) = self.podcasts.seek_once_playing {
            let playing = self.playing_episode() && self.player.state() == crate::player::PlaybackState::Playing;
            if (playing && self.player.seek_to(at)) || since.elapsed().as_secs() >= SEEK_GIVE_UP_SECS {
                self.podcasts.seek_once_playing = None;
            }
        }
        let still_playing = self.podcasts.playing.as_ref().is_some_and(|(_, path)| {
            self.player.current_track().is_some_and(|t| t.id == EPISODE_ID && &t.path == path)
        });
        if self.podcasts.playing.is_some() {
            let due = self.podcasts.kept_at.is_none_or(|at| at.elapsed().as_secs() >= KEEP_EVERY_SECS);
            if !still_playing {
                let ended = self.player.take_aside_ended().is_some_and(|ended| self.podcasts.playing.as_ref().is_some_and(|(_, path)| *path == ended));
                if let Some((id, path)) = self.podcasts.playing.take() {
                    let mut kept = Kept::read();
                    let elsewhere = !ended && !self.playing_episode();
                    if elsewhere {
                        let (at, length) = self.podcasts.last_place;
                        if at > 0.0 {
                            kept.leave(&id, at, length);
                        }
                        let heard = kept.left(&id).is_some_and(|l| l.done);
                        if let Some((episode, show)) = self.podcasts.playing_from.take().filter(|(e, _)| e.id == id) {
                            if !heard && !kept.is_archived(&id) {
                                kept.queue.retain(|q| q.id != id);
                                kept.queue.insert(0, crate::podcast::Fetched::of(&episode, &show));
                            }
                        }
                        kept.write();
                        self.podcasts.kept = kept.clone();
                        self.podcasts.recount = true;
                    }
                    if ended {
                        kept.heard(&id);
                        kept.write();
                        self.podcasts.kept = kept.clone();
                        self.podcasts.recount = true;
                    }
                    if kept.left(&id).is_some_and(|l| l.done) && self.config.ui.podcast_keep == "gehört" && !kept.is_starred(&id) && !kept.holds_file(&path) {
                        crate::podcast::forget(&path);
                    }
                }
                let sleeping = ended && matches!(self.podcasts.sleep, Some(Sleep::EpisodeEnd));
                if sleeping {
                    self.podcasts.sleep = None;
                }
                if ended && !sleeping && self.podcasts.fetching.is_none() {
                    self.play_next_queued();
                }
            } else {
                let sounding = self.player.state() == crate::player::PlaybackState::Playing;
                if !sounding {
                    self.podcasts.sounding_since = None;
                } else if self.podcasts.sounding_since.is_none() {
                    self.podcasts.sounding_since = Some(Instant::now());
                }
                self.podcasts.last_place = (self.player.position().as_secs_f64(), self.player.duration().as_secs_f64());
                if due {
                    self.keep_episode_place();
                }
            }
        }
        if self.podcasts.waiting() {
            let p = &self.podcasts;
            let streaming = p.fetching.as_ref().is_some_and(|(e, ..)| p.streaming.as_ref().is_some_and(|(_, id)| *id == e.id));
            let only_that = streaming
                && p.searching.is_none()
                && p.reading.is_empty()
                && p.typed_at.is_none()
                && p.chapters_reading.is_none()
                && p.seek_once_playing.is_none()
                && p.import.is_none();
            let every = if only_that { 1000 } else { 150 };
            ctx.request_repaint_after(std::time::Duration::from_millis(every));
        }
    }

    /// Write down where the episode playing stands; heard to its end, its
    /// file goes.
    fn keep_episode_place(&mut self) {
        let Some((id, _)) = self.podcasts.playing.clone() else { return };
        if !self.playing_episode() {
            return;
        }
        let at = self.player.position().as_secs_f64();
        let length = self.player.duration().as_secs_f64();
        if self.podcasts.kept_place.is_some_and(|kept| (kept - at).abs() < 1.0) {
            self.podcasts.kept_at = Some(Instant::now());
            return;
        }
        self.podcasts.kept_place = Some(at);
        let mut kept = Kept::read();
        let first = kept.left(&id).is_none();
        kept.leave(&id, at, length);
        kept.write_soon();
        self.podcasts.kept = kept;
        self.podcasts.kept_at = Some(Instant::now());
        if first {
            self.podcasts.recount = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only what a feed brings that was not in it before has come in: not what
    /// the disk kept of it as the program starts, nor an episode heard already
    /// or from before anything counted as new.
    #[test]
    fn only_what_was_not_there_before_has_come_in() {
        let episode = |id: &str, at: i64| Episode { id: id.into(), at, ..Default::default() };
        let of = |episodes: Vec<Episode>| Feed { episodes, ..Default::default() };
        let mut panel = PodcastPanel::default();
        panel.kept.seen_at = 1;
        let (old, new, heard) = (episode("1", 10), episode("2", 20), episode("3", 30));
        assert!(panel.is_new(&old));
        panel.kept.leave("3", 10.0, 100.0);
        let fresh = of(vec![heard, new, old.clone()]);
        assert_eq!(panel.come_in("https://x/a", &fresh), 0, "nothing held of it");
        panel.feeds.insert("https://x/a".into(), of(vec![old]));
        assert_eq!(panel.come_in("https://x/a", &fresh), 1);
        panel.feeds.insert("https://x/a".into(), fresh.clone());
        assert_eq!(panel.come_in("https://x/a", &fresh), 0);
    }

    /// An episode written down — fetched, or here bookmarked, which goes the
    /// same way without needing its file — is listed as its feed has it,
    /// notes and all, where the feed is read; as written down, without
    /// them, where not.
    #[test]
    fn written_down_episodes_are_listed_as_their_feed_has_them() {
        let mut panel = PodcastPanel::default();
        let show = Show { title: "a".into(), feed: "https://x/a".into(), ..Default::default() };
        let full = Episode { id: "a1".into(), url: "https://x/a1.mp3".into(), about: "notes".into(), ..Default::default() };
        panel.kept.starred.push(crate::podcast::Fetched::of(&full, &show));
        panel.only_starred = true;
        let listed = panel.listed(true);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].0.about, "", "no feed read: only what was written down");
        panel.feeds.insert(show.feed.clone(), Feed { episodes: vec![full], ..Default::default() });
        assert_eq!(panel.listed(true)[0].0.about, "notes");
    }

    /// „alle" lists the newest eighty of every podcast followed, eighty more
    /// each time, the newest first across podcasts.
    #[test]
    fn all_comes_a_page_at_a_time() {
        let mut panel = PodcastPanel::default();
        for (n, name) in ["a", "b"].into_iter().enumerate() {
            let show = Show { title: name.into(), feed: format!("https://x/{name}"), ..Default::default() };
            let episodes = (0..50)
                .map(|i| Episode {
                    id: format!("{name}{i}"),
                    url: format!("https://x/{name}{i}.mp3"),
                    published: chrono::DateTime::from_timestamp(2_000_000_000 - i * 86_400 + n as i64 * 60, 0).unwrap().to_rfc2822(),
                    ..Default::default()
                })
                .collect();
            panel.feeds.insert(show.feed.clone(), Feed { episodes, ..Default::default() });
            panel.kept.show.push(show);
        }
        let (list, total) = panel.episodes(true);
        assert_eq!((list.len(), total), (EPISODES_PAGE, 100));
        assert_eq!(list[0].0.id, "b0");
        assert_eq!(list[1].0.id, "a0");
        panel.more += EPISODES_PAGE;
        assert_eq!(panel.episodes(true).0.len(), 100);
        let mut many = PodcastPanel::default();
        for p in 0..200 {
            let show = Show { title: format!("p{p}"), feed: format!("https://x/{p}"), ..Default::default() };
            let episodes = (0..100)
                .map(|i| Episode {
                    id: format!("{p}-{i}"),
                    about: "notes ".repeat(400),
                    at: 2_000_000_000 - i * 86_400 - p,
                    ..Default::default()
                })
                .collect();
            many.feeds.insert(show.feed.clone(), Feed { episodes, ..Default::default() });
            many.kept.show.push(show);
        }
        many.kept.archived = (0..2_000).map(|i| format!("0-{i}")).collect();
        let started = std::time::Instant::now();
        let (page, total) = many.episodes(false);
        assert_eq!((page.len(), total), (EPISODES_PAGE, 20_000 - 100));
        eprintln!("many: {:?}", started.elapsed());
        let again = std::time::Instant::now();
        assert_eq!(many.episodes(false).1, 20_000 - 100);
        eprintln!("many again: {:?}", again.elapsed());
        assert!(again.elapsed() < std::time::Duration::from_millis(20), "{:?}", again.elapsed());
        assert!(started.elapsed() < std::time::Duration::from_millis(200), "{:?}", started.elapsed());
        panel.kept.toggle_archived("b0");
        assert_eq!(panel.episodes(false).1, 99);
        assert_eq!(panel.episodes(false).0[0].0.id, "a0");
        assert_eq!(panel.episodes(true).1, 100);
    }
}
