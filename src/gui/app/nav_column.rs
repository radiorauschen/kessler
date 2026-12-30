//! The keyboard in the column „navigation": the filters and the columns to
//! open in one run of rows, before every other column.
//!
//! `↑` `↓` only move the mark, over the air between the blocks, and change
//! nothing. `enter` sets the row marked — a filter is chosen, a column opens or
//! closes — and the keyboard stays. `→` goes to the column beside it, a filter
//! not set yet being set on the way, so that the column arrived in is the
//! filter's; `←` from there comes back onto the filter set. The same over the
//! music, the stations and the podcasts.
//!
//! Where the filters stand over the list, without a column, none of this
//! applies: they and the rows after them are one run.

use super::keys::PAGE_ROWS;
use super::{Beside, Opens, ShowRow};
use crate::error::Result;
use crate::gui::*;
use eframe::egui::{self, Key, Modifiers};

/// A row of the column.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::gui) enum NavRow {
    /// „alle künstler:innen": every record, with the names beside the column.
    AllTheNames,
    /// Another filter of the music, by its place in the first column.
    Music(usize),
    Radio(Opens),
    Podcasts(ShowRow),
    /// A column that can be opened.
    Column(Beside),
}

/// The keyboard on a row of the column, as long as it is nowhere else.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::gui) struct NavHand {
    row: NavRow,
    /// Where the keyboard stood in the columns behind it: moved there by a
    /// click or a key of its own, it has left this column.
    stood: Stood,
}

/// Everything that says where the keyboard is in the columns of a view.
#[derive(Debug, Clone, PartialEq)]
struct Stood {
    view: View,
    column: Option<Column>,
    podcast_column: usize,
    chosen: Option<String>,
    list: Option<crate::radio::lists::List>,
    station: Option<(Option<usize>, usize)>,
    on_the_list: bool,
}

/// The first column's rows as the column has them: „alle" is two there, the
/// names before the records.
fn music_rows(drawn: impl Fn(usize) -> bool) -> Vec<NavRow> {
    let all = ArtistRow::All.index();
    let mut rows = Vec::new();
    for index in (0..PINNED.len()).filter(|index| drawn(*index)) {
        if index == all {
            rows.push(NavRow::AllTheNames);
        }
        rows.push(NavRow::Music(index));
    }
    rows
}

impl GuiApp {
    /// The rows of the column in this view, from the top.
    pub(in crate::gui) fn nav_rows(&self) -> Vec<NavRow> {
        let mut rows = match self.view_shown() {
            View::Radio => self.radio_filters().into_iter().map(|door| NavRow::Radio(door.opens)).collect(),
            View::Podcasts => self.podcast_column_views().into_iter().map(NavRow::Podcasts).collect(),
            View::Music | View::Ipod => music_rows(|index| self.drawn(Column::Artists, index)),
        };
        rows.extend(self.columns_to_open().into_iter().flatten().map(NavRow::Column));
        rows
    }

    /// The filter that is set, where one of the rows is: a name chosen beside
    /// „alle künstler:innen", or a podcast beside „alle abos", keeps those.
    pub(in crate::gui) fn nav_set(&self) -> Option<NavRow> {
        let row = match self.view_shown() {
            View::Radio => {
                let radio = self.radio.as_ref().filter(|radio| radio.similar.is_none() && self.query().is_none())?;
                NavRow::Radio(match radio.list.as_ref().map(crate::radio::lists::List::first) {
                    _ if self.songs_in_place() => Opens::Songs,
                    Some(first) => Opens::List(first),
                    None => Opens::All,
                })
            }
            View::Podcasts => {
                let panel = &self.podcasts;
                if self.podcasts_found().is_some() {
                    return None;
                }
                NavRow::Podcasts(match () {
                    _ if self.on_all_shows() => ShowRow::Shows,
                    _ if panel.only_open => ShowRow::Open,
                    _ if panel.only_fetched => ShowRow::Fetched,
                    _ if panel.only_starred => ShowRow::Starred,
                    _ => ShowRow::All,
                })
            }
            View::Music | View::Ipod => match ArtistRow::at(self.artist_index) {
                ArtistRow::Named(_) => NavRow::AllTheNames,
                ArtistRow::All if self.names_open => NavRow::AllTheNames,
                _ => NavRow::Music(self.artist_index),
            },
        };
        self.nav_rows().contains(&row).then_some(row)
    }

