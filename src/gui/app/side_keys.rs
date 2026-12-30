//! The keyboard in the side: which page has it — the log, the words, the
//! information, the equalizer, an episode —, how it gets there and out again,
//! and the keys it has while it is there. What they do on the page itself is
//! worked out in [`crate::gui::library`]'s `page_keys`.

use crate::gui::library::{act_on_page, go_beside_on_page, go_on_page, leave_page, nudge_on_page, page_pressed, pages_at_rest, Go, Pressed};
use crate::gui::*;

/// The key of an episode's page, the podcasts' third column.
pub(in crate::gui) const EPISODE_PAGE: &str = "episode-page";

/// The key of a station's page, the radio's second column.
pub(in crate::gui) const STATION_PAGE: &str = "station-page";

impl GuiApp {
    /// The pages beside the columns, left to right, where they have a place of
    /// their own — not in the narrow window of the music, whose strip goes to
    /// them as to its other columns, nor in the podcasts, whose columns are
    /// counted ([`crate::gui::app::podcasts::PodcastPanel::focus`]).
    fn side_pages(&self) -> Vec<Fourth> {
        if self.showing_podcasts() {
            return Vec::new();
        }
        if self.showing_radio() {
            return match self.beside_the_programme() {
                Some(app::Beside::Side(_)) if self.all_sides() => Fourth::SIDES.into_iter().filter(|s| *s != Fourth::Device && self.side_is_open(*s)).collect(),
                Some(app::Beside::Side(side)) => vec![side],
                _ => Vec::new(),
            };
        }
        if self.narrow {
            return Vec::new();
        }
        if self.all_sides() {
            return Fourth::SIDES.into_iter().filter(|s| self.side_is_open(*s)).collect();
        }
        self.right_side().into_iter().collect()
    }

    /// The side the keyboard is in, if it is in one.
    fn side_with_hand(&self) -> Option<Fourth> {
        if let Some((from, side)) = self.side_in_hand {
            let pages = self.side_pages();
            if from == self.focus && !pages.is_empty() {
                return if pages.contains(&side) { Some(side) } else { pages.first().copied().filter(|_| !self.all_sides()) };
            }
        }
        let music = !self.showing_radio() && !self.showing_podcasts();
        (music && self.narrow && self.focus == Column::Queue).then(|| self.right_side()).flatten()
    }

