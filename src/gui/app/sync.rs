//! The abgleich with kessler on other machines, as the window keeps it going:
//! a look at the start, whenever the window comes to the front, and a few
//! seconds after anything it keeps has changed — see [`crate::sync`]. The look
//! itself runs on a thread of its own: it reads the feeds kept, which can take
//! longer than a frame.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::gui::folder;
use crate::gui::GuiApp;
use crate::sync::{Outcome, Problem};

/// How often the files are looked at for a change.
const EVERY: Duration = Duration::from_secs(5);

/// How long they must have stood still since a change before a look: the
/// place of an episode playing is written every few seconds, and is noted
/// once it rests.
const SETTLED: Duration = Duration::from_secs(5);

/// The longest a change waits for that.
const AT_MOST: Duration = Duration::from_secs(60);

type Fingerprint = Vec<Option<(std::time::SystemTime, u64)>>;

/// What the window holds of the abgleich.
#[derive(Default)]
pub struct SyncWatch {
    /// The look under way.
    running: Option<Receiver<Outcome>>,
    /// The folder picker, while it is open.
    picking: Option<Receiver<Option<PathBuf>>>,
    /// When the files were last looked at, and what they were after the
    /// last look.
    checked_at: Option<Instant>,
    seen: Option<Fingerprint>,
    /// A change not looked at yet: what the files are, and since when.
    pending: Option<(Fingerprint, Instant)>,
    last_run: Option<Instant>,
    /// How the last look went, and when (local time).
    pub said: Option<(Outcome, chrono::DateTime<chrono::Local>)>,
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
                Ok(outcome) => {
                    self.sync.running = None;
                    if outcome == Ok(true) {
                        self.take_up_sync();
                    }
                    if let Err(problem) = &outcome {
                        tracing::warn!("abgleich: {problem:?}");
                    }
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
        std::thread::spawn(move || {
            let _ = tx.send(crate::sync::run(&folder));
        });
        self.sync.running = Some(rx);
        self.sync.last_run = Some(Instant::now());
    }

    /// What the look wrote taken up by what the window holds: the stations
    /// kept, the podcasts followed, the places left.
    fn take_up_sync(&mut self) {
        if let Some(radio) = self.radio.as_mut() {
            radio.reload_kept();
        }
        self.podcasts.kept = crate::podcast::Kept::read();
        self.podcasts.recount = true;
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
        let prompt = tr!("ordner für den abgleich wählen");
        std::thread::spawn(move || {
            let _ = tx.send(folder::ask(prompt));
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
