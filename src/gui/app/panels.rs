//! The fourth column, and which of its occupants has it.

use crate::gui::*;

impl GuiApp {
    /// Which column the open tag editor is standing in.
    pub fn editor_column(&self) -> Column {
        self.editor_in
    }

    /// Whether the fourth column is showing the device.
    pub fn device_shown(&self) -> bool {
        (self.device_open || self.transfer.is_some()) && self.attached.is_some()
    }

    /// Whether there is a fourth column at all: the queue's, when it is shown,
    /// or the device's, which borrows it even when the queue is put away.
    pub fn fourth_open(&self) -> bool {
        self.left_side().is_some() || self.right_side().is_some()
    }

    /// Whether the iPod, the information and the log have a column of their
    /// own, right of the queue and the lists, instead of lying over them.
    ///
    /// Always in the combined view — the one with a name column to spare — in a
    /// window wide enough for five. No switch for it: the room is there, so it
    /// is used. Otherwise the two sides share the fourth column as they always
    /// have.
    pub fn split(&self) -> bool {
        self.side_fits && (self.merged() || self.config.ui.all_columns)
    }

    /// Whether the side opens a column for each thing asked into it, all of
    /// them side by side, instead of one at a time (`[ui] all_columns`):
    /// opening one then leaves the others where they are.
    pub fn all_sides(&self) -> bool {
        self.config.ui.all_columns && self.split()
    }

    /// Whether `side` is asked into the side, whatever else is.
    pub fn side_is_open(&self, side: Fourth) -> bool {
        match side {
            Fourth::Artist => self.artist_open,
            Fourth::Lyrics => self.lyrics_open,
            Fourth::Others => self.gaps.open,
            Fourth::Equalizer => self.eq_open,
            Fourth::Device => self.device_shown(),
            Fourth::Log => self.log_open,
            Fourth::Queue | Fourth::Lists => false,
        }
    }

    /// The side as it stands.
    pub(in crate::gui) fn sides_now(&self) -> Sides {
        Sides {
            artist: self.artist_open,
            log: self.log_open,
            lyrics: self.lyrics_open,
            others: self.gaps.open,
            eq: self.eq_open,
        }
    }

    /// Whether what is asked into the side takes the place of what is there:
    /// everywhere but with a column for each, and always in the podcasts, whose
    /// row has one place for it.
    fn one_place(&self) -> bool {
        self.showing_podcasts() || !self.all_sides()
    }

    /// Whether the side shows `side` in this view. Asked for and shown are two
    /// things: with several open side by side and the window made narrower, one
    /// has the place and the rest wait under it.
    pub(in crate::gui) fn in_sight(&self, side: Fourth) -> bool {
        if !self.one_place() {
            return self.side_is_open(side);
        }
        match self.view_shown() {
            View::Podcasts => self.beside_the_episode() == Some(app::Beside::Side(side)),
            View::Radio => self.beside_the_programme() == Some(app::Beside::Side(side)),
            View::Music | View::Ipod => self.right_side() == Some(side),
        }
    }

    /// What a key of the side does: `side` put away where it is in sight,
    /// brought out where it is not.
    pub(in crate::gui) fn toggle_side(&mut self, side: Fourth) {
        if self.in_sight(side) {
            let mut sides = self.sides_now();
            sides.set(side, false);
            self.put_sides(sides);
            self.close_beneath();
        } else {
            self.bring_side(side);
        }
    }

    /// `side` into the side, in the place of what is there, or beside it with a
    /// column for each. The iPod's column stays under it, and a transfer in it.
    pub(in crate::gui) fn bring_side(&mut self, side: Fourth) {
        let mut sides = self.sides_now();
        if self.one_place() {
            sides = Sides::default();
            match self.view_shown() {
                View::Radio => self.put_the_songs_away(),
                View::Podcasts => self.podcasts.info_open = false,
                View::Music | View::Ipod => {}
            }
        }
        sides.set(side, true);
        self.put_sides(sides);
        self.a_side_opened();
    }

