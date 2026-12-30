//! What the music opens on: one of the rows over the names, chosen in the menu
//! from those switched on there. The first column also comes back to it when a
//! choice in it has to start over — the search let go of, the iPod left.

use crate::config::UiConfig;
use crate::gui::{ArtistRow, GuiApp};

/// A row the window can open on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpensOn {
    /// Every record, with the names closed where the rows over them have a
    /// column of their own.
    Albums,
    /// The names, in the column the rows' own opens for them.
    Names,
    Recent,
    Heard,
    Unheard,
    Compilations,
    Genres,
}

/// In the order the rows are drawn in.
const EVERY: [OpensOn; 7] =
    [OpensOn::Names, OpensOn::Albums, OpensOn::Recent, OpensOn::Heard, OpensOn::Unheard, OpensOn::Compilations, OpensOn::Genres];

impl OpensOn {
    /// Its word in the config: not the row's name, which may be worded anew.
    fn key(self) -> &'static str {
        match self {
            OpensOn::Albums => "alben",
            OpensOn::Names => "namen",
            OpensOn::Recent => "neu",
            OpensOn::Heard => "gehört",
            OpensOn::Unheard => "ungehört",
            OpensOn::Compilations => "kompilationen",
            OpensOn::Genres => "genres",
        }
    }

    /// As the row itself is called.
    pub(in crate::gui) fn said(self) -> &'static str {
        match self {
            OpensOn::Albums => tr!("alle alben"),
            OpensOn::Names => tr!("alle künstler:innen"),
            OpensOn::Recent => tr!("zuletzt hinzugefügt"),
            OpensOn::Heard => tr!("zuletzt gehört"),
            OpensOn::Unheard => tr!("lange nicht gehört"),
            OpensOn::Compilations => tr!("kompilationen"),
            OpensOn::Genres => tr!("genres"),
        }
    }

    /// The row of the first column it is.
    pub(in crate::gui) fn row(self) -> ArtistRow {
        match self {
            OpensOn::Albums | OpensOn::Names => ArtistRow::All,
            OpensOn::Recent => ArtistRow::Recent,
            OpensOn::Heard => ArtistRow::Heard,
            OpensOn::Unheard => ArtistRow::Unheard,
            OpensOn::Compilations => ArtistRow::Compilations,
            OpensOn::Genres => ArtistRow::Genres,
        }
    }

    /// Whether it can be opened on: its row is switched on. Every record
    /// always can, with its row or without — it is what the window shows where
    /// nothing is chosen. The names are a row only in the rows' own column.
    fn there(self, ui: &UiConfig) -> bool {
        match self {
            OpensOn::Albums => true,
            OpensOn::Names => ui.filters_apart && ui.show_all_artists,
            OpensOn::Recent => ui.show_recent,
            OpensOn::Heard => ui.show_heard,
            OpensOn::Unheard => ui.show_unheard,
            OpensOn::Compilations => ui.show_compilations,
            OpensOn::Genres => ui.show_genres,
        }
    }

    /// What there is to choose from, in the order of the rows.
    pub(in crate::gui) fn offered(ui: &UiConfig) -> Vec<OpensOn> {
        EVERY.into_iter().filter(|on| on.there(ui)).collect()
    }

    /// The one in force: the one chosen, and every record while its row is
    /// switched off. The choice itself stays written, so it holds again once
    /// the row is back.
    pub(in crate::gui) fn of(ui: &UiConfig) -> OpensOn {
        let chosen = EVERY.into_iter().find(|on| on.key() == ui.opens_on);
        let chosen = chosen.unwrap_or(if ui.start_on_recent { OpensOn::Recent } else { OpensOn::Albums });
        if chosen.there(ui) { chosen } else { OpensOn::Albums }
    }

    /// Choose it.
    pub(in crate::gui) fn keep(self, ui: &mut UiConfig) {
        ui.opens_on = self.key().to_string();
        ui.start_on_recent = self == OpensOn::Recent;
    }
}

impl GuiApp {
    /// Where the first column comes back to when a choice has to start over:
    /// where the window opens — but every record on the device, which has none
    /// of the other rows.
    pub(in crate::gui) fn home(&self) -> OpensOn {
        if self.showing_ipod() { OpensOn::Albums } else { OpensOn::of(&self.config.ui) }
    }