    fn nav_stood(&self) -> Stood {
        let view = self.view_shown();
        let radio = self.radio.as_ref();
        Stood {
            view,
            column: matches!(view, View::Music | View::Ipod).then_some(self.focus),
            podcast_column: self.podcasts.focus,
            chosen: match view {
                View::Podcasts => self.podcasts.chosen.as_ref().map(|show| show.feed.clone()),
                View::Radio => None,
                View::Music | View::Ipod => self.selected_artist(),
            },
            list: radio.and_then(|radio| radio.list.clone()),
            station: radio.map(|radio| (radio.door, radio.cursor)),
            on_the_list: self.radio_on_the_list,
        }
    }

    /// The row of the column the keyboard is on, while it is in the column:
    /// put there, or because what stands beside it has no row chosen.
    pub(in crate::gui) fn nav_row(&self) -> Option<NavRow> {
        if self.filters_at.is_none() || self.page_in_hand().is_some() {
            return None;
        }
        let radio = self.showing_radio();
        if radio && self.radio_heard_keys.is_some() {
            return None;
        }
        if let Some(hand) = self.nav_hand.as_ref().filter(|hand| hand.stood == self.nav_stood()) {
            if self.nav_rows().contains(&hand.row) {
                return Some(hand.row.clone());
            }
        }
        if radio {
            let at = self.radio.as_ref().filter(|radio| radio.list.is_none()).and_then(|_| self.radio_door())?;
            return self.radio_filters().into_iter().nth(at).map(|door| NavRow::Radio(door.opens));
        }
        let at_a_filter = if self.showing_podcasts() {
            self.podcasts.focus == 0 && self.podcasts.chosen.is_none() && self.podcasts_found().is_none() && self.podcast_beside().is_none()
        } else {
            self.focus == Column::Artists && !matches!(ArtistRow::at(self.artist_index), ArtistRow::Named(_)) && self.name_beside().is_none()
        };
        at_a_filter.then(|| self.nav_set().or_else(|| self.nav_rows().into_iter().next())).flatten()
    }

    /// The keyboard onto `row` of the column, whatever stands chosen beside it
    /// staying as it is.
    fn nav_to(&mut self, row: NavRow) {
        self.side_in_hand = None;
        self.unmarked = false;
        match self.view_shown() {
            View::Radio => {
                self.radio_heard_keys = None;
                self.radio_page_keys = false;
            }
            View::Podcasts => {
                self.podcasts.focus = 0;
                self.podcasts.doorstep.standing = false;
                self.podcasts.picked.clear();
            }
            View::Music | View::Ipod => {
                self.focus = Column::Artists;
                self.doorstep.standing = false;
            }
        }
        self.nav_hand = Some(NavHand { row, stood: self.nav_stood() });
        self.nav_follow = true;
    }

    /// The keyboard into the column from the one beside it, onto the filter
    /// set; whether there is a column to come into.
    pub(in crate::gui) fn enter_the_navigation(&mut self) -> bool {
        if self.filters_at.is_none() {
            return false;
        }
        let row = self.nav_set().or_else(|| self.nav_rows().into_iter().next());
        if let Some(row) = row.clone() {
            self.nav_to(row);
        }
        row.is_some()
    }

    /// `row` set, as a click on it does: its filter chosen, or its column
    /// opened or closed.
    pub(in crate::gui) fn set_nav_row(&mut self, row: NavRow) -> Result<()> {
        match row {
            NavRow::AllTheNames => self.open_all_the_names()?,
            NavRow::Music(index) => self.select(Column::Artists, index)?,
            NavRow::Radio(opens) => {
                self.close_filter()?;
                self.open_radio_filter(opens);
            }
            NavRow::Podcasts(view) => {
                self.close_filter()?;
                self.podcasts.focus = 0;
                self.podcasts.untouched = false;
                self.choose_podcast_row(view);
            }
            NavRow::Column(of) => self.toggle_beside(of),
        }
        Ok(())
    }