    /// Going from one view to another: the side as `from` leaves it is kept for
    /// it, and `to`'s comes back as it was left there — the first time, as `to`
    /// starts out: the radio with „informationen" as it was last left (`[ui]
    /// radio_info`), the podcasts with nothing beside them. So each view keeps
    /// its own side, whichever way the switch goes.
    pub(in crate::gui) fn switch_sides(&mut self, from: View, to: View) {
        if from == to {
            return;
        }
        let now = self.sides_now();
        self.sides_left[from as usize] = Some(now);
        self.artist_pin = None;
        let first = match to {
            View::Radio => Sides { artist: self.config.ui.radio_info, ..Sides::default() },
            View::Podcasts | View::Ipod => Sides::default(),
            View::Music => now,
        };
        let wanted = self.sides_left[to as usize].unwrap_or(first);
        self.put_sides(wanted);
    }

    /// The side to hold `sides`, and nothing else.
    pub(in crate::gui) fn put_sides(&mut self, sides: Sides) {
        if sides == self.sides_now() {
            return;
        }
        if !sides.artist {
            self.artist_form = None;
            self.gaps.came_from = false;
        }
        if sides.others && !self.gaps.open {
            self.gaps.came_from = false;
            self.gaps.stale = true;
        }
        self.log_from_newest |= sides.log && !self.log_open;
        self.artist_open = sides.artist;
        self.log_open = sides.log;
        self.lyrics_open = sides.lyrics;
        self.gaps.open = sides.others;
        self.eq_open = sides.eq;
        if sides.artist || sides.log || sides.lyrics || sides.others || sides.eq {
            self.leave_the_left();
        } else {
            self.follow_the_playing();
        }
    }

    /// Whether the songs kept from the radio stand in the side's place; with a column for each thing they have their
    /// own.
    pub(in crate::gui) fn songs_over_the_side(&self) -> bool {
        self.radio_songs_open && !self.all_sides()
    }

    /// The songs kept into the side, or out of it again. As every side does,
    /// they take the place of the one open there, and closed leave it empty.
    pub(in crate::gui) fn toggle_radio_songs(&mut self) {
        if self.radio_songs_open {
            self.put_the_songs_away();
        } else {
            self.radio_songs_open = true;
        }
        if !self.all_sides() {
            self.put_sides(Sides::default());
        }
    }

    /// The songs kept out of the side, and the keyboard off them.
    fn put_the_songs_away(&mut self) {
        self.radio_songs_open = false;
        if self.radio_heard_keys.is_some_and(|at| at >= self.aired.len()) {
            self.radio_heard_keys = None;
        }
    }

    /// What the right-hand side holds: what was asked into it over the iPod's
    /// column, which belongs to its view and to a transfer and is there again
    /// when that is closed.
    pub fn right_side(&self) -> Option<Fourth> {
        [Fourth::Log, Fourth::Artist, Fourth::Lyrics, Fourth::Others, Fourth::Equalizer, Fourth::Device].into_iter().find(|side| self.side_is_open(*side))
    }

    /// What the left-hand side holds, with the side split off: the lists or
    /// the queue.
    pub fn left_side(&self) -> Option<Fourth> {
        if self.lists_open() {
            Some(Fourth::Lists)
        } else if self.queue_open() {
            Some(Fourth::Queue)
        } else {
            None
        }
    }

    /// Something is opening on the right: the keyboard leaves the queue or
    /// the lists if that is about to cover them, and stays if it is not.
    pub(in crate::gui) fn leave_the_left(&mut self) {
        if !self.split() && matches!(self.focus, Column::Queue | Column::Lists) {
            self.focus = if self.narrow { Column::Queue } else { Column::Tracks };
        }
    }

    /// Something opened on the right because it was asked for, to be looked at:
    /// as [`GuiApp::leave_the_left`], and a narrow window goes to it.
    pub(in crate::gui) fn a_side_opened(&mut self) {
        self.leave_the_left();
        self.opened_beside = Some(Column::Queue);
    }

