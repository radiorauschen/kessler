//! The keyboard between the filters' column and the one beside it.
//!
//! With `[ui] filters_apart` the filters stand before the names, or before the
//! podcasts. `→` from a filter goes to the column beside it and stands on a row
//! there without choosing it: the filter holds, and the columns after it go on
//! showing what it shows. `→` once more goes to those; the first `↑` or `↓`
//! chooses a row, which is what lets the filter go; `←` is back on the filter.
//! What the keyboard does among the filters is [`super::nav_column`]'s.
//! Over the list, where there is no column of their own, none of this happens:
//! the filters and the rows after them are one run.
//!
//! The radio has the same step between its rows and its stations, but chooses
//! neither by standing on it, so it needs nothing of this.

use crate::error::Result;
use crate::gui::{ArtistRow, Column, GuiApp};
use crate::podcast::Show;

/// The keyboard on a row beside the filter chosen, that row not chosen yet.
#[derive(Default)]
pub struct Doorstep {
    /// Whether it stands there.
    pub standing: bool,
    /// The row it stood on or chose last, by its name or its feed: where it
    /// comes back to.
    pub last: Option<String>,
}

impl Doorstep {
    /// Which of `rows` it goes to: the last one, or the first where that is not
    /// among them. None where there are no rows.
    fn among<'a>(&self, rows: impl IntoIterator<Item = &'a str>) -> Option<usize> {
        let mut any = false;
        let last = self.last.as_deref();
        let found = rows.into_iter().inspect(|_| any = true).position(|row| Some(row) == last);
        found.or(any.then_some(0))
    }
}

/// The row `by` further on among `len`, held at their ends: at an end the step
/// chooses the row stood on.
pub(super) fn stepped(at: usize, by: i32, len: usize) -> usize {
    (at as i64 + i64::from(by)).clamp(0, len.saturating_sub(1) as i64) as usize
}

impl GuiApp {
    /// Whether the music's first column stands at a filter, with the names in
    /// a column beside it.
    pub(in crate::gui) fn filter_before_the_names(&self) -> bool {
        self.filters_at.is_some() && self.names_shown() && !self.artists.is_empty() && !matches!(ArtistRow::at(self.artist_index), ArtistRow::Named(_))
    }

    /// Whether the music's names are drawn. Always, but where the filters have
    /// a column of their own: there they are a column the filters open, as the
    /// genres are — with „alle künstler:innen" chosen, or a name, and not on
    /// opening the window. Otherwise every filter would have to reach past
    /// them to what it shows. Where that row is switched off, nothing would
    /// open them, so they stand.
    pub(in crate::gui) fn names_shown(&self) -> bool {
        self.names_shown_beside(self.filters_at.is_some())
    }

    /// [`Self::names_shown`], with the filters' column there or not.
    pub(in crate::gui) fn names_shown_beside(&self, filters_apart: bool) -> bool {
        let all = ArtistRow::All.index();
        !filters_apart
            || self.showing_radio()
            || self.showing_podcasts()
            || !self.drawn(Column::Artists, all)
            || matches!(ArtistRow::at(self.artist_index), ArtistRow::Named(_))
            || (self.names_open && self.artist_index == all)
    }

    /// Note what the first column was set to, for [`Self::names_shown`]: a
    /// name keeps the names open, any filter closes them — „alle" too, which
    /// beside the filters is every record; only [`Self::open_all_the_names`]
    /// opens them.
    pub(in crate::gui) fn names_follow(&mut self) {
        self.names_open = matches!(ArtistRow::at(self.artist_index), ArtistRow::Named(_));
    }

    /// Whether „alle künstler:innen" is the filter chosen: „alle" with the
    /// names beside it.
    pub(in crate::gui) fn all_the_names_chosen(&self) -> bool {
        self.names_open && self.artist_index == ArtistRow::All.index()
    }

    /// Whether what stands after the names is away: with „alle künstler:innen"
    /// chosen beside the filters' own column the names stand where the records
    /// would, and the records come with a name chosen; with „genres", beside
    /// the filters' column or not, the genres stand there, and the records come
    /// with a genre chosen.
    pub(in crate::gui) fn after_the_names_away(&self) -> bool {
        self.after_the_names_away_beside(self.filters_at.is_some())
    }

