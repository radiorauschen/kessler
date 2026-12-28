//! The genres: a column beside the names, there while „genres" is the row
//! chosen among those — first „alle", then every genre the tags name, a to z,
//! and the records of the one chosen in the columns after it.
//!
//! It takes its room off the row as the filters' column does, and everything
//! else is dealt out in what is left; in a narrow window it is one of the
//! columns that slide.

use super::*;

/// The widest the column can be dragged, as a share of the row.
const GENRES_MOST: f32 = 0.3;

/// The widest it stands until it is dragged, the same way: in a window only
/// just wide enough, the columns after it need the room more.
const GENRES_FIRST: f32 = 0.15;

/// How wide the column stands in a row of `room`, with its gap still to come:
/// dragged to `share` of it, or as wide as the names are at first. Where every
/// column is as wide as the next, `beside` says how many there are of them.
pub(super) fn genres_width(room: f32, share: Option<f32>, beside: Option<f32>, m: Metrics) -> f32 {
    if let Some(beside) = beside {
        return ((room - m.column_gap * beside) / (beside + 1.0)).max(0.0);
    }
    let most = (room * GENRES_MOST).max(theme::MIN_NAME_COLUMN);
    share.map_or(m.artists_width.min(room * GENRES_FIRST), |share| share * room).clamp(theme::MIN_NAME_COLUMN, most)
}

/// The genre the track playing is under, by its place among them.
fn playing_genre(app: &GuiApp) -> Option<usize> {
    let track = app.player.library_track()?;
    let record = (crate::db::sort_key(crate::db::grouping_artist(track)), crate::db::sort_key(&track.album));
    app.genres.iter().position(|genre| genre.records.contains(&record))
}

/// The column, `width` wide.
pub(super) fn genres_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) -> Rect {
    let focused = app.focused(Column::Genres);
    let selected = app.genre_index;
    let sounding = playing_genre(app);
    let follow = app.scroll_to == Some(Column::Genres) || app.reveal_all;
    let counts = app.config.ui.artist_counts;
    let mut clicked: Option<usize> = None;
    let mut opened: Option<usize> = None;
    let mut close = false;

    let taken = ui.allocate_ui(Vec2::new(width, ui.available_height()), |ui| {
        ui.vertical(|ui| {
            let trailing = match app.config.ui.artist_total {
                true => text::count(app.genres.len() as u64),
                false if counts => tr!("titel").to_string(),
                false => String::new(),
            };
            close = heading(ui, tr!("genres"), &trailing, None, Some(tr!("schliessen")), m, palette).clicked();
            ui.add_space(HEAD_AIR);
            scrolled(ui, "genres", palette, |ui| {
                let all = (egui::Id::unique("genre-all"), tr!("alle"), String::new());
                let genres = app.genres.iter().map(|genre| {
                    let figure = if counts { text::count(genre.track_count as u64) } else { String::new() };
                    (egui::Id::unique(("genre", &genre.name)), genre.name.as_str(), figure)
                });
                for (index, (id, name, figure)) in std::iter::once(all).chain(genres).enumerate() {
                    let state = RowState {
                        selected: selected == index,
                        focused: focused && selected == index,
                        playing: sounding.is_some_and(|at| at + 1 == index),
                        muted: index == 0,
                        ..Default::default()
                    };
                    let response = name_row(ui, id, width, name, &figure, Role::Figures, state, m, palette);
                    keep_visible(ui, response.rect, m, follow && state.selected);
                    if response.double_clicked() {
                        opened = Some(index);
                    } else if response.clicked() {
                        clicked = Some(index);
                    }
                }
            });
        });
    });

    let done = if close {
        app.close_the_genres()
    } else if let Some(index) = opened {
        let played = app
            .select(Column::Genres, index)
            .and_then(|()| app.select(Column::Tracks, 0))
            .and_then(|()| app.play_column());
        app.focus = Column::Genres;
        played
    } else if let Some(index) = clicked {
        let chosen = app.select(Column::Genres, index);
        if app.narrow {
            app.focus = app.after_the_names();
        }
        chosen
    } else {
        Ok(())
    };
    if let Err(e) = done {
        app.set_status(format!("{e}"));
    }
    taken.response.rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_keeps_the_genres_within_their_bounds() {
        let m = Metrics::for_size(1440.0, 900.0);
        assert_eq!(genres_width(2000.0, None, None, m), m.artists_width);
        assert_eq!(genres_width(1300.0, None, None, m), 1300.0 * GENRES_FIRST);
        assert_eq!(genres_width(1300.0, Some(0.2), None, m), 260.0);
        assert_eq!(genres_width(1300.0, Some(0.9), None, m), 1300.0 * GENRES_MOST);
        assert_eq!(genres_width(1300.0, Some(0.0), None, m), theme::MIN_NAME_COLUMN);
        assert_eq!(genres_width(300.0, None, None, m), theme::MIN_NAME_COLUMN);
    }

    #[test]
    fn where_all_are_even_the_genres_are_too() {
        let m = Metrics::for_size(1440.0, 900.0);
        for beside in [2.0, 3.0, 5.0] {
            let width = genres_width(1300.0, Some(0.1), Some(beside), m);
            let left = 1300.0 - width - m.column_gap;
            let each = (left - m.column_gap * (beside - 1.0)) / beside;
            assert!((width - each).abs() < 0.01, "{width} beside {each}");
        }
    }
}