    /// The keyboard to the fourth column, the queue's or the lists', from
    /// wherever it is: a narrow window comes back there.
    pub(in crate::gui) fn enter_the_fourth(&mut self, column: Column) {
        if !matches!(self.focus, Column::Queue | Column::Lists) {
            self.before_the_fourth = self.focus;
        }
        self.focus = column;
    }

    /// Where the keyboard goes as the fourth column closes under it: the
    /// tracks, beside it; in a narrow window the column it was opened from.
    pub(in crate::gui) fn before_it_closed(&self) -> Column {
        match self.before_the_fourth {
            _ if !self.narrow => Column::Tracks,
            Column::Albums if self.merged() => Column::Tracks,
            Column::Genres if !self.genres_open() => Column::Artists,
            column => column,
        }
    }

    /// Once a frame, as soon as it is known whether the window is narrow. The
    /// keyboard leaves the fourth column where that is not there any more, or
    /// lies under the side since the window was made smaller. And a narrow one
    /// goes to a column just opened, which would stand out of sight beside the
    /// one it shows. Asked for here and not where the column opens, because
    /// with a fourth column a wider window counts as narrow too.
    pub(in crate::gui) fn slide_to_opened(&mut self) {
        let opened = std::mem::take(&mut self.opened_beside);
        if self.showing_radio() || self.showing_podcasts() {
            return;
        }
        if self.focus == Column::Genres && !self.genres_open() {
            self.focus = Column::Artists;
        }
        let strip = self.narrow && self.fourth_open();
        let (in_fourth, there) = match self.focus {
            Column::Queue => (true, strip || self.left_side().is_some()),
            Column::Lists => (true, strip || self.lists_open()),
            _ => (false, true),
        };
        if !there {
            self.focus = self.before_it_closed();
        } else if opened == Some(Column::Genres) && self.narrow && self.genres_open() {
            self.focus = Column::Genres;
        } else if opened == Some(Column::Queue) && strip && !in_fourth {
            if let Err(e) = self.focus_column(Column::Queue) {
                self.set_status(format!("{e}"));
            }
        }
    }

