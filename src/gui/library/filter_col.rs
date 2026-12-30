//! The filters: the views over the artists, the stations and the podcasts —
//! „alle", „zuletzt hinzugefügt", „offen". They stand as rows over the list
//! they belong to, or, with `[ui] filters_apart` and room enough, in a column
//! of their own before every other.
//!
//! Both are drawn from the same rows, and both choose the same thing: the
//! column only gives the rows another place. Where the window has no room for
//! it they are back over the list. There they stand under the column's head,
//! or, with `[ui] filters_over_head`, over it: then they scroll away, and the
//! head stays at the top. Under them the column has more, and is
//! called „navigation": the other columns that can be opened in the view.

use super::*;
use crate::gui::app::{Beside, NavRow, Opens, ShowRow};
use crate::gui::Fourth;

/// What the row „alle künstler:innen" opens: not a row of the first column of
/// its own, but „alle" with the names beside it.
pub(super) const ALL_THE_NAMES: usize = usize::MAX;

/// How wide the column is until it is dragged.
const FILTERS_WIDTH: f32 = 196.0;

/// The widest it can be dragged, as a share of the row.
const FILTERS_MOST: f32 = 0.3;

/// The narrowest row the columns after it are left with: the names, the track
/// list and the queue side by side, whether the queue stands there or not — or
/// opening it would send the filters back over the list.
const LEFT_FOR_THE_REST: f32 = theme::NARROW_UNTIL + theme::QUEUE_WIDTH + 48.0;

/// The air over and under the filters where they stand over the head of their
/// list (`[ui] filters_over_head`).
///
/// Over them as much as brings the small letters of the first level with those
/// of the heads beside it, at their tops: the heads are set smaller, and on one
/// line with them the larger type stood higher. Taken off the face, so it holds
/// in every one and at every size, and with both set on the pixels they are
/// drawn on, from the list's `top` down.
///
/// Under them twice what stands between two blocks and a line of the small
/// type, so the head goes with the rows under it.
pub(super) fn over_head_air(ui: &Ui, top: f32, m: Metrics) -> (f32, f32) {
    let pixels = ui.ctx().pixels_per_point();
    let to_pixel = |at: f32| (at * pixels).round() / pixels;
    let x_top = |role| {
        let line = text::row_line(ui, m.row, role);
        let probe = text::line(ui, "x", role, Color32::WHITE);
        let set = text::on_line(&probe, top, line);
        to_pixel(set) - set + top + line - text::x_rise(ui, role)
    };
    let over = to_pixel(x_top(Role::Label) - x_top(Role::Content));
    let small = text::line(ui, "x", Role::Label, Color32::WHITE).size().y;
    (over.max(0.0), BLOCK_AIR * 2.0 + small.round())
}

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
/// the one the keyboard is on in sight, or else the chosen one.
pub(super) fn filter_rows<T>(ui: &mut Ui, rows: Vec<FilterRow<T>>, width: f32, follow: bool, m: Metrics, palette: &Palette) -> Option<(T, Taken)> {
    let mut taken = None;
    let marked = rows.iter().any(|row| row.state.focused);
    for row in rows {
        let chosen = if marked { row.state.focused } else { row.state.selected };
        let response = name_row(ui, row.id, width, &row.name, &row.figure, figure_role(&row.figure, row.role), row.state, m, palette);
        keep_visible(ui, response.rect, m, follow && chosen);
        if response.double_clicked() {
            taken = Some((row.opens, Taken::Twice));
        } else if response.clicked() {
            taken = Some((row.opens, Taken::Once));
        }
    }
    taken
}

/// A filter's figure: a bare count small in the figures' cut, as a column's
/// head sets its count; words beside it small in the labels' face.
pub(super) fn figure_role(figure: &str, role: Role) -> Role {
    if !figure.is_empty() && figure.chars().all(|c| c.is_ascii_digit()) {
        Role::FiguresLabel
    } else {
        role
    }
}

/// A view's state: chosen, with the arrow and in the second tone, as it is no
/// name and nothing that plays; on the darker plate while the keyboard is
/// there.
fn view(chosen: bool, here: bool) -> RowState {
    marked(chosen, chosen && here)
}