    /// The page the keyboard is in, by the key it is drawn under.
    pub(in crate::gui) fn page_in_hand(&self) -> Option<&'static str> {
        if self.showing_podcasts() {
            return match (self.podcasts.focus, self.beside_the_episode()) {
                (2, _) if self.episode_page_in_reach() => Some(EPISODE_PAGE),
                (3, Some(app::Beside::Side(side))) if side != Fourth::Queue => Some(side.key()),
                _ => None,
            };
        }
        let page = self.showing_radio() && self.radio_page_keys && self.radio_heard_keys.is_none();
        self.side_with_hand().map(Fourth::key).or_else(|| (page && self.station_shown().is_some()).then_some(STATION_PAGE))
    }

    /// Whether the page `key` shows the keyboard in it as it is drawn: not
    /// while something on it is typed into.
    pub(in crate::gui) fn hand_on(&self, key: &str) -> bool {
        self.page_in_hand() == Some(key) && self.artist_form.is_none() && self.naming_device.is_none()
    }

    /// Whether `column` has the keyboard: it is the one stood in, and the
    /// keyboard is not in a page beside it, nor in the filters' own column
    /// before it.
    pub(in crate::gui) fn focused(&self, column: Column) -> bool {
        self.focus == column && self.page_in_hand().is_none() && !(column == Column::Artists && self.nav_row().is_some())
    }

    /// Whether the radio's stations have the keyboard, rather than what was
    /// heard or a page beside it.
    pub(in crate::gui) fn stations_in_hand(&self) -> bool {
        self.radio_heard_keys.is_none() && self.focused(Column::Artists)
    }

    /// The row of what was heard, or of the songs kept, the keyboard is on.
    pub(in crate::gui) fn heard_in_hand(&self) -> Option<usize> {
        self.radio_heard_keys.filter(|_| self.page_in_hand().is_none())
    }

    /// Whether the page `key` has something for the keyboard: a thing to press,
    /// or more than fits. One with neither is read at a glance, and the
    /// keyboard in it would be nowhere to be seen; in a narrow window the
    /// column is gone to all the same, to be read at all.
    pub(in crate::gui) fn answers_the_keys(&self, key: &str) -> bool {
        self.narrow || !self.pages_at_rest.contains(&key)
    }

    /// Into the side's first page, or its last with `back`; whether there is
    /// one.
    pub(in crate::gui) fn enter_the_side(&mut self, back: bool) -> bool {
        let mut pages = self.side_pages();
        pages.retain(|side| self.answers_the_keys(side.key()));
        let side = if back { pages.last() } else { pages.first() };
        self.side_in_hand = side.map(|side| (self.focus, *side));
        if side.is_some() {
            self.nav_hand = None;
            self.radio_page_keys = false;
        }
        side.is_some()
    }

    /// `←`: a column to the left. Where the filters have a column of their own,
    /// from a name into it, the name staying chosen; and from the records to a
    /// name while a filter holds.
    pub(in crate::gui) fn step_left(&mut self) -> Result<()> {
        if self.stand_beside_the_filter(false) {
            return Ok(());
        }
        let on_a_name = self.focus == Column::Artists && matches!(ArtistRow::at(self.artist_index), ArtistRow::Named(_));
        if on_a_name && self.enter_the_navigation() {
            return Ok(());
        }
        let was = self.focus;
        self.focus_column(was.left())?;
        if was != Column::Artists {
            self.stand_beside_the_filter(true);
        }
        Ok(())
    }

    /// `→`: a column to the right, from a filter in a column of its own to the
    /// names beside it, and past the last column into the side.
    pub(in crate::gui) fn step_right(&mut self) -> Result<()> {
        if self.stand_beside_the_filter(true) {
            return Ok(());
        }
        let was = self.focus;
        self.focus_column(was.right())?;
        if self.focus == was {
            self.enter_the_side(false);
        }
        Ok(())
    }

    /// `tab` among the music's columns and the pages beside them, `back` with
    /// `shift`: round and round.
    pub(in crate::gui) fn tab_on(&mut self, back: bool) -> Result<()> {
        if self.stand_beside_the_filter(!back) {
            return Ok(());
        }
        let on_a_name = self.focus == Column::Artists && matches!(ArtistRow::at(self.artist_index), ArtistRow::Named(_));
        if back && on_a_name && self.enter_the_navigation() {
            return Ok(());
        }
        let fourth = self.queue_open() || self.lists_open() || (self.narrow && self.fourth_open());
        let to = super::keys::column_by_tab(self.focus, self.genres_open(), !self.merged(), fourth, back);
        let round = if back { self.focus == Column::Artists } else { to == Column::Artists };
        if round && self.enter_the_side(back) {
            return Ok(());
        }
        self.focus_column(to)?;
        if back {
            self.stand_beside_the_filter(true);
        } else if round {
            self.enter_the_navigation();
        }
        Ok(())
    }

    /// One page on in the side, or back; whether there was one.
    fn along_the_side(&mut self, back: bool) -> bool {
        let pages = self.side_pages();
        let Some(at) = self.side_with_hand().and_then(|side| pages.iter().position(|p| *p == side)) else { return false };
        let answers = |side: &&Fourth| self.answers_the_keys(side.key());
        let next = if back { pages[..at].iter().rev().find(answers) } else { pages[at + 1..].iter().find(answers) }.copied();
        if let Some(next) = next {
            self.side_in_hand = Some((self.focus, next));
        }
        next.is_some()
    }

    /// Out of the side at its left end, to the column before it.
    fn out_to_the_left(&mut self) -> Result<()> {
        self.side_in_hand = None;
        if self.showing_podcasts() {
            self.podcast_focus_by(-1, false);
        } else if self.showing_radio() {
            self.heard_takes_the_keys();
        } else if self.narrow {
            self.focus_column(Column::Tracks)?;
        } else {
            let last = if self.queue_open() || self.lists_open() { Column::Queue } else { Column::Tracks };
            if !(last == Column::Queue && matches!(self.focus, Column::Queue | Column::Lists)) {
                self.focus_column(last)?;
            }
        }
        Ok(())
    }

    /// The keys of the page the keyboard is in; which page that was. They come
    /// before every other key that moves, plays or takes away: nothing out of
    /// the keyboard's sight answers them.
    pub(in crate::gui) fn handle_page_keys(&mut self, ctx: &egui::Context) -> Result<Option<&'static str>> {
        use egui::{Key, Modifiers};
        const NONE: Modifiers = Modifiers::NONE;
        const SHIFT: Modifiers = Modifiers::SHIFT;
        self.pages_at_rest = pages_at_rest(ctx);
        match page_pressed(ctx) {
            Some(Pressed::On(STATION_PAGE)) if self.showing_radio() => {
                self.stations_take_the_keys();
                self.radio_page_keys = true;
            }
            Some(Pressed::On(key)) => {
                if let Some(side) = self.side_pages().into_iter().find(|side| side.key() == key) {
                    self.side_in_hand = Some((self.focus, side));
                }
            }
            Some(Pressed::Beside) => {
                self.side_in_hand = None;
                self.radio_page_keys = false;
            }
            None => {}
        }
        let Some(page) = self.page_in_hand() else {
            self.side_in_hand = None;
            leave_page(ctx);
            return Ok(None);
        };
        let taken = |m: Modifiers, k: Key| ctx.input_mut(|i| i.count_and_consume_key(m, k)) as i32;
        let pressed = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));

        let nudge = taken(SHIFT, Key::ArrowUp) + taken(SHIFT, Key::K) - taken(SHIFT, Key::ArrowDown) - taken(SHIFT, Key::J);
        if nudge != 0 {
            nudge_on_page(ctx, nudge);
        }
        let mut go = None;
        if pressed(SHIFT, Key::G) || pressed(NONE, Key::End) {
            self.g_pressed_at = None;
            go = Some(Go::Foot);
        } else if pressed(NONE, Key::G) {
            let now = ctx.input(|i| i.time);
            match self.g_pressed_at.take() {
                Some(then) if now - then < GG_WINDOW_SECS => go = Some(Go::Top),
                _ => self.g_pressed_at = Some(now),
            }
        } else if pressed(NONE, Key::Home) {
            go = Some(Go::Top);
        }
        let sheet = taken(NONE, Key::PageDown) - taken(NONE, Key::PageUp);
        let line = taken(NONE, Key::ArrowDown) + taken(NONE, Key::J) - taken(NONE, Key::ArrowUp) - taken(NONE, Key::K);
        if sheet != 0 {
            go = Some(if sheet > 0 { Go::PageDown } else { Go::PageUp });
        } else if line != 0 {
            go = Some(if line > 0 { Go::Down } else { Go::Up });
        }
        if let Some(go) = go {
            go_on_page(ctx, page, go);
        }

        pressed(Modifiers::COMMAND, Key::A);
        if page != EPISODE_PAGE {
            if pressed(NONE, Key::Enter) {
                act_on_page(ctx, page);
            }
        } else if ctx.input(|i| i.key_pressed(Key::Enter)) && act_on_page(ctx, page) {
            pressed(NONE, Key::Enter);
        }

        let across = taken(NONE, Key::ArrowRight) + taken(NONE, Key::L) - taken(NONE, Key::ArrowLeft) - taken(NONE, Key::H);
        let tabs = super::keys::tabbed(ctx);
        if across != 0 {
            let right = across > 0;
            if !go_beside_on_page(ctx, page, right) {
                if self.showing_podcasts() {
                    self.podcast_focus_by(across.signum(), false);
                } else if page == STATION_PAGE {
                    self.out_of_the_station_page(ctx, right);
                } else if !self.along_the_side(!right) && !right {
                    self.out_to_the_left()?;
                }
            }
        } else if tabs != 0 {
            let back = tabs < 0;
            if self.showing_podcasts() {
                self.podcast_focus_by(tabs.signum(), true);
            } else if page == STATION_PAGE {
                if !self.out_of_the_station_page(ctx, !back) {
                    self.round_to_the_first_in_radio();
                }
            } else if !self.along_the_side(back) {
                if back {
                    self.out_to_the_left()?;
                } else {
                    self.stations_take_the_keys();
                    self.focus_column(Column::Artists)?;
                    self.enter_the_navigation();
                }
            }
        } else if pressed(NONE, Key::Escape) {
            if self.showing_podcasts() {
                self.podcasts.focus = 1;
            } else if page == STATION_PAGE {
                self.stations_take_the_keys();
            } else if self.side_in_hand.take().is_none() {
                self.out_to_the_left()?;
            }
        }
        if self.page_in_hand() != Some(page) {
            leave_page(ctx);
        }
        Ok(Some(page))
    }
}
