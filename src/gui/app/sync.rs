//! The abgleich with kessler on other machines, as the window keeps it going:
//! a look at the start, whenever the window comes to the front, and a few
//! seconds after anything it keeps has changed — see [`crate::sync`]. The look
//! itself runs on a thread of its own: it reads the feeds kept, which can take
//! longer than a frame.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::gui::folder;
use crate::gui::log::Kind;
use crate::gui::GuiApp;
use crate::sync::{Outcome, Problem};

/// How often the files are looked at for a change.
const EVERY: Duration = Duration::from_secs(5);
/// An episode played on this recently may still stand where it was left
/// before another device went further: the look moves it all the same.
const JUST_PLAYED_ON: Duration = Duration::from_secs(30);

/// How long they must have stood still since a change before a look: the
/// place of an episode playing is written every few seconds, and is noted
/// once it rests.
const SETTLED: Duration = Duration::from_secs(5);

/// The longest a change waits for that.
const AT_MOST: Duration = Duration::from_secs(60);

/// How many stations and podcasts a line of the log names.
const NAMED: usize = 8;

/// What a look came back with: how it went, the folder of another device's
/// file beside the one chosen, and what it brought and took away.
type Looked = (Outcome, Option<PathBuf>, Moved);

/// The stations and podcasts followed, by address, with their names.
type Followed = BTreeMap<String, String>;

/// The names of the stations and podcasts a look brought, and of those it
/// took away.
type Moved = (Vec<String>, Vec<String>);

fn followed() -> Followed {
    let stations = crate::radio::kept_stations().into_iter().map(|s| (s.url, s.name));
    let shows = crate::podcast::Kept::read().show.into_iter().map(|s| (s.feed, s.title));
    stations.chain(shows).collect()
}

fn moved(before: &Followed, after: &Followed) -> Moved {
    let only_in = |a: &Followed, b: &Followed| a.iter().filter(|(url, _)| !b.contains_key(*url)).map(|(_, name)| name.clone()).collect();
    (only_in(after, before), only_in(before, after))
}

/// The names in a row, the rest counted.
fn in_a_row(names: &[String]) -> String {
    let mut said = names[..names.len().min(NAMED)].join(", ");
    if names.len() > NAMED {
        said.push(' ');
        said.push_str(&tr!("… und {} weitere", names.len() - NAMED));
    }
    said
}

type Fingerprint = Vec<Option<(std::time::SystemTime, u64)>>;

/// What the window holds of the abgleich.
#[derive(Default)]
pub struct SyncWatch {
    /// The look under way.
    running: Option<Receiver<Looked>>,
    /// A folder in the one chosen where another device keeps its own file,
    /// as the last look found it ([`crate::sync::beside`]).
    pub beside: Option<PathBuf>,
    /// The folder picker, while it is open.
    picking: Option<Receiver<Option<std::io::Result<PathBuf>>>>,
    /// When the files were last looked at, and what they were after the
    /// last look.
    checked_at: Option<Instant>,
    seen: Option<Fingerprint>,
    /// A change not looked at yet: what the files are, and since when.
    pending: Option<(Fingerprint, Instant)>,
    last_run: Option<Instant>,
    /// How the last look went, and when (local time).
    pub said: Option<(Outcome, chrono::DateTime<chrono::Local>)>,
    /// The trouble last written in the log, until a look goes well again.
    trouble: Option<String>,
    focused: bool,
    /// A look asked for by hand.
    asked: bool,
}

impl GuiApp {
    /// Whether the abgleich is switched on: those who never think of it see
    /// nothing of it but the switch.
    pub(in crate::gui) fn sync_on(&self) -> bool {
        self.config.ui.sync_on.unwrap_or(self.config.sync_folder.is_some())
    }

    /// The abgleich folder, while the abgleich is on.
    pub(in crate::gui) fn sync_folder(&self) -> Option<PathBuf> {
        self.config.sync_folder.clone().filter(|_| self.sync_on())
    }