    /// [`Self::after_the_names_away`], with the filters' column there or not.
    pub(in crate::gui) fn after_the_names_away_beside(&self, filters_apart: bool) -> bool {
        !self.showing_radio() && !self.showing_podcasts() && ((filters_apart && self.all_the_names_chosen()) || (self.genres_open() && !self.genre_picked))
    }

    /// „alle künstler:innen": everything, with the names beside the filters.
    pub(in crate::gui) fn open_all_the_names(&mut self) -> Result<()> {
        self.select(Column::Artists, ArtistRow::All.index())?;
        self.names_open = true;
        self.scroll_to = Some(Column::Artists);
        Ok(())
    }

    /// The name the keyboard stands on without its being chosen, by its place
    /// among the names.
    pub(in crate::gui) fn name_beside(&self) -> Option<usize> {
        if !self.doorstep.standing || self.focus != Column::Artists || !self.filter_before_the_names() {
            return None;
        }
        self.doorstep.among(self.artists.iter().map(|artist| artist.name.as_str()))
    }

    /// The keyboard from the filter chosen to the names, or back to it; whether
    /// it was not there already.
    pub(in crate::gui) fn stand_beside_the_filter(&mut self, on: bool) -> bool {
        if self.focus != Column::Artists || !self.filter_before_the_names() || on == self.name_beside().is_some() {
            return false;
        }
        self.doorstep.standing = on;
        if let Some(name) = self.name_beside().and_then(|at| self.artists.get(at)).map(|artist| artist.name.clone()) {
            self.doorstep.last = Some(name);
        }
        self.unmarked = false;
        self.scroll_to = Some(Column::Artists);
        true
    }

    /// The name stood on, chosen, or the one `by` further on; whether one was
    /// stood on.
    pub(in crate::gui) fn choose_the_name_beside(&mut self, by: i32) -> Result<bool> {
        let Some(at) = self.name_beside() else { return Ok(false) };
        let row = ArtistRow::Named(stepped(at, by, self.artists.len()));
        self.select(Column::Artists, row.index())?;
        self.scroll_to = Some(Column::Artists);
        Ok(true)
    }

    /// Whether the podcasts' first column stands at a view, with the podcasts
    /// in a column beside it.
    fn view_before_the_podcasts(&self) -> bool {
        self.filters_at.is_some() && self.podcasts.chosen.is_none() && self.podcasts.search.is_none() && !self.podcasts.kept.show.is_empty() && self.shows_shown()
    }

    /// The podcast the keyboard stands on without its being chosen.
    pub(in crate::gui) fn podcast_beside(&self) -> Option<Show> {
        if !self.podcasts.doorstep.standing || self.podcasts.focus != 0 || !self.view_before_the_podcasts() {
            return None;
        }
        let mut shows = self.shows_in_order();
        let at = self.podcasts.doorstep.among(shows.iter().map(|show| show.feed.as_str()))?;
        Some(shows.swap_remove(at))
    }

    /// The keyboard from the view chosen to the podcasts, or back to it;
    /// whether it was not there already.
    pub(in crate::gui) fn stand_beside_the_view(&mut self, on: bool) -> bool {
        if self.podcasts.focus != 0 || !self.view_before_the_podcasts() || on == self.podcast_beside().is_some() {
            return false;
        }
        self.podcasts.doorstep.standing = on;
        if let Some(feed) = self.podcast_beside().map(|show| show.feed) {
            self.podcasts.follow.replace(Some(feed.clone()));
            self.podcasts.doorstep.last = Some(feed);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_back_to_the_last_row_or_the_first() {
        let step = |last: Option<&str>| Doorstep { standing: true, last: last.map(str::to_string) };
        assert_eq!(step(Some("b")).among(["a", "b", "c"]), Some(1));
        assert_eq!(step(Some("gone")).among(["a", "b"]), Some(0));
        assert_eq!(step(None).among(["a", "b"]), Some(0));
        assert_eq!(step(Some("a")).among([]), None);
    }

    #[test]
    fn a_step_at_an_end_stays_on_the_row() {
        assert_eq!(stepped(0, -1, 3), 0);
        assert_eq!(stepped(0, 1, 3), 1);
        assert_eq!(stepped(2, 1, 3), 2);
        assert_eq!(stepped(1, i32::MIN / 2, 3), 0);
        assert_eq!(stepped(1, i32::MAX / 2, 3), 2);
    }
}
