//! The filters: the views over the artists, the stations and the podcasts —
//! „alle", „zuletzt hinzugefügt", „offen". They stand as rows over the list
//! they belong to, or, with `[ui] filters_apart` and room enough, in a column
//! of their own before every other.
//!
//! Both are drawn from the same rows, and both choose the same thing: the
//! column only gives the rows another place. Where the window has no room for
//! it they are back over the list.

use super::*;
use crate::gui::app::{Opens, ShowRow};

/// How wide the column is until it is dragged.
const FILTERS_WIDTH: f32 = 196.0;

/// The widest it can be dragged, as a share of the row.
const FILTERS_MOST: f32 = 0.3;

/// The narrowest row the columns after it are left with: the names, the track
/// list and the queue side by side, whether the queue stands there or not — or
/// opening it would send the filters back over the list.
const LEFT_FOR_THE_REST: f32 = theme::NARROW_UNTIL + theme::QUEUE_WIDTH + 48.0;

/// One filter, and what it opens.
pub(super) struct FilterRow<T> {
    id: egui::Id,
    name: String,
    /// What is said at its end.
    figure: String,
    role: Role,
    state: RowState,
    pub(super) opens: T,
}

/// How a filter was clicked.
pub(super) enum Taken {
    Once,
    Twice,
}

/// The rows, one under another; the one clicked, if one was. `follow` keeps
/// the chosen one in sight.
pub(super) fn filter_rows<T>(ui: &mut Ui, rows: Vec<FilterRow<T>>, width: f32, follow: bool, m: Metrics, palette: &Palette) -> Option<(T, Taken)> {
    let mut taken = None;
    for row in rows {
        let chosen = row.state.selected;
        let response = name_row(ui, row.id, width, &row.name, &row.figure, row.role, row.state, m, palette);
        keep_visible(ui, response.rect, m, follow && chosen);
        if response.double_clicked() {
            taken = Some((row.opens, Taken::Twice));
        } else if response.clicked() {
            taken = Some((row.opens, Taken::Once));
        }
    }
    taken
}

/// A view's state: chosen, with the arrow and in the second tone, as it is no
/// name and nothing that plays; on the darker plate while the keyboard is
/// there.
fn view(chosen: bool, here: bool) -> RowState {
    RowState { selected: chosen, focused: chosen && here, arrow: chosen, muted: true, ..RowState::default() }
}

/// The rows over the artists' names, each with its place in the first
/// column: what the library is as a whole and by when, and the genres, whose
/// row opens the column of them. No figures beside them: one would count
/// tracks, the next artists, and side by side they read alike.
pub(super) fn music_filters(app: &GuiApp) -> Vec<FilterRow<usize>> {
    let here = app.focused(Column::Artists) && !app.untouched && app.name_beside().is_none();
    let mut rows = Vec::new();
    for (index, pinned) in PINNED.iter().enumerate().filter(|(index, _)| app.drawn(Column::Artists, *index)) {
        let (id, name) = match pinned {
            ArtistRow::All => ("artist-all", tr!("alle")),
            ArtistRow::Recent => ("artist-recent", tr!("zuletzt hinzugefügt")),
            ArtistRow::Heard => ("artist-heard", tr!("zuletzt gehört")),
            ArtistRow::Unheard => ("artist-unheard", tr!("lange nicht gehört")),
            ArtistRow::Compilations => ("artist-compilations", tr!("kompilationen")),
            ArtistRow::Genres => ("artist-genres", tr!("genres")),
            ArtistRow::Named(_) => continue,
        };
        rows.push(FilterRow {
            id: egui::Id::unique(id),
            name: name.to_string(),
            figure: String::new(),
            role: Role::Figures,
            state: view(app.artist_index == index, here),
            opens: index,
        });
    }
    rows
}