    /// `→` from `row`: to the column beside this one, `row` set on the way
    /// where it is a filter that is not.
    fn out_of_the_navigation(&mut self, row: NavRow) -> Result<()> {
        let searched = self.query().is_some() && (self.showing_radio() || self.showing_podcasts());
        if !matches!(row, NavRow::Column(_)) && !searched && self.nav_set().as_ref() != Some(&row) {
            self.set_nav_row(row)?;
        }
        self.nav_hand = None;
        if self.showing_radio() {
            let list = self.radio_list_before().is_some();
            self.radio_on_the_list = list;
            if !list {
                self.off_the_filters();
            }
        } else if self.showing_podcasts() {
            if self.podcasts.chosen.is_none() && self.podcasts_found().is_none() {
                self.podcast_focus_by(1, false);
            }
        } else if matches!(ArtistRow::at(self.artist_index), ArtistRow::Named(_)) {
            self.scroll_to = Some(Column::Artists);
        } else {
            self.focus = Column::Artists;
            self.step_right()?;
        }
        Ok(())
    }

    /// The keys of the column while the keyboard is in it. The others go on
    /// to what they do everywhere.
    pub(in crate::gui) fn handle_nav_keys(&mut self, ctx: &egui::Context) -> Result<()> {
        const NONE: Modifiers = Modifiers::NONE;
        let Some(row) = self.nav_row() else { return Ok(()) };
        let taken = |k: Key| ctx.input_mut(|i| i.count_and_consume_key(NONE, k)) as i32;
        let pressed = |k: Key| ctx.input_mut(|i| i.consume_key(NONE, k));
        let mut by = 0;
        let mut across = 0;
        if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::G)) {
            self.g_pressed_at = None;
            by = i32::MAX / 2;
        }
        if !ctx.input(|i| i.modifiers.shift || i.modifiers.alt) {
            if pressed(Key::G) {
                let now = ctx.input(|i| i.time);
                match self.g_pressed_at.take() {
                    Some(then) if now - then < GG_WINDOW_SECS => by = i32::MIN / 2,
                    _ => self.g_pressed_at = Some(now),
                }
            }
            if pressed(Key::Home) {
                by = i32::MIN / 2;
            }
            if pressed(Key::End) {
                by = i32::MAX / 2;
            }
            if by == 0 {
                by = PAGE_ROWS * (taken(Key::PageDown) - taken(Key::PageUp));
                by += taken(Key::ArrowDown) + taken(Key::J) - taken(Key::ArrowUp) - taken(Key::K);
            }
            across = taken(Key::ArrowRight) + taken(Key::L) - taken(Key::ArrowLeft) - taken(Key::H);
        }
        let mut row = row;
        if by != 0 {
            let mut rows = self.nav_rows();
            let at = rows.iter().position(|r| *r == row).unwrap_or(0);
            row = rows.swap_remove(super::doorstep::stepped(at, by, rows.len()));
            self.nav_to(row.clone());
        }
        if pressed(Key::Enter) {
            self.set_nav_row(row.clone())?;
            self.nav_to(row.clone());
        }
        let tabs = super::keys::tabbed(ctx);
        if across > 0 || tabs > 0 {
            self.out_of_the_navigation(row)?;
        } else if tabs < 0 {
            self.nav_hand = None;
            self.round_the_end()?;
        }
        Ok(())
    }

    /// `shift` + `tab` from this column, the first: to the last there is.
    fn round_the_end(&mut self) -> Result<()> {
        if self.showing_podcasts() {
            self.podcast_focus_to_the_last();
        } else if !self.enter_the_side(true) {
            if self.showing_radio() {
                self.heard_takes_the_keys();
            } else {
                let fourth = self.queue_open() || self.lists_open();
                self.focus_column(super::keys::column_by_tab(Column::Artists, self.genres_open(), !self.merged(), fourth, true))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn past_the_genres_come_the_columns_to_open() {
        let rows = music_rows(|_| true);
        assert_eq!(rows[..2], [NavRow::AllTheNames, NavRow::Music(ArtistRow::All.index())]);
        assert_eq!(rows.len(), PINNED.len() + 1);
        assert_eq!(rows.last(), Some(&NavRow::Music(ArtistRow::Genres.index())));
        let without = music_rows(|index| index != ArtistRow::All.index());
        assert_eq!(without.len(), PINNED.len() - 1);
        assert!(!without.contains(&NavRow::AllTheNames));
    }

    struct Hand {
        ctx: egui::Context,
        app: GuiApp,
        now: f64,
    }

    impl Hand {
        fn press(&mut self, key: Key) {
            self.press_with(key, Modifiers::NONE);
        }

        fn press_with(&mut self, key: Key, modifiers: Modifiers) {
            for pressed in [true, false] {
                self.now += 3.0;
                let events = vec![egui::Event::ModifiersChanged(modifiers), egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }];
                let input = egui::RawInput { time: Some(self.now), focused: true, events, ..Default::default() };
                let app = &mut self.app;
                let mut out = self.ctx.run_ui(input, |ui| app.handle_keys(ui.ctx()).unwrap());
                out.textures_delta.clear();
            }
        }

        fn at(&self) -> Option<NavRow> {
            self.app.nav_row()
        }

        /// Through every row with `↓`, nothing set on the way, and back up
        /// again.
        fn walks_every_row(&mut self) {
            let rows = self.app.nav_rows();
            let set = self.app.nav_set();
            for _ in 0..rows.len() {
                self.press(Key::ArrowUp);
            }
            for row in &rows {
                assert_eq!(self.at().as_ref(), Some(row));
                assert_eq!(self.app.nav_set(), set, "nothing is set by going past {row:?}");
                self.press(Key::ArrowDown);
            }
            assert_eq!(self.at().as_ref(), rows.last(), "it stops at the last");
            for row in rows.iter().rev() {
                assert_eq!(self.at().as_ref(), Some(row));
                self.press(Key::K);
            }
        }

        fn go_to(&mut self, row: &NavRow) {
            let place = |of: &NavRow| self.app.nav_rows().iter().position(|r| r == of).unwrap() as i32;
            let by = place(row) - place(&self.at().unwrap());
            for _ in 0..by.abs() {
                self.press(if by > 0 { Key::ArrowDown } else { Key::ArrowUp });
            }
            assert_eq!(self.at().as_ref(), Some(row));
        }

        /// `enter` on each column to open: it opens and closes, the filter
        /// stays, the keyboard too.
        fn opens_every_column(&mut self) {
            let set = self.app.nav_set();
            for of in self.app.columns_to_open().into_iter().flatten() {
                self.go_to(&NavRow::Column(of));
                let was = self.app.stands_beside(of);
                for open in [!was, was] {
                    self.press(Key::Enter);
                    assert_eq!(self.app.stands_beside(of), open, "{of:?}");
                    assert_eq!(self.at(), Some(NavRow::Column(of)));
                    assert_eq!(self.app.nav_set(), set);
                }
            }
        }

        /// The letters of the columns work from inside the column.
        fn letters_open(&mut self, keys: &[(Key, Fourth)]) {
            for (key, side) in keys {
                let was = self.app.stands_beside(Beside::Side(*side));
                self.press(*key);
                assert_eq!(self.app.stands_beside(Beside::Side(*side)), !was, "{key:?}");
                self.press(*key);
            }
        }
    }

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

    /// The rules of the column in each of the views, by the keys themselves.
    #[test]
    #[ignore = "moves HOME; run alone"]
    fn the_keyboard_marks_sets_and_goes_on() {
        let home = std::env::temp_dir().join(format!("kessler-nav-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        unsafe { std::env::set_var("HOME", &home) };
        std::env::set_var("XDG_CONFIG_HOME", home.join(".config"));
        std::env::set_var("XDG_DATA_HOME", home.join(".local"));
        let mut config = crate::config::Config { database_path: Some(home.join("library.db")), ..Default::default() };
        config.ui.language = "de".into();
        config.ui.filters_apart = true;
        (config.ui.music, config.ui.radio, config.ui.podcasts) = (true, true, true);
        (config.ui.show_all_artists, config.ui.show_recent, config.ui.show_genres) = (true, true, true);
        (config.ui.radio_lands, config.ui.radio_songs, config.ui.radio_discover) = (true, true, true);
        (config.ui.podcast_newest, config.ui.podcast_open, config.ui.podcast_fetched) = (true, true, true);
        {
            let db = crate::db::Database::open(&config.db_path()).unwrap();
            for (title, artist, album) in [("a1", "A", "Alb"), ("a2", "A", "Alb"), ("b1", "B", "Bee")] {
                db.upsert_track(&track(title, artist, album)).unwrap();
            }
        }
        let ctx = egui::Context::default();
        let mut app = GuiApp::new(config, &ctx).unwrap();
        app.side_fits = true;
        app.filters_at = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 600.0)));
        let mut hand = Hand { ctx, app, now: 100.0 };
        music(&mut hand);
        radio(&mut hand);
        podcasts(&mut hand);
        podcasts_under_the_views(&mut hand);
        let _ = std::fs::remove_dir_all(&home);
    }

    fn music(hand: &mut Hand) {
        let recent = NavRow::Music(ArtistRow::Recent.index());
        let genres = NavRow::Music(ArtistRow::Genres.index());
        hand.walks_every_row();
        hand.opens_every_column();
        hand.letters_open(&[(Key::W, Fourth::Queue), (Key::I, Fourth::Artist), (Key::Y, Fourth::Lyrics), (Key::O, Fourth::Others), (Key::Z, Fourth::Equalizer), (Key::T, Fourth::Log)]);

        hand.go_to(&recent);
        hand.press(Key::Enter);
        assert_eq!((hand.at(), hand.app.nav_set()), (Some(recent.clone()), Some(recent.clone())));
        hand.press(Key::ArrowRight);
        assert_eq!((hand.at(), hand.app.focus), (None, hand.app.after_the_names()));
        hand.press(Key::ArrowLeft);
        assert_eq!(hand.at(), Some(recent.clone()));
        hand.go_to(&genres);
        assert_eq!(hand.app.nav_set(), Some(recent.clone()));
        hand.press(Key::ArrowRight);
        assert_eq!((hand.app.focus, hand.app.nav_set()), (Column::Genres, Some(genres.clone())));
        hand.press(Key::ArrowLeft);
        assert_eq!(hand.at(), Some(genres.clone()));
        let queue = Beside::Side(Fourth::Queue);
        let stood = hand.app.stands_beside(queue);
        hand.go_to(&NavRow::Column(queue));
        hand.press(Key::ArrowRight);
        assert_eq!((hand.app.stands_beside(queue), hand.app.focus), (stood, Column::Genres));
        hand.press(Key::ArrowLeft);

        hand.go_to(&NavRow::AllTheNames);
        hand.press(Key::ArrowRight);
        assert_eq!((hand.at(), hand.app.name_beside()), (None, Some(0)));
        hand.press(Key::ArrowDown);
        assert_eq!(hand.app.selected_artist().as_deref(), Some("B"));
        hand.press(Key::ArrowLeft);
        assert_eq!((hand.at(), hand.app.selected_artist().as_deref()), (Some(NavRow::AllTheNames), Some("B")));
        assert!(!hand.app.focused(Column::Artists));
        hand.walks_every_row();
        assert_eq!(hand.app.selected_artist().as_deref(), Some("B"));
        hand.go_to(&NavRow::AllTheNames);
        hand.press(Key::ArrowRight);
        assert_eq!((hand.at(), hand.app.selected_artist().as_deref()), (None, Some("B")));
        hand.press(Key::ArrowUp);
        hand.press(Key::ArrowUp);
        assert_eq!((hand.at(), hand.app.selected_artist().as_deref()), (None, Some("A")));
        hand.press(Key::Tab);
        assert_eq!(hand.app.focus, hand.app.after_the_names());
        hand.press_with(Key::Tab, Modifiers::SHIFT);
        hand.press_with(Key::Tab, Modifiers::SHIFT);
        assert_eq!(hand.at(), Some(NavRow::AllTheNames));
        hand.press_with(Key::Tab, Modifiers::SHIFT);
        assert!(hand.at().is_none() && hand.app.focus != Column::Artists);
        hand.press(Key::Tab);
        assert_eq!(hand.at(), Some(NavRow::AllTheNames));
        hand.press(Key::Enter);
        assert_eq!((hand.at(), hand.app.selected_artist()), (Some(NavRow::AllTheNames), None));
    }

    fn radio(hand: &mut Hand) {
        use crate::radio::lists::List;
        let station = |name: &str, land: &str| crate::radio::Station { name: name.into(), url: format!("http://{name}"), country: land.into(), ..Default::default() };
        hand.app.read_from(true, false);
        let mut radio = Box::new(crate::radio::Radio::open());
        radio.kept = vec![station("eins", "DE"), station("zwei", "FR")];
        radio.shelves.lands = vec![("DE".into(), vec!["http://eins".into()]), ("FR".into(), vec!["http://zwei".into()])];
        hand.app.radio = Some(radio);
        let lands = NavRow::Radio(Opens::List(List::Lands));
        let all = NavRow::Radio(Opens::All);

        hand.press(Key::ArrowUp);
        hand.press(Key::ArrowUp);
        assert_eq!(hand.at(), None);
        hand.press(Key::ArrowLeft);
        assert_eq!(hand.at(), Some(all.clone()));
        hand.walks_every_row();
        hand.opens_every_column();
        hand.letters_open(&[(Key::I, Fourth::Artist), (Key::Y, Fourth::Lyrics), (Key::Z, Fourth::Equalizer), (Key::T, Fourth::Log)]);
        let stood = hand.app.sides_now();
        hand.press(Key::O);
        assert_eq!(hand.app.sides_now(), stood);
        assert!(!hand.app.side_is_open(Fourth::Others));

        hand.go_to(&lands);
        hand.press(Key::Enter);
        assert_eq!((hand.at(), hand.app.nav_set()), (Some(lands.clone()), Some(lands.clone())));
        hand.press(Key::ArrowRight);
        assert_eq!(hand.at(), None);
        hand.press(Key::ArrowDown);
        let chosen = hand.app.radio.as_ref().unwrap().list.clone();
        assert!(matches!(chosen, Some(List::Land(_))) && hand.app.radio_on_the_list);
        hand.press(Key::ArrowLeft);
        assert_eq!((hand.at(), &hand.app.radio.as_ref().unwrap().list), (Some(lands.clone()), &chosen));
        hand.press(Key::ArrowRight);
        assert!(hand.at().is_none() && hand.app.radio_on_the_list);
        hand.press(Key::ArrowLeft);

        hand.go_to(&all);
        hand.press(Key::ArrowRight);
        assert_eq!((hand.at(), hand.app.nav_set()), (None, Some(all.clone())));
        assert!(hand.app.stations_in_hand());
        hand.press(Key::ArrowDown);
        hand.press(Key::ArrowRight);
        assert_eq!(hand.app.page_in_hand(), Some(super::super::STATION_PAGE));
        hand.press(Key::ArrowLeft);
        assert!(hand.app.stations_in_hand());
        let column = hand.app.filters_at.take();
        hand.press(Key::ArrowRight);
        assert_eq!(hand.app.page_in_hand(), Some(super::super::STATION_PAGE));
        hand.press(Key::Escape);
        assert!(hand.app.stations_in_hand());
        hand.app.filters_at = column;
    }

    fn podcasts(hand: &mut Hand) {
        let show = |title: &str| crate::podcast::Show { title: title.into(), feed: format!("http://{title}"), ..Default::default() };
        hand.app.show_podcasts();
        hand.app.podcasts.kept.show = vec![show("eins"), show("zwei")];
        let row = |view: ShowRow| NavRow::Podcasts(view);
        hand.press(Key::ArrowLeft);
        hand.walks_every_row();
        hand.opens_every_column();
        hand.letters_open(&[(Key::W, Fourth::Queue), (Key::I, Fourth::Artist), (Key::Z, Fourth::Equalizer), (Key::T, Fourth::Log)]);

        hand.go_to(&row(ShowRow::Open));
        hand.press(Key::Enter);
        assert_eq!((hand.at(), hand.app.nav_set()), (Some(row(ShowRow::Open)), Some(row(ShowRow::Open))));
        hand.press(Key::ArrowRight);
        assert_eq!((hand.at(), hand.app.podcasts.focus), (None, 1));
        hand.press(Key::ArrowLeft);
        assert_eq!(hand.at(), Some(row(ShowRow::Open)));

        hand.go_to(&row(ShowRow::Shows));
        hand.press(Key::ArrowRight);
        assert!(hand.at().is_none() && hand.app.podcast_beside().is_some());
        hand.press(Key::ArrowDown);
        let chosen = hand.app.podcasts.chosen.clone();
        assert!(chosen.is_some());
        hand.press(Key::ArrowLeft);
        assert!(hand.at() == Some(row(ShowRow::Shows)) && hand.app.podcasts.chosen == chosen);
        hand.press(Key::ArrowRight);
        assert!(hand.at().is_none() && hand.app.podcasts.chosen == chosen && hand.app.podcasts.focus == 0);
        assert!(!hand.app.episode_page_shown());
    }

    /// Without the column the episode's page stands with every view, and the
    /// keyboard goes into it only while something is on it.
    fn podcasts_under_the_views(hand: &mut Hand) {
        use crate::podcast::{Episode, Feed};
        hand.app.config.ui.filters_apart = false;
        hand.app.filters_at = None;
        hand.app.podcasts.info_open = false;
        hand.app.config.ui.podcast_queue = false;
        for show in hand.app.podcasts.kept.show.clone() {
            let episode = |n: u32| Episode { id: format!("{}-{n}", show.title), title: format!("folge {n}"), at: 1000 - i64::from(n), ..Default::default() };
            hand.app.podcasts.feeds.insert(show.feed.clone(), Feed { title: show.title.clone(), episodes: (0..3).map(episode).collect(), ..Default::default() });
        }
        hand.app.podcasts.feeds_version += 1;
        let podcasts = hand.app.podcasts.kept.show.clone().into_iter().map(ShowRow::Podcast);
        for row in hand.app.podcast_views().into_iter().chain(podcasts) {
            hand.app.choose_podcast_row(row.clone());
            assert!(hand.app.podcasts.episode.is_none() && hand.app.episode_page_shown() && !hand.app.episodes_away(), "{row:?}");
        }
        hand.app.choose_podcast_row(ShowRow::All);
        hand.app.podcasts.focus = 0;
        hand.press(Key::ArrowRight);
        assert!(hand.app.podcasts.focus == 1 && hand.app.podcasts.episode.is_some());
        hand.press(Key::ArrowRight);
        assert_eq!(hand.app.page_in_hand(), Some(super::super::EPISODE_PAGE));
        hand.press(Key::ArrowLeft);
        hand.press(Key::Escape);
        assert!(hand.app.podcasts.episode.is_none() && hand.app.episode_page_shown());
        hand.press(Key::ArrowRight);
        assert_eq!((hand.app.podcasts.focus, hand.app.page_in_hand()), (1, None), "nothing to go to");
        hand.press_with(Key::A, Modifiers::COMMAND);
        hand.app.podcasts.episode = None;
        hand.press(Key::ArrowRight);
        assert_eq!(hand.app.page_in_hand(), Some(super::super::EPISODE_PAGE));
        hand.app.podcasts.picked.clear();
        hand.press(Key::ArrowDown);
        assert_eq!((hand.app.podcasts.focus, hand.app.podcasts.episode.is_some()), (1, true));
        hand.app.choose_podcast_row(ShowRow::Starred);
        assert!(hand.app.podcasts.episode.is_none() && hand.app.episode_page_shown());
    }
}
