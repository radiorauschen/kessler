//! Menü → daten: what kessler keeps, weighed off the window's thread, and
//! the hörverlauf — what was heard, noted, opened again.

use crate::gui::data::{self, Opens, Weighed};
use crate::gui::history::Heard;
use crate::gui::GuiApp;

/// How long a weighing stands before the next look at the tab weighs again,
/// in seconds.
const WEIGHED_FOR: u64 = 30;

impl GuiApp {
    /// What sounds now, as the hörverlauf notes it.
    pub(in crate::gui) fn heard_now(&self) -> Option<Heard> {
        if let Some(station) = &self.on_air {
            return Some(Heard::Station { name: station.name.clone(), url: station.url.clone() });
        }
        let track = self.player.current_track()?;
        if self.playing_episode() {
            return Some(Heard::Episode {
                title: track.display_title().to_string(),
                show: track.album.clone(),
                path: track.path.to_string_lossy().into_owned(),
            });
        }
        let track = self.player.library_track()?;
        Some(Heard::Track {
            id: track.id,
            title: track.display_title().to_string(),
            artist: track.shown_artist().to_string(),
            album: track.album.clone(),
            filed: crate::db::grouping_artist(track).to_string(),
        })
    }

    /// The weighing, as far as it has come: asked for again once it is a
    /// while old, taken in once it is done. None while the first is under
    /// way.
    pub(in crate::gui) fn tend_weighing(&mut self, ctx: &eframe::egui::Context) -> Option<&Weighed> {
        if let Some(rx) = &self.weighing {
            match rx.try_recv() {
                Ok(weighed) => {
                    self.weighed = Some(weighed);
                    self.weighed_rev += 1;
                    self.weighed_at = Some(std::time::Instant::now());
                    self.weighing = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(150));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.weighing = None,
            }
        }
        let stale = self.weighed_at.is_none_or(|at| at.elapsed().as_secs() >= WEIGHED_FOR);
        if self.weighing.is_none() && stale {
            let tracks = self.db.track_count().map(u64::from).unwrap_or(0);
            self.weighing = Some(data::weigh(data::Places::of(&self.config, tracks)));
            self.weighed_at = Some(std::time::Instant::now());
        }
        self.weighed.as_ref()
    }

    /// Open an entry of the hörverlauf where it belongs: a track in the
    /// library's columns, a station by playing it. An episode is only read
    /// about; whether it is there to play is the podcasts' to say.
    pub(in crate::gui) fn open_heard(&mut self, heard: &Heard) {
        match heard {
            Heard::Track { id, album, filed, .. } => {
                if !self.config.ui.music {
                    return;
                }
                self.data_sheet = None;
                self.read_from(false, false);
                let artist_key = crate::db::sort_key(filed);
                let album_key = crate::db::sort_key(album);
                if let Err(e) = self.reveal_track(*id, &artist_key, &album_key) {
                    self.set_status(format!("{e}"));
                }
                self.reveal_next = true;
            }
            Heard::Station { name, url } => {
                if !self.config.ui.radio {
                    return;
                }
                let station = crate::radio::kept_stations()
                    .into_iter()
                    .find(|s| &s.url == url)
                    .unwrap_or_else(|| crate::radio::Station { name: name.clone(), url: url.clone(), ..Default::default() });
                self.data_sheet = None;
                self.play_station(station);
            }
            Heard::Episode { .. } => {}
        }
    }

    /// Whether a click on it does anything, so that only those rows answer
    /// the pointer.
    pub(in crate::gui) fn opens(&self, opens: &Opens) -> bool {
        match opens {
            Opens::Heard(Heard::Track { .. }) => self.config.ui.music,
            Opens::Heard(Heard::Station { .. }) => self.config.ui.radio,
            Opens::Heard(Heard::Episode { .. }) => false,
            Opens::Artist(_) => true,
        }
    }

    /// What a click on a line of the sheet does.
    pub(in crate::gui) fn open_line(&mut self, opens: &Opens) {
        match opens {
            Opens::Heard(heard) => self.open_heard(heard),
            Opens::Artist(name) => {
                self.data_sheet = None;
                if self.showing_ipod() {
                    self.read_from(false, false);
                }
                self.about_artist(name);
            }
        }
    }
}