/// A row's state in a column of their own, where the keyboard's mark moves over
/// them and sets none: the one set has the arrow, the one marked the darker
/// plate, and one that is both has both.
fn marked(set: bool, here: bool) -> RowState {
    RowState { selected: set || here, focused: here, arrow: set, muted: true, counted: true, ..RowState::default() }
}

/// The row the keyboard is on in the column, once a hand was put anywhere.
fn nav_mark(app: &GuiApp) -> Option<NavRow> {
    let untouched = if app.showing_podcasts() { app.podcasts.untouched } else { !app.showing_radio() && app.untouched };
    app.nav_row().filter(|_| !untouched)
}

/// The rows over the artists' names, each with its place in the first
/// column: what the library is as a whole and by when, and the genres, whose
/// row opens the column of them. Over the list no figures beside them: the
/// names there are counted already. In a column of their own each that stands
/// for a whole says how many it holds — the records, the names, the
/// compilations, the genres; the ones by when are a window on the library and
/// have none.
pub(super) fn music_filters(app: &GuiApp) -> Vec<FilterRow<usize>> {
    let here = app.focused(Column::Artists) && !app.untouched;
    let apart = app.filters_at.is_some();
    let mark = nav_mark(app).filter(|_| apart);
    let state = |set: bool, row: NavRow| if apart { marked(set, mark.as_ref() == Some(&row)) } else { view(set, here) };
    let figure = |count: usize| if apart && count > 0 { text::count(count as u64) } else { String::new() };
    let mut rows = Vec::new();
    for (index, pinned) in PINNED.iter().enumerate().filter(|(index, _)| app.drawn(Column::Artists, *index)) {
        let (id, name) = match pinned {
            ArtistRow::All if apart => {
                let chosen = app.artist_index == index;
                let names = app.all_the_names_chosen();
                rows.push(FilterRow {
                    id: egui::Id::unique("artist-all-names"),
                    name: tr!("alle künstler:innen").to_string(),
                    figure: figure(app.artists.len()),
                    role: Role::Label,
                    state: state((chosen && names) || matches!(ArtistRow::at(app.artist_index), ArtistRow::Named(_)), NavRow::AllTheNames),
                    opens: ALL_THE_NAMES,
                });
                rows.push(FilterRow {
                    id: egui::Id::unique("artist-all"),
                    name: tr!("alle alben").to_string(),
                    figure: if app.showing_ipod() { String::new() } else { figure(app.matching_albums) },
                    role: Role::Label,
                    state: state(chosen && !names, NavRow::Music(index)),
                    opens: index,
                });
                continue;
            }
            ArtistRow::All => ("artist-all", tr!("alle alben")),
            ArtistRow::Recent => ("artist-recent", tr!("zuletzt hinzugefügt")),
            ArtistRow::Heard => ("artist-heard", tr!("zuletzt gehört")),
            ArtistRow::Unheard => ("artist-unheard", tr!("lange nicht gehört")),
            ArtistRow::Compilations => ("artist-compilations", tr!("kompilationen")),
            ArtistRow::Genres => ("artist-genres", tr!("genres")),
            ArtistRow::Named(_) => continue,
        };
        let count = match pinned {
            ArtistRow::Compilations => app.compilations.len(),
            ArtistRow::Genres => app.genres.len(),
            _ => 0,
        };
        rows.push(FilterRow {
            id: egui::Id::unique(id),
            name: name.to_string(),
            figure: figure(count),
            role: Role::Label,
            state: state(app.artist_index == index, NavRow::Music(index)),
            opens: index,
        });
    }
    rows
}

/// The rows under the filters, in blocks with air between: what can stand at
/// the row's other end in this view, the lists and the queue, then the side.
/// They are switches rather than filters. Each has its arrow while its column
/// stands there, beside the one of the filter chosen, and what the filter
/// shows stays where it is. At their end the lists have how many there are;
/// the keys that open them too are not said here, where the figures stand.
fn column_rows(app: &GuiApp) -> Vec<Vec<FilterRow<Beside>>> {
    let mark = nav_mark(app);
    let row = |of: Beside| FilterRow {
        id: egui::Id::unique(("column-row", of.name())),
        name: of.name().to_string(),
        figure: if of == Beside::Side(Fourth::Lists) && !app.lists.is_empty() { text::count(app.lists.len() as u64) } else { String::new() },
        role: Role::Label,
        state: RowState { arrow: app.stands_beside(of), ..marked(false, mark == Some(NavRow::Column(of))) },
        opens: of,
    };
    app.columns_to_open().into_iter().map(|block| block.into_iter().map(row).collect()).collect()
}