    /// Every frame: a look when one is due, and what the last one changed
    /// taken up.
    pub(in crate::gui) fn tend_sync(&mut self, ctx: &egui::Context) {
        self.poll_sync_picker();
        let Some(folder) = self.sync_folder() else { return };
        if let Some(rx) = &self.sync.running {
            match rx.try_recv() {
                Ok((outcome, beside, moved)) => {
                    self.sync.running = None;
                    self.sync.beside = beside;
                    if outcome == Ok(true) {
                        self.take_up_sync();
                    }
                    if let Err(problem) = &outcome {
                        tracing::warn!("abgleich: {problem:?}");
                    }
                    self.note_the_look(&outcome, &moved);
                    self.sync.said = Some((outcome, chrono::Local::now()));
                    self.sync.seen = Some(crate::sync::fingerprint(&folder));
                    self.sync.pending = None;
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(200));
                    return;
                }
                Err(TryRecvError::Disconnected) => self.sync.running = None,
            }
        }
        ctx.request_repaint_after(EVERY);
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let came_to_front = focused && !self.sync.focused;
        self.sync.focused = focused;
        let now = Instant::now();
        let due = self.sync.last_run.is_none() || came_to_front || std::mem::take(&mut self.sync.asked);
        if !due {
            if self.sync.checked_at.is_some_and(|at| now.duration_since(at) < EVERY) {
                return;
            }
            self.sync.checked_at = Some(now);
            let print = crate::sync::fingerprint(&folder);
            if self.sync.seen.as_ref() == Some(&print) {
                self.sync.pending = None;
                return;
            }
            match &self.sync.pending {
                Some((was, since)) if *was == print => {
                    let waited = now.duration_since(*since);
                    let ran = self.sync.last_run.map_or(AT_MOST, |at| now.duration_since(at));
                    if waited < SETTLED && ran < AT_MOST {
                        return;
                    }
                }
                Some((_, since)) => {
                    let since = *since;
                    self.sync.pending = Some((print, since));
                    if now.duration_since(since) < AT_MOST {
                        return;
                    }
                }
                None => {
                    self.sync.pending = Some((print, now));
                    return;
                }
            }
        }
        self.start_sync(folder);
    }

    fn start_sync(&mut self, folder: PathBuf) {
        let (tx, rx) = mpsc::channel();
        let artists = self.config.artists_dir();
        std::thread::spawn(move || {
            let before = followed();
            let outcome = crate::sync::run(&folder);
            let moved = if outcome == Ok(true) { moved(&before, &followed()) } else { Moved::default() };
            if outcome.is_ok() {
                crate::sync_artists::tend(&folder, &artists);
            }
            let _ = tx.send((outcome, crate::sync::beside(&folder), moved));
        });
        self.sync.running = Some(rx);
        self.sync.last_run = Some(Instant::now());
    }

    /// The log's share of a look: stations and podcasts that came or went by
    /// it — not the places in episodes, which move all day — and trouble,
    /// once until it is over. Waiting for iCloud is no trouble.
    fn note_the_look(&mut self, outcome: &Outcome, (came, went): &Moved) {
        if !came.is_empty() {
            self.note(Kind::Sync, tr!("neu vom anderen gerät: {}", in_a_row(came)));
        }
        if !went.is_empty() {
            self.note(Kind::Sync, tr!("auf dem anderen gerät entfernt: {}", in_a_row(went)));
        }
        let said = match outcome {
            Ok(_) => {
                if self.sync.trouble.take().is_some() {
                    self.note(Kind::Sync, tr!("geht wieder"));
                }
                return;
            }
            Err(Problem::InTheCloud) => return,
            Err(Problem::Unreadable) => tr!("datei nicht lesbar").to_string(),
            Err(Problem::Newer) => tr!("neuere version nötig").to_string(),
            Err(Problem::Failed(why)) => format!("{} ({why})", tr!("ging nicht")),
        };
        if self.sync.trouble.as_ref() != Some(&said) {
            self.note(Kind::Sync, said.clone());
            self.sync.trouble = Some(said);
        }
    }

    /// What the look wrote taken up by what the window holds: the stations
    /// kept, the podcasts followed, the places left.
    fn take_up_sync(&mut self) {
        if let Some(radio) = self.radio.as_mut() {
            radio.reload_kept();
        }
        self.podcasts.kept = crate::podcast::Kept::read();
        self.podcasts.recount = true;
        self.follow_synced_place();
    }

    /// The episode loaded here and paused goes to the place the look
    /// brought from another device: played on from where it stood, it would
    /// write the old place back as the newest change and undo it there. One
    /// playing keeps its own place — what is heard here is the latest, and
    /// goes out with the next look — unless it was only just played on:
    /// then it still stood where it was left before.
    fn follow_synced_place(&mut self) {
        let Some((id, _)) = self.podcasts.playing.clone() else { return };
        let just_on = self.podcasts.sounding_since.is_some_and(|at| at.elapsed() < JUST_PLAYED_ON);
        let still = match self.player.state() {
            crate::player::PlaybackState::Paused => true,
            crate::player::PlaybackState::Playing => just_on,
            crate::player::PlaybackState::Stopped => false,
        };
        if !self.playing_episode() || !still {
            return;
        }
        let place = match self.podcasts.kept.left(&id) {
            Some(left) if left.done => return,
            Some(left) => left.at,
            None if self.podcasts.kept_place.is_some() => 0.0,
            None => return,
        };
        let at = self.player.position().as_secs_f64();
        if (place - at).abs() < 1.0 || !self.player.seek_to(place) {
            return;
        }
        self.podcasts.kept_place = Some(place);
        self.podcasts.last_place = (place, self.player.duration().as_secs_f64());
    }

    /// „abgleichen" in the menu: a look now.
    pub fn sync_now(&mut self) {
        if self.sync.running.is_none() {
            self.sync.asked = true;
        }
    }

    pub fn syncing(&self) -> bool {
        self.sync.running.is_some()
    }

    /// The folder for the file, asked of the system's own picker.
    pub fn ask_for_sync_folder(&mut self) {
        if self.sync.picking.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let prompt = tr!("ort für den abgleich wählen");
        std::thread::spawn(move || {
            let _ = tx.send(folder::ask(prompt).map(|place| crate::sync::settle(&place)));
        });
        self.sync.picking = Some(rx);
        self.set_status(tr!("ordner wählen…"));
    }

    pub fn picking_sync_folder(&self) -> bool {
        self.sync.picking.is_some()
    }

    fn poll_sync_picker(&mut self) {
        let Some(rx) = &self.sync.picking else { return };
        match rx.try_recv() {
            Ok(chosen) => {
                self.sync.picking = None;
                let Some(dir) = chosen else {
                    self.set_status(tr!("kein ordner gewählt"));
                    return;
                };
                let dir = match dir {
                    Ok(dir) => dir,
                    Err(e) => {
                        tracing::warn!("abgleich, ordner: {e}");
                        self.set_status(tr!("ordner nicht erreichbar"));
                        return;
                    }
                };
                self.config.sync_folder = Some(dir);
                self.save_config();
                self.sync = SyncWatch { asked: true, ..SyncWatch::default() };
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.sync.picking = None;
                self.set_status(tr!("der ordnerdialog ließ sich nicht öffnen"));
            }
        }
    }

    /// Go on in the folder the other device uses: what is known here goes
    /// into its file with the next look, and the file left behind stays.
    pub fn take_sync_beside(&mut self) {
        let Some(dir) = self.sync.beside.take() else { return };
        self.config.sync_folder = Some(dir);
        self.save_config();
        self.sync = SyncWatch { asked: true, ..SyncWatch::default() };
    }

    /// No abgleich any more; the file in the folder stays.
    pub fn forget_sync_folder(&mut self) {
        self.config.sync_folder = None;
        self.save_config();
        self.sync = SyncWatch::default();
    }

    /// How the last look went, as the menu says it.
    pub fn sync_said(&self) -> String {
        if self.syncing() {
            return tr!("gleicht ab…").to_string();
        }
        match &self.sync.said {
            None => tr!("jetzt").to_string(),
            Some((Ok(_), at)) => tr!("zuletzt um {}", at.format("%-H:%M").to_string()),
            Some((Err(Problem::Unreadable), _)) => tr!("datei nicht lesbar").to_string(),
            Some((Err(Problem::Newer), _)) => tr!("neuere version nötig").to_string(),
            Some((Err(Problem::Failed(_)), _)) => tr!("ging nicht").to_string(),
            Some((Err(Problem::InTheCloud), _)) => tr!("wartet auf icloud").to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_names_what_came_and_what_went() {
        let of = |names: &[&str]| -> Followed { names.iter().map(|n| (format!("https://{n}"), n.to_string())).collect() };
        let (came, went) = moved(&of(&["nts 1", "dlf"]), &of(&["nts 1", "freak show"]));
        assert_eq!(came, ["freak show"]);
        assert_eq!(went, ["dlf"]);
        assert_eq!(moved(&of(&["dlf"]), &of(&["dlf"])), Moved::default());

        let many: Vec<String> = (0..NAMED + 3).map(|n| n.to_string()).collect();
        assert_eq!(in_a_row(&many[..2]), "0, 1");
        assert!(in_a_row(&many).ends_with("7 … und 3 weitere"));
    }
}