    /// The log as Markdown on the desktop (else in the home folder), shown
    /// where it lies.
    pub(in crate::gui) fn export_log(&mut self) {
        let today = chrono::Local::now().date_naive();
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
        let desktop = home.join("Desktop");
        let dir = if desktop.is_dir() { desktop } else { home };
        let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M");
        let path = dir.join(format!("kessler-log-{stamp}.md"));
        match std::fs::write(&path, self.log.markdown(today)) {
            Ok(()) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.set_notice(tr!("log gespeichert: {}", name));
                let _ = crate::gui::reveal::show(&path);
            }
            Err(e) => self.set_status(format!("{e}")),
        }
    }

    /// Write one thing down in the log.
    pub fn note(&mut self, kind: log::Kind, text: impl Into<String>) {
        self.log.add(kind, text);
    }

    /// `t`, or a click on the status line: the log into the fourth column,
    /// or out of it again.
    pub fn toggle_log(&mut self) {
        self.toggle_side(Fourth::Log);
    }

    /// A column of the side was closed: the place closes with it, rather than
    /// what it had taken the place of coming out from under it — closed is
    /// closed, and `w` and `u` bring the queue and the lists back. What has a
    /// column of its own stays, and so does the iPod's, where a transfer may be
    /// under way; on the radio the queue waits as the music left it.
    pub(in crate::gui) fn close_beneath(&mut self) {
        self.follow_the_playing();
        if !self.one_place() {
            return;
        }
        self.put_sides(Sides::default());
        match self.view_shown() {
            View::Podcasts => {
                self.podcasts.info_open = false;
                if self.config.ui.podcast_queue {
                    self.config.ui.podcast_queue = false;
                    self.save_config();
                }
            }
            View::Music if !self.split() && !self.device_shown() => self.put_lists_away(),
            _ => {}
        }
    }

    /// The lists closed, and the queue they had taken the place of with them.
    pub(in crate::gui) fn put_lists_away(&mut self) {
        self.close_lists();
        self.close_queue();
    }

    /// What the fourth column holds right now: the side first, which is only
    /// ever open because it was asked for — but for a question about a list.
    pub fn fourth(&self) -> Fourth {
        let side = self.right_side().filter(|_| self.split() || !self.lists_open());
        side.or_else(|| self.left_side()).unwrap_or(Fourth::Queue)
    }

    /// Whether the lists have the fourth column, in place of the queue.
    ///
    /// Not while the device is the shelf — a list is the library's own, as
    /// the queue is put away there too — and not while the device's own
    /// panel has borrowed the column.
    ///
    /// With the side split off, the device and the rest stand beside the
    /// lists instead, and do not take them away. Nor do they while something
    /// is asked about a list, which is answered there — over a transfer too.
    pub fn lists_open(&self) -> bool {
        self.config.ui.show_lists
            && !self.showing_ipod()
            && (self.split() || self.right_side().is_none() || self.prompt.is_some())
    }

    /// Give the fourth column to the lists, opening under them the one that
    /// was open last time.
    pub fn open_lists(&mut self) {
        if !self.split() {
            if self.device_shown() {
                self.close_device_panel();
            }
            self.put_sides(Sides::default());
        }
        if !self.config.ui.show_lists {
            self.config.ui.show_lists = true;
            self.save_config();
        }
        if self.editing.is_none() {
            if let Some(at) = self.lists_last.and_then(|id| self.list_at(id)) {
                if let Ok(tracks) = self.db.get_playlist_tracks(self.lists[at].0.id) {
                    self.editing = Some(self.lists[at].0.id);
                    self.editing_tracks = tracks;
                    self.queue_index = 0;
                    self.lists_index = at;
                }
            }
        }
        if self.focus == Column::Queue && self.editing.is_none() {
            self.focus = Column::Lists;
        }
    }

    /// Hand the fourth column back: to the queue, when it is shown, or to
    /// nothing. The open list is closed with it — it is part of the lists.
    pub fn close_lists(&mut self) {
        if self.prompt.as_ref().is_some_and(Prompt::typing) {
            self.cancel_prompt();
        }
        self.editing = None;
        self.editing_tracks = Vec::new();
        self.queue_index = 0;
        if self.config.ui.show_lists {
            self.config.ui.show_lists = false;
            self.save_config();
        }
        if matches!(self.focus, Column::Lists | Column::Queue) {
            self.focus = if self.queue_open() { Column::Queue } else { self.before_it_closed() };
        }
        self.follow_the_playing();
    }

    /// The queue, coming back into the fourth column, stands where it stands as
    /// the evening goes on: its cursor on what is playing, a few played rows
    /// above it. Otherwise it came back scrolled wherever it was left — or at
    /// its top, since the column had been something else in between.
    pub(in crate::gui) fn follow_the_playing(&mut self) {
        if let Some(at) = self.player.queue_position() {
            if self.editing.is_none() {
                self.queue_index = at;
            }
            self.queue_followed = None;
        }
    }

    /// `u`, and the row „listen" under the filters in their own column: the
    /// lists in the fourth column, or out of it again.
    ///
    /// From the device's shelf it goes back to the library first: the lists
    /// are the library's, and a key that has plenty to show should not
    /// answer „nothing happened".
    pub fn toggle_lists(&mut self) -> Result<()> {
        if self.lists_open() {
            self.put_lists_away();
            return Ok(());
        }
        self.use_device(false)?;
        self.open_lists();
        self.enter_the_fourth(Column::Lists);
        self.scroll_to = Some(Column::Lists);
        Ok(())
    }

    /// The queue into the fourth column, in place of the lists if they have
    /// it — for everything that puts music there and wants it seen. What
    /// would lie over it there goes; what has a column of its own beside it
    /// stays open.
    pub fn show_the_queue(&mut self) {
        if !self.split() {
            self.put_sides(Sides::default());
        }
        if self.config.ui.show_lists {
            self.close_lists();
        }
        if !self.config.ui.show_queue {
            self.config.ui.show_queue = true;
            self.save_config();
        }
        self.scroll_to = Some(Column::Queue);
        self.follow_the_playing();
    }

    /// Whether a name being typed for a list is typed where the list stands —
    /// in its own row among the lists — rather than in a panel over the
    /// track list. Everything typed is; the panel is left for throwing a list
    /// away, which has a sentence to read.
    pub fn prompt_inline(&self) -> bool {
        self.prompt.as_ref().is_some_and(Prompt::typing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str, artist: &str, album: &str) -> Track {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).and_then(|d| d.and_hms_opt(0, 0, 0)).unwrap();
        Track {
            id: 0,
            path: format!("/x/{title}.mp3").into(),
            title: title.into(),
            artist: artist.into(),
            album_artist: String::new(),
            album: album.into(),
            genre: "g".into(),
            year: None,
            track_number: None,
            disc_number: None,
            duration_secs: 60.0,
            bitrate: None,
            sample_rate: None,
            file_size: 1,
            format: "mp3".into(),
            rating: 0,
            play_count: 0,
            last_played: None,
            date_added: day,
            date_modified: day,
            file_hash: None,
            has_artwork: false,
        }
    }

    /// The lists opened beside the shelf stand in the fourth column and leave
    /// the shelf as it was, so a track, a record and a name go from it into a
    /// list; opened and put away again by the row or the key alike.
    #[test]
    #[ignore = "moves HOME; run alone"]
    fn the_fourth_column_leaves_the_shelf_standing() {
        let home = std::env::temp_dir().join(format!("kessler-lists-row-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        unsafe { std::env::set_var("HOME", &home) };
        std::env::set_var("XDG_CONFIG_HOME", home.join(".config"));
        std::env::set_var("XDG_DATA_HOME", home.join(".local"));
        let mut config = crate::config::Config { database_path: Some(home.join("library.db")), ..Default::default() };
        config.ui.language = "de".into();
        config.ui.music = true;
        config.ui.show_genres = true;
        {
            let db = crate::db::Database::open(&config.db_path()).unwrap();
            for (title, artist, album) in [("a1", "A", "Alb"), ("a2", "A", "Alb"), ("b1", "B", "Bee")] {
                db.upsert_track(&track(title, artist, album)).unwrap();
            }
        }
        let mut app = GuiApp::new(config, &eframe::egui::Context::default()).unwrap();
        app.db.create_playlist("abend").unwrap();
        app.reload_all().unwrap();

        app.select(Column::Artists, ArtistRow::Genres.index()).unwrap();
        app.select(Column::Genres, 1).unwrap();
        let shelf = |app: &GuiApp| (app.artist_index, app.genre_index, app.albums.len(), app.tracks.len());
        let stood = shelf(&app);
        app.toggle_lists().unwrap();
        assert!(app.lists_open() && app.fourth() == Fourth::Lists);
        assert_eq!(shelf(&app), stood);
        app.select(Column::Lists, 0).unwrap();
        assert_eq!(app.editing_name(), Some("abend"));
        assert_eq!(shelf(&app), stood);

        let name = app.artist_as_tracks(0).unwrap();
        let record = app.albums.iter().position(|album| album.name == "Bee").unwrap();
        let record = app.album_as_tracks(record).unwrap();
        for carried in [name, record, vec![app.tracks[0].clone()]] {
            app.dragging = Some(Dragged::Incoming(carried));
            assert!(app.drop_into_list(usize::MAX).unwrap());
        }
        assert_eq!(app.editing_tracks.len(), 4);
        assert_eq!(app.lists[0].1, 4);
        assert_eq!(shelf(&app), stood);

        app.toggle_queue();
        assert!(app.queue_open() && !app.lists_open());
        app.toggle_lists().unwrap();
        assert!(app.lists_open() && !app.queue_open());
        app.toggle_lists().unwrap();
        assert!(!app.fourth_open());
        app.toggle_queue();
        assert!(app.queue_open());
        app.toggle_queue();
        assert!(!app.fourth_open());
        assert_eq!(shelf(&app), stood);
        let _ = std::fs::remove_dir_all(&home);
    }
}