/// Those rows drawn; the one to switch, if one was clicked. The second click of
/// a double one would only undo the first.
fn column_rows_drawn(ui: &mut Ui, blocks: Vec<Vec<FilterRow<Beside>>>, width: f32, follow: bool, m: Metrics, palette: &Palette) -> Option<Beside> {
    let mut switched = None;
    for block in blocks {
        ui.add_space(LISTS_GAP);
        if let Some((of, Taken::Once)) = filter_rows(ui, block, width, follow, m, palette) {
            switched = Some(of);
        }
    }
    switched
}

/// The rows over the podcasts: the newest, what is begun or new, what is
/// fetched and what it takes on the disk, what is kept.
pub(super) fn podcast_filters(app: &GuiApp) -> Vec<FilterRow<ShowRow>> {
    let panel = &app.podcasts;
    let searching = app.podcasts_found().is_some();
    let apart = app.filters_at.is_some();
    let mark = nav_mark(app).filter(|_| apart);
    let here = panel.focus == 0 && !panel.untouched;
    let some = |count: usize| if count > 0 { count.to_string() } else { String::new() };
    let shows = apart && app.on_all_shows();
    let views = if apart { app.podcast_column_views() } else { app.podcast_views() };
    views
        .into_iter()
        .filter_map(|opens| {
            let (id, name, chosen, figure) = match &opens {
                ShowRow::All => {
                    let new = panel.new_total();
                    let all = panel.chosen.is_none() && !panel.only_fetched && !panel.only_starred && !panel.only_open && !shows;
                    ("podcast-newest", tr!("neueste"), all, if new > 0 { tr!("{} neu", new) } else { String::new() })
                }
                ShowRow::Shows => ("podcast-shows", tr!("alle abos"), shows, some(panel.kept.show.len())),
                ShowRow::Open => ("podcast-open", tr!("offen"), panel.only_open, some(panel.open_count())),
                ShowRow::Fetched => ("podcast-fetched", tr!("heruntergeladen"), panel.only_fetched, fetched_size(app)),
                ShowRow::Starred => ("podcast-starred", tr!("gemerkt|folge"), panel.only_starred, some(panel.kept.starred.len())),
                ShowRow::Podcast(_) => return None,
            };
            let set = chosen && !searching;
            let mut state = if apart { marked(set, mark == Some(NavRow::Podcasts(opens.clone()))) } else { view(set, here) };
            state.signals = matches!(opens, ShowRow::All);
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
    let songs = app.songs_in_place();
    let mark = nav_mark(app);
    app.radio_filters()
        .into_iter()
        .map(|door| {
            let open = match &door.opens {
                Opens::All => free && first.is_none() && !songs,
                Opens::List(list) => free && first.as_ref() == Some(list),
                Opens::Songs => songs,
            };
            let here = mark == Some(NavRow::Radio(door.opens.clone()));
            let state = RowState { arrow: open || (door.opens == Opens::Songs && app.radio_songs_open), ..marked(open, here) };
            FilterRow {
                id: egui::Id::unique(("radio-filter", format!("{:?}", door.opens))),
                figure: door.count.map(text::count).unwrap_or_default(),
                name: door.name,
                role: Role::Label,
                state,
                opens: door.opens,
            }
        })
        .collect()
}

/// How wide the filters' column is in a row of `room`, where they have one:
/// asked for, and room enough beside it.
pub(super) fn filters_width(app: &GuiApp, room: f32, gap: f32) -> Option<f32> {
    if !app.config.ui.filters_apart || app.all_off() {
        return None;
    }
    let some = !app.showing_radio() || app.radio.as_ref().is_some_and(|radio| !radio.kept.is_empty());
    width_in(room, app.config.ui.filters_share, gap).filter(|_| some)
}

/// The column's width in a row of `room` with `after` columns right of it, as
/// far as each has slid in: dragged, as before; else one even share of the row
/// among all of them, so it grows and shrinks with the window as they do.
pub(super) fn filters_width_beside(app: &GuiApp, room: f32, gap: f32, after: f32) -> f32 {
    match app.config.ui.filters_share {
        Some(_) => width_in(room, app.config.ui.filters_share, gap).unwrap_or(FILTERS_WIDTH),
        None => even_share(room, gap, after),
    }
}

/// One of `after + 1` columns as wide as each other, with a gap between each.
fn even_share(room: f32, gap: f32, after: f32) -> f32 {
    ((room - gap * after) / (after + 1.0)).max(theme::MIN_NAME_COLUMN)
}

/// The column's width in a row of `room`, dragged to `share` of it or its
/// own; none where the columns after it would be left too little.
fn width_in(room: f32, share: Option<f32>, gap: f32) -> Option<f32> {
    let most = (room * FILTERS_MOST).max(theme::MIN_NAME_COLUMN);
    let width = share.map_or(FILTERS_WIDTH, |share| share * room).clamp(theme::MIN_NAME_COLUMN, most);
    (room - width - gap >= LEFT_FOR_THE_REST).then_some(width)
}

/// The column, for whichever of the three views is shown: its filters, and
/// the columns it can open.
pub(super) fn filters_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    still_heading(ui, tr!("navigation"), "", m, palette);
    ui.add_space(HEAD_AIR);
    let columns = column_rows(app);
    let mut switched = None;
    let moved = std::mem::take(&mut app.nav_follow);
    let on_a_column = moved && matches!(app.nav_row(), Some(NavRow::Column(_)));
    if app.showing_radio() {
        let follow = (moved || app.radio_follow) && !on_a_column;
        let rows = radio_filters(app);
        let taken = scrolled_for(ui, "filters-radio", palette, |ui| {
            let taken = filter_rows(ui, rows, width, follow, m, palette);
            switched = column_rows_drawn(ui, columns, width, on_a_column, m, palette);
            taken
        });
        if let Some((opens, _)) = taken {
            let_the_search_go(app);
            app.open_radio_filter(opens);
            app.enter_the_navigation();
        }
    } else if app.showing_podcasts() {
        let rows = podcast_filters(app);
        let taken = scrolled_for(ui, "filters-podcasts", palette, |ui| {
            let taken = filter_rows(ui, rows, width, moved && !on_a_column, m, palette);
            switched = column_rows_drawn(ui, columns, width, on_a_column, m, palette);
            taken
        });
        if let Some((row, _)) = taken {
            let_the_search_go(app);
            app.podcasts.focus = 0;
            app.podcasts.untouched = false;
            app.choose_podcast_row(row);
            app.enter_the_navigation();
        }
    } else {
        let follow = (moved || app.scroll_to == Some(Column::Artists) || app.reveal_all) && !on_a_column;
        let rows = music_filters(app);
        let taken = scrolled_for(ui, "filters-music", palette, |ui| {
            let taken = filter_rows(ui, rows, width, follow, m, palette);
            switched = column_rows_drawn(ui, columns, width, on_a_column, m, palette);
            taken
        });
        match taken {
            Some((ALL_THE_NAMES, _)) => {
                if let Err(e) = app.open_all_the_names() {
                    app.set_status(format!("{e}"));
                }
            }
            Some((index, Taken::Once)) => artist_row_clicked(app, index),
            Some((index, Taken::Twice)) => artist_row_opened(app, index),
            None => {}
        }
    }
    if let Some(of) = switched {
        app.toggle_beside(of);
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
    fn undragged_the_filters_are_one_of_the_row_like_every_other() {
        let room = 1600.0;
        let each = even_share(room, GAP, 3.0);
        assert!((each * 4.0 + GAP * 3.0 - room).abs() < 0.01);
        assert!((even_share(room, GAP, 4.0) * 5.0 + GAP * 4.0 - room).abs() < 0.01);
        assert_eq!(even_share(200.0, GAP, 3.0), theme::MIN_NAME_COLUMN);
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