/// The rows over the podcasts: the newest, what is begun or new, what is
/// fetched and what it takes on the disk, what is kept.
pub(super) fn podcast_filters(app: &GuiApp) -> Vec<FilterRow<ShowRow>> {
    let panel = &app.podcasts;
    let searching = app.podcasts_found().is_some();
    let here = panel.focus == 0 && !panel.untouched && app.podcast_beside().is_none();
    let some = |count: usize| if count > 0 { count.to_string() } else { String::new() };
    app.podcast_views()
        .into_iter()
        .filter_map(|opens| {
            let (id, name, chosen, figure) = match &opens {
                ShowRow::All => {
                    let new = panel.new_total();
                    let all = panel.chosen.is_none() && !panel.only_fetched && !panel.only_starred && !panel.only_open;
                    ("podcast-newest", tr!("neueste"), all, if new > 0 { tr!("{} neu", new) } else { String::new() })
                }
                ShowRow::Open => ("podcast-open", tr!("offen"), panel.only_open, some(panel.open_count())),
                ShowRow::Fetched => ("podcast-fetched", tr!("heruntergeladen"), panel.only_fetched, fetched_size(app)),
                ShowRow::Starred => ("podcast-starred", tr!("gemerkt|folge"), panel.only_starred, some(panel.kept.starred.len())),
                ShowRow::Podcast(_) => return None,
            };
            let state = view(chosen && !searching, here);
            Some(FilterRow { id: egui::Id::unique(id), name: name.to_string(), figure, role: Role::Label, state, opens })
        })
        .collect()
}

/// What the episodes fetched take on the disk, and what of it is archived and
/// so not in the list.
fn fetched_size(app: &GuiApp) -> String {
    let size = crate::podcast::cache_size();
    let mb = |bytes: u64| format!("{:.1}", bytes as f64 / 1_000_000.0);
    let (_, hidden) = app.podcasts.fetched_hidden(app.config.ui.podcast_show_archived);
    match (size, hidden) {
        (0, _) => String::new(),
        (size, 0) => format!("{} mb", mb(size)),
        (size, hidden) if hidden >= size => tr!("{} mb archiviert", mb(size)),
        (size, hidden) => tr!("{} mb · {} archiviert", size.div_ceil(1_000_000), hidden.div_ceil(1_000_000)),
    }
}

/// The rows over the stations, for the column: those the stations' own column
/// has too, and „alle" before them, the way back out of a list. The arrow
/// stands at the list open, however far into it one has gone.
fn radio_filters(app: &GuiApp) -> Vec<FilterRow<Opens>> {
    let Some(radio) = app.radio.as_ref() else { return Vec::new() };
    let free = app.query().is_none() && radio.similar.is_none();
    let first = radio.list.as_ref().map(crate::radio::lists::List::first);
    let cursor = app.radio_door().filter(|_| radio.list.is_none() && app.stations_in_hand() && !radio.resting);
    app.radio_filters()
        .into_iter()
        .enumerate()
        .map(|(at, door)| {
            let open = match &door.opens {
                Opens::All => free && first.is_none(),
                Opens::List(list) => free && first.as_ref() == Some(list),
                Opens::Songs => false,
            };
            let here = cursor == Some(at);
            let state = RowState {
                selected: open || here,
                focused: here,
                arrow: open || (door.opens == Opens::Songs && app.radio_songs_open),
                muted: true,
                ..RowState::default()
            };
            FilterRow {
                id: egui::Id::unique(("radio-filter", format!("{:?}", door.opens))),
                figure: door.count.map(text::count).unwrap_or_default(),
                name: door.name,
                role: Role::Figures,
                state,
                opens: door.opens,
            }
        })
        .collect()
}

/// How wide the filters' column is in a row of `room`, where they have one:
/// asked for, something to show in it, and room enough beside it.
pub(super) fn filters_width(app: &GuiApp, room: f32, gap: f32) -> Option<f32> {
    if !app.config.ui.filters_apart || app.all_off() {
        return None;
    }
    let some = if app.showing_radio() {
        app.radio.as_ref().is_some_and(|radio| !radio.kept.is_empty()) && app.radio_filters().iter().any(|door| door.opens != Opens::All)
    } else if app.showing_podcasts() {
        !app.podcast_views().is_empty()
    } else {
        (0..PINNED.len()).any(|index| app.drawn(Column::Artists, index))
    };
    width_in(room, app.config.ui.filters_share, gap).filter(|_| some)
}