    /// The first column back there, to be read anew by the caller.
    pub(in crate::gui) fn go_home(&mut self) {
        let home = self.home();
        self.artist_index = home.row().index();
        self.names_open |= home == OpensOn::Names;
        self.genre_index = 0;
        self.genre_picked = false;
        self.forget_hearing();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(said: &str) -> UiConfig {
        toml::from_str::<crate::config::Config>(&format!("[ui]\n{said}\n")).unwrap().ui
    }

    #[test]
    fn a_config_from_before_opens_where_it_did() {
        assert_eq!(OpensOn::of(&read("")), OpensOn::Recent);
        assert_eq!(OpensOn::of(&read("start_on_recent = true")), OpensOn::Recent);
        assert_eq!(OpensOn::of(&read("start_on_recent = false")), OpensOn::Albums);
        assert_eq!(OpensOn::of(&read("start_on_recent = false\nshow_all_artists = false")), OpensOn::Albums);
        assert_eq!(OpensOn::of(&read("start_on_recent = true\nshow_recent = false")), OpensOn::Albums);
        assert_eq!(OpensOn::of(&read("start_on_recent = false\nopens_on = \"etwas neues\"")), OpensOn::Albums);
    }

    /// Each choice comes back as it was made, and a kessler that reads only
    /// `start_on_recent` still gets the nearest to it.
    #[test]
    fn what_was_chosen_is_read_back() {
        for on in EVERY {
            let mut ui = read("show_heard = true\nshow_unheard = true\nshow_genres = true\nfilters_apart = true");
            on.keep(&mut ui);
            let config = crate::config::Config { ui, ..Default::default() };
            let again: crate::config::Config = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
            assert_eq!(OpensOn::of(&again.ui), on);
            assert_eq!(again.ui.start_on_recent, on == OpensOn::Recent);
        }
    }

    #[test]
    fn a_row_switched_off_gives_way_and_comes_back() {
        let mut ui = UiConfig::default();
        OpensOn::Compilations.keep(&mut ui);
        ui.show_compilations = false;
        assert_eq!(OpensOn::of(&ui), OpensOn::Albums);
        assert!(!OpensOn::offered(&ui).contains(&OpensOn::Compilations));
        ui.show_compilations = true;
        assert_eq!(OpensOn::of(&ui), OpensOn::Compilations);
    }

    #[test]
    fn only_rows_switched_on_are_offered() {
        let mut ui = UiConfig::default();
        assert_eq!(OpensOn::offered(&ui), [OpensOn::Albums, OpensOn::Recent, OpensOn::Compilations]);
        ui.filters_apart = true;
        assert_eq!(OpensOn::offered(&ui)[0], OpensOn::Names);
        (ui.show_all_artists, ui.show_recent, ui.show_compilations) = (false, false, false);
        assert_eq!(OpensOn::offered(&ui), [OpensOn::Albums]);
    }

    fn track(title: &str, artist: &str, genre: &str) -> crate::db::models::Track {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).and_then(|d| d.and_hms_opt(0, 0, 0)).unwrap();
        crate::db::models::Track {
            id: 0,
            path: format!("/x/{title}.mp3").into(),
            title: title.into(),
            artist: artist.into(),
            album_artist: String::new(),
            album: "Alb".into(),
            genre: genre.into(),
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

    /// The window itself: where it opens, and where the first column comes
    /// back to.
    #[test]
    #[ignore = "moves HOME; run alone"]
    fn the_window_opens_there_and_comes_back() {
        use crate::gui::Column;
        let home = std::env::temp_dir().join(format!("kessler-opens-on-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        unsafe { std::env::set_var("HOME", &home) };
        std::env::set_var("XDG_CONFIG_HOME", home.join(".config"));
        std::env::set_var("XDG_DATA_HOME", home.join(".local"));
        let opened = |on: OpensOn, genre: &str| {
            let path = home.join(format!("{}-{genre}.db", on.key()));
            let mut config = crate::config::Config { database_path: Some(path), ..Default::default() };
            let ui = &mut config.ui;
            ui.language = "de".into();
            (ui.music, ui.filters_apart, ui.show_heard, ui.show_unheard, ui.show_genres) = (true, true, true, true, true);
            on.keep(ui);
            let db = crate::db::Database::open(&config.db_path()).unwrap();
            for (title, artist) in [("a1", "A"), ("b1", "B")] {
                db.upsert_track(&track(title, artist, genre)).unwrap();
            }
            drop(db);
            GuiApp::new(config, &eframe::egui::Context::default()).unwrap()
        };
        for on in EVERY {
            let mut app = opened(on, "Jazz");
            assert_eq!(ArtistRow::at(app.artist_index), on.row(), "{on:?}");
            assert_eq!(app.all_the_names_chosen(), on == OpensOn::Names, "{on:?}");
            assert_eq!(app.genres_open(), on == OpensOn::Genres, "{on:?}");
            app.filter = Some("a1".into());
            app.after_filter_changed().unwrap();
            assert_eq!(ArtistRow::at(app.artist_index), ArtistRow::All);
            app.close_filter().unwrap();
            assert_eq!(ArtistRow::at(app.artist_index), on.row(), "{on:?}");
            app.select(Column::Artists, ArtistRow::Genres.index()).unwrap();
            app.select(Column::Genres, 1).unwrap();
            app.close_the_genres().unwrap();
            assert!(!app.genres_open(), "{on:?}");
            assert_eq!(app.all_the_names_chosen(), on == OpensOn::Names, "{on:?}");
        }
        let app = opened(OpensOn::Genres, "");
        assert_eq!((ArtistRow::at(app.artist_index), app.tracks.len()), (ArtistRow::All, 2));
        let mut app = opened(OpensOn::Recent, "Jazz");
        app.config.ui.show_recent = false;
        app.leave_hidden_music_row().unwrap();
        assert_eq!((ArtistRow::at(app.artist_index), app.tracks.len()), (ArtistRow::All, 2));
        let _ = std::fs::remove_dir_all(&home);
    }
}