/// The column's width in a row of `room`, dragged to `share` of it or its
/// own; none where the columns after it would be left too little.
fn width_in(room: f32, share: Option<f32>, gap: f32) -> Option<f32> {
    let most = (room * FILTERS_MOST).max(theme::MIN_NAME_COLUMN);
    let width = share.map_or(FILTERS_WIDTH, |share| share * room).clamp(theme::MIN_NAME_COLUMN, most);
    (room - width - gap >= LEFT_FOR_THE_REST).then_some(width)
}

/// The column, for whichever of the three views is shown.
pub(super) fn filters_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    still_heading(ui, tr!("filter"), "", m, palette);
    ui.add_space(HEAD_AIR);
    if app.showing_radio() {
        let follow = app.radio_follow;
        let rows = radio_filters(app);
        let taken = scrolled_for(ui, "filters-radio", palette, |ui| filter_rows(ui, rows, width, follow, m, palette));
        if let Some((opens, _)) = taken {
            let_the_search_go(app);
            app.open_radio_filter(opens);
        }
    } else if app.showing_podcasts() {
        let rows = podcast_filters(app);
        let taken = scrolled_for(ui, "filters-podcasts", palette, |ui| filter_rows(ui, rows, width, false, m, palette));
        if let Some((row, _)) = taken {
            let_the_search_go(app);
            app.podcasts.focus = 0;
            app.podcasts.untouched = false;
            app.choose_podcast_row(row);
        }
    } else {
        let follow = app.scroll_to == Some(Column::Artists) || app.reveal_all;
        let rows = music_filters(app);
        let taken = scrolled_for(ui, "filters-music", palette, |ui| filter_rows(ui, rows, width, follow, m, palette));
        match taken {
            Some((index, Taken::Once)) => artist_row_clicked(app, index),
            Some((index, Taken::Twice)) => artist_row_opened(app, index),
            None => {}
        }
    }
}

/// [`scrolled`], giving back what its body does.
fn scrolled_for<T>(ui: &mut Ui, id: &str, palette: &Palette, body: impl FnOnce(&mut Ui) -> Option<T>) -> Option<T> {
    let mut out = None;
    scrolled(ui, id, palette, |ui| out = body(ui));
    out
}

/// A view chosen while something is searched for: the stations and the
/// podcasts show either what was found or the view.
fn let_the_search_go(app: &mut GuiApp) {
    if let Err(e) = app.close_filter() {
        app.set_status(format!("{e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAP: f32 = 34.0;

    #[test]
    fn a_wide_row_has_room_for_the_filters_and_a_narrow_one_none() {
        assert_eq!(width_in(1660.0, None, GAP), Some(FILTERS_WIDTH));
        assert_eq!(width_in(FILTERS_WIDTH + GAP + LEFT_FOR_THE_REST, None, GAP), Some(FILTERS_WIDTH));
        assert_eq!(width_in(FILTERS_WIDTH + GAP + LEFT_FOR_THE_REST - 1.0, None, GAP), None);
        assert_eq!(width_in(700.0, None, GAP), None);
    }

    #[test]
    fn a_drag_keeps_the_filters_within_their_bounds() {
        assert_eq!(width_in(2000.0, Some(0.2), GAP), Some(400.0));
        assert_eq!(width_in(2000.0, Some(0.9), GAP), Some(2000.0 * FILTERS_MOST));
        assert_eq!(width_in(2000.0, Some(0.0), GAP), Some(theme::MIN_NAME_COLUMN));
    }

    #[test]
    fn only_the_view_the_keyboard_is_on_wears_the_darker_plate() {
        let (chosen, elsewhere, other) = (view(true, true), view(true, false), view(false, true));
        assert!(chosen.selected && chosen.focused && chosen.arrow);
        assert!(elsewhere.selected && elsewhere.arrow && !elsewhere.focused);
        assert!(!other.selected && !other.focused && !other.arrow);
    }
}
