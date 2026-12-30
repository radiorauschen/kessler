//! The columns while the radio is open, in place of the library's: the stations
//! kept, or — while something is typed in the search field — what the directory
//! found; beside them what is known about the station, the programme with
//! what was heard, and the side. Everything the radio draws is
//! here; the library's columns know nothing of it beyond being stood in for.

use super::*;
use crate::gui::app::{Beside, Opens};
use crate::radio::lists::{Find, List};

/// The scrolling of the stations' column, kept for each list apart: a step
/// back finds the list where it was left.
fn stations_scroll(app: &GuiApp) -> String {
    if app.songs_in_place() {
        return "radio-songs-here".to_string();
    }
    match app.radio.as_ref().filter(|_| app.query().is_none()).and_then(|r| r.list.as_ref().filter(|_| r.similar.is_none())) {
        Some(list) => format!("radio-{list:?}"),
        None => "radio".to_string(),
    }
}

/// The radio in one column, the stations, the station and under them what
/// was heard: the narrow window's, which shows one column at a time.
pub(super) fn radio_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette) -> Rect {
    let width = m.artists_width;
    let taken = ui.allocate_ui(Vec2::new(width, ui.available_height()), |ui| {
        ui.vertical(|ui| {
            if !stations_head_inside(app) {
                stations_head(app, ui, m, palette);
            }
            without_a_bar(ui, &stations_scroll(app)).auto_shrink([false, false]).show(ui, |ui| {
                list_with_a_head(ui, |ui| {
                    station_rows(app, ui, m, palette, width);
                    station_brief(app, ui, m, palette, width);
                    heard_rows(app, ui, m, palette, width, true);
                });
            });
        });
    });
    let_go_elsewhere(app, ui, taken.response.rect);
    taken.response.rect
}

/// A click anywhere but in the stations' column lets go of the keyboard's row
/// there, as a click elsewhere does in the library, whose columns take the keys
/// when clicked: the playing station keeps its arrow.
fn let_go_elsewhere(app: &mut GuiApp, ui: &Ui, column: Rect) {
    let clicked_out = ui.input(|i| i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|at| !column.contains(at)));
    if clicked_out {
        if let Some(radio) = app.radio.as_mut() {
            radio.resting = true;
        }
    }
}

/// How far the column before the stations has slid in, from 0 to 1.
///
/// A land or genre chosen from the lands or genres beside the filters opens
/// its stations in a column beside them, and the column comes as the side
/// does; going back up to the list, or to another filter, closes it the same
/// way. A search typed, the similar stations asked for or the radio just come
/// back changes it at once.
fn list_before_slid(app: &GuiApp, ctx: &egui::Context) -> f32 {
    #[derive(Clone, Copy, PartialEq)]
    struct Stood {
        searched: bool,
        similar: bool,
    }
    let radio = app.radio.as_ref();
    let now = Stood { searched: app.query().is_some(), similar: radio.is_some_and(|r| r.similar.is_some()) };
    let pass = ctx.cumulative_pass_nr();
    let id = egui::Id::unique("radio-list-before-stood");
    let before: Option<(Stood, u64, bool)> = ctx.data(|d| d.get_temp(id));
    let snap = match before {
        Some((was, at, snap)) if at == pass => snap || was != now,
        Some((was, at, _)) => at + 1 < pass || was != now,
        None => true,
    };
    ctx.data_mut(|d| d.insert_temp(id, (now, pass, snap)));
    slide(ctx, egui::Id::unique("radio-list-before-open"), app.radio_list_before().is_some(), snap)
}

/// How many columns of the radio's row stand right of the filters, as far as
/// each has slid in: the stations, the station, the programme, and what of the
/// side is open. The same slides as [`radio_row`] asks for, with the same ends,
/// so asking first changes none of them.
pub(super) fn radio_columns_after(app: &GuiApp, ctx: &egui::Context) -> f32 {
    let many = app.all_sides();
    let side = app.beside_the_programme();
    let before = list_before_slid(app, ctx);
    if !many {
        return 3.0 + before + slide(ctx, egui::Id::unique("radio-side-open"), side.is_some(), false);
    }
    let songs = slide(ctx, egui::Id::unique("radio-songs-open"), app.radio_songs_open && many, false);
    let sides: f32 = crate::gui::Fourth::SIDES
        .into_iter()
        .filter(|side| !matches!(side, crate::gui::Fourth::Device))
        .map(|side| slide(ctx, egui::Id::unique(("radio-side-open", side.key())), app.side_is_open(side), false))
        .sum();
    3.0 + before + songs + sides
}

/// The radio across the window: the stations where the artists stand; what is
/// known about the station beside them; the programme and what was heard; and
/// whatever of the side is open — „informationen" about whom the station names,
/// the lyrics, the log — as the library's side comes and goes. The station and
/// the programme stand while the radio is open. The albums and the queue have
/// nothing to say about a station; they wait behind it as they were.
/// `reach`: how far down a column `n` this wide goes — into the foot's band
/// where nothing is written under it, as the library's columns go.
pub(super) fn radio_row(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, full_width: f32, reach: &dyn Fn(&Ui, usize, f32) -> f32) {
    ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique(STRIP_TO_PAGE)));
    let gap = m.column_gap;
    let min = crate::gui::theme::MIN_NAME_COLUMN;
    let many = app.all_sides();
    let side = app.beside_the_programme();
    let before_now = app.radio_list_before();
    let e = list_before_slid(app, ui.ctx());
    let before_last = egui::Id::unique("radio-list-before-last");
    if let Some(list) = &before_now {
        ui.data_mut(|d| d.insert_temp(before_last, list.clone()));
    }
    let before = before_now.clone().or_else(|| ui.data(|d| d.get_temp::<List>(before_last))).filter(|_| e > 0.0);
    let extra = usize::from(before_now.is_some() && before.is_some());
    let last_id = egui::Id::unique("radio-side-last");
    if let Some(side) = side {
        ui.data_mut(|d| d.insert_temp(last_id, side));
    }
    let open = slide(ui.ctx(), egui::Id::unique("radio-side-open"), side.is_some(), false);
    let songs_open = slide(ui.ctx(), egui::Id::unique("radio-songs-open"), app.radio_songs_open && many, false);
    let drawn = side.or_else(|| ui.data(|d| d.get_temp::<Beside>(last_id))).filter(|_| open > 0.0);
    let even = |columns| crate::gui::theme::even_columns(columns, full_width, gap);
    let even_with = |columns: usize| even(columns) + (even(columns + 1) - even(columns)) * e;
    let stations = app
        .config
        .ui
        .radio_stations_share
        .map_or_else(|| even_with(3) + (even_with(4) - even_with(3)) * open, |share| share * full_width)
        .clamp(min, ((full_width - gap * (3.0 + e) - min * 3.0) / (1.0 + e)).max(min));
    let rest = (full_width - (stations + gap) * (1.0 + e)).max(160.0);
    let side_full = app
        .config
        .ui
        .radio_side_share
        .map_or_else(|| even(4), |share| share * rest)
        .clamp(min.min(rest / 3.0), (rest - (min + gap) * 2.0).max(rest / 3.0));
    let pair = (rest - (gap + side_full) * (open + songs_open)).max(160.0);
    let inner = (pair - gap).max(160.0);
    let page_share = app.config.ui.radio_page_share.unwrap_or(0.5);
    let page = (inner * page_share).clamp(min.min(inner / 2.0), (inner - min).max(inner / 2.0));
    let heard_width = (inner - page).max(80.0);
    let mut sides: Vec<(Beside, f32, f32)> = match drawn {
        Some(side) if !many => vec![(side, open, side_full)],
        _ => Vec::new(),
    };
    let mut songs_full = side_full;
    let (stations, page, heard_width) = if many {
        let slid: Vec<(crate::gui::Fourth, f32)> = crate::gui::Fourth::SIDES
            .into_iter()
            .filter(|side| !matches!(side, crate::gui::Fourth::Device))
            .map(|side| {
                let shown = app.side_is_open(side);
                (side, slide(ui.ctx(), egui::Id::unique(("radio-side-open", side.key())), shown, false))
            })
            .filter(|(_, t)| *t > 0.0)
            .collect();
        let count: f32 = slid.iter().map(|(_, t)| t).sum::<f32>() + songs_open + e;
        let unit = ((full_width - gap * (2.0 + count)) / (3.0 + count)).max(80.0);
        sides = slid.into_iter().map(|(side, t)| (Beside::Side(side), t, unit)).collect();
        songs_full = unit;
        (unit, unit, unit)
    } else {
        (stations, page, heard_width)
    };
    let (stations, page, heard_width, songs_full) = {
        let mut target = vec![stations, page, heard_width, songs_full];
        target.extend(sides.iter().map(|(_, _, w)| *w));
        let w = super::eased_widths(ui.ctx(), "radio", target);
        for (side, width) in sides.iter_mut().zip(&w[4..]) {
            side.2 = *width;
        }
        (w[0], w[1], w[2], w[3])
    };
    let mut taken: Vec<Rect> = Vec::new();
    let column = |ui: &mut Ui, n: usize, width: f32, body: &mut dyn FnMut(&mut Ui) -> Rect| -> Rect {
        let height = reach(ui, n, width);
        ui.allocate_ui_with_layout(Vec2::new(width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(width);
            ui.set_height(height);
            body(ui)
        })
        .inner
    };
    ui.horizontal_top(|ui| {
        let sliding_part = |ui: &mut Ui, n: usize, body: &mut dyn FnMut(&mut Ui)| -> Rect {
            let width = stations * e;
            let height = reach(ui, n, width);
            let (slot, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
            if width > 0.5 {
                let whole = Rect::from_min_size(slot.min, Vec2::new(stations, slot.height()));
                let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(whole).layout(egui::Layout::top_down(egui::Align::Min)));
                inside.set_clip_rect(slot.intersect(ui.clip_rect()));
                inside.set_width(stations);
                inside.set_height(height);
                body(&mut inside);
                paint_side_fade(ui, slot, 1.0 - e, palette);
            }
            slot
        };
        match (&before, before_now.is_some()) {
            (Some(list), true) => {
                taken.push(column(ui, 90, stations, &mut |ui| list_before_column(app, ui, m, palette, stations, list)));
                ui.add_space(gap * e);
                if e >= 1.0 {
                    taken.push(column(ui, 0, stations, &mut |ui| stations_column(app, ui, m, palette, stations)));
                } else {
                    taken.push(sliding_part(ui, 0, &mut |ui| {
                        stations_column(app, ui, m, palette, stations);
                    }));
                }
            }
            (Some(_), false) => {
                taken.push(column(ui, 0, stations, &mut |ui| stations_column(app, ui, m, palette, stations)));
                ui.add_space(gap * e);
                sliding_part(ui, 90, &mut |_| {});
            }
            (None, _) => taken.push(column(ui, 0, stations, &mut |ui| stations_column(app, ui, m, palette, stations))),
        }
        ui.add_space(gap);
        let station = column(ui, 1, page, &mut |ui| {
            ui.allocate_ui(Vec2::new(page, ui.available_height()), |ui| station_page(app, ui, m, palette, page)).response.rect
        });
        taken.push(station);
        ui.add_space(gap);
        let heard_rect = column(ui, 2, heard_width, &mut |ui| {
            ui.allocate_ui(Vec2::new(heard_width, ui.available_height()), |ui| {
                ui.vertical(|ui| {
                    programme_head(app, ui, m, palette);
                    without_a_bar(ui, "radio-heard").auto_shrink([false, false]).show(ui, |ui| {
                        heard_rows(app, ui, m, palette, heard_width, false);
                    });
                });
            })
            .response
            .rect
        });
        taken.push(heard_rect);
        if songs_open > 0.0 {
            let songs_width = songs_full * songs_open;
            ui.add_space(gap * songs_open);
            let height = reach(ui, 3, songs_width);
            let (slot, _) = ui.allocate_exact_size(Vec2::new(songs_width, height), Sense::hover());
            let whole = Rect::from_min_size(slot.min, Vec2::new(songs_full, slot.height()));
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(whole));
            inside.set_clip_rect(slot.intersect(ui.clip_rect()));
            songs_column(app, &mut inside, m, palette, songs_full);
            if songs_open < 1.0 {
                paint_side_fade(ui, slot, 1.0 - songs_open, palette);
            } else {
                taken.push(slot);
            }
        }
        for (k, (side, open, side_full)) in sides.into_iter().enumerate() {
            let side_width = side_full * open;
            ui.add_space(gap * open);
            let height = reach(ui, 4 + k, side_width);
            let (slot, _) = ui.allocate_exact_size(Vec2::new(side_width, height), Sense::hover());
            let whole = Rect::from_min_size(slot.min, Vec2::new(side_full, slot.height()));
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(whole));
            inside.set_clip_rect(slot.intersect(ui.clip_rect()));
            beside_column(app, &mut inside, m, palette, side_full, side);
            if open < 1.0 {
                paint_side_fade(ui, slot, 1.0 - open, palette);
            } else {
                taken.push(slot);
            }
        }
    });

    if let Some(stations_at) = taken.get(extra).copied().filter(|_| extra > 0) {
        if ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|at| stations_at.contains(at))) {
            app.radio_on_the_list = false;
        }
    }
    let taken = &taken[extra..];
    let mut settled = false;
    let handles = if many { 0 } else { taken.len().saturating_sub(1) };
    for index in 0..handles {
        let (left, right) = (taken[index], taken[index + 1]);
        let Some(handle) = divider(ui, 100 + index, left, right, palette) else { continue };
        match handle {
            Handle::Reset => {
                app.config.ui.radio_stations_share = None;
                app.config.ui.radio_side_share = None;
                app.config.ui.radio_page_share = None;
                settled = true;
            }
            Handle::Width(width, done) => {
                settled |= done;
                if index == 0 {
                    app.config.ui.radio_stations_share = Some(width.max(min) / full_width);
                } else if index == 1 {
                    app.config.ui.radio_page_share = Some(width.clamp(min, (inner - min).max(min)) / inner.max(1.0));
                } else if index == 2 {
                    let after = (taken.len() - 3).max(1) as f32;
                    let both = (left.left() - taken[1].left() + width).clamp(min * 2.0 + gap, (rest - (gap + min) * after).max(min * 2.0 + gap));
                    app.config.ui.radio_side_share = Some(((rest - both - gap * after) / after) / rest.max(1.0));
                }
            }
        }
    }
    if settled {
        app.save_config();
    }
}

/// The programme's head: „programm" when the station publishes one, „gerade
/// gehört" else — what was heard then has a head of its own under it.
fn programme_head(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette) {
    let head = if app.programme_shown().is_some() { tr!("programm") } else { tr!("gerade gehört") };
    still_heading(ui, head, "", m, palette);
    ui.add_space(HEAD_AIR);
}

/// What stands beside the programme, whatever it is.
fn beside_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, what: Beside) {
    if app.choosing(what) {
        side_choice_column(app, ui, m, palette, width, what);
        return;
    }
    match what {
        Beside::Songs => songs_column(app, ui, m, palette, width),
        Beside::Side(side) => side_column(app, ui, m, palette, width, side),
    }
}

/// The side's column, whatever it holds.
fn side_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, side: crate::gui::Fourth) {
    match side {
        crate::gui::Fourth::Artist if app.shown_artist().is_none() => {
            nobody_named(app, ui, m, palette, width)
        }
        side => {
            side_column_of(app, ui, m, palette, width, side, &format!("radio-side-{}", side.key()));
        }
    }
}

/// Where the radio's strip stands in the narrow window, kept between frames.
const RADIO_STRIP_AT: &str = "radio-strip-at";

/// That a station was just clicked, for the narrow window's strip to go on
/// to its page.
const STRIP_TO_PAGE: &str = "radio-strip-to-page";

/// The narrow window's strips of the radio and the podcasts gone to their last
/// column, the side.
pub fn strips_to_their_side(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::unique(RADIO_STRIP_AT), 3usize);
        d.insert_temp(egui::Id::unique(STRIP_AT), 3usize);
    });
}

/// Which column of the radio's strip the keyboard is in.
fn strip_in_hand(app: &GuiApp) -> usize {
    match app.page_in_hand() {
        Some(crate::gui::app::STATION_PAGE) => return 1,
        Some(_) => return 3,
        None => {}
    }
    match app.radio_heard_keys {
        None => 0,
        Some(at) if at >= app.aired.len() && app.radio_songs_open => 3,
        Some(_) => 2,
    }
}

/// The radio in the narrow window, which shows one column at a time, the
/// way the library's are: the stations, the station, the programme,
/// and the side while it is open, one strip slid along, with the neighbours
/// named at the foot.
pub(super) fn radio_strip(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, room: f32, height: f32) {
    let gap = crate::gui::theme::SLIDE_GAP;
    let side = app.beside_the_programme();
    let programme = if app.programme_shown().is_some() { tr!("programm") } else { tr!("gerade gehört") };
    let mut names: Vec<&'static str> = vec![tr!("stationen"), tr!("sender"), programme];
    if let Some(side) = side {
        names.push(side.name());
    }
    let count = names.len();
    let at_id = egui::Id::unique(RADIO_STRIP_AT);
    let side_id = egui::Id::unique("radio-strip-side");
    let was_side: Option<Option<Beside>> = ui.data(|d| d.get_temp(side_id));
    let mut index: usize = ui.data(|d| d.get_temp(at_id)).unwrap_or(0);
    let hand_id = egui::Id::unique("radio-strip-hand");
    let was_hand: Option<usize> = ui.data(|d| d.get_temp(hand_id));
    if side.is_some() && was_side.is_some_and(|was| was != side) {
        index = count - 1;
        if matches!(side, Some(Beside::Side(_))) {
            app.enter_the_side(false);
        }
    } else if was_hand.is_some_and(|was| was != strip_in_hand(app)) {
        index = strip_in_hand(app);
    }
    if ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique(STRIP_TO_PAGE))).unwrap_or(false) {
        index = 1;
    }
    let index = index.min(count - 1);
    let hand = strip_in_hand(app);
    ui.data_mut(|d| {
        d.insert_temp(at_id, index);
        d.insert_temp(side_id, side);
        d.insert_temp(hand_id, hand);
    });
    let offset = ui.ctx().animate_value_with_time(
        egui::Id::unique("radio-slide"),
        crate::gui::theme::slide_offset(index, count, room, gap),
        0.22,
    );
    let mut m = m;
    m.artists_width = room;
    let steps_height = m.row * 1.5;
    let strip_height = (height - steps_height).max(m.row);
    let (area, _) = ui.allocate_exact_size(Vec2::new(room, strip_height), Sense::hover());
    let strip = Rect::from_min_size(
        egui::pos2(area.left() - offset, area.top()),
        Vec2::new(crate::gui::theme::strip_width(count, room, gap), strip_height),
    );
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(strip));
    inside.set_clip_rect(area.intersect(ui.clip_rect()));
    inside.horizontal_top(|ui| {
        stations_column(app, ui, m, palette, room);
        ui.add_space(gap);
        ui.allocate_ui(Vec2::new(room, strip_height), |ui| station_page(app, ui, m, palette, room));
        ui.add_space(gap);
        ui.allocate_ui(Vec2::new(room, strip_height), |ui| {
            ui.vertical(|ui| {
                programme_head(app, ui, m, palette);
                without_a_bar(ui, "radio-heard").auto_shrink([false, false]).show(ui, |ui| {
                    heard_rows(app, ui, m, palette, room, false);
                });
            });
        });
        if let Some(side) = side {
            ui.add_space(gap);
            ui.allocate_ui(Vec2::new(room, strip_height), |ui| beside_column(app, ui, m, palette, room, side));
        }
    });
    let line = Rect::from_min_size(area.left_bottom(), Vec2::new(room, steps_height));
    if let Some(to) = strip_steps(ui, line, &names, index, m, palette, "radio") {
        match to {
            0 => app.stations_take_the_keys(),
            1 if app.enter_the_station_page() => {}
            2 => app.heard_takes_the_keys(),
            3 if app.enter_the_side(false) => {}
            _ => {}
        }
        let hand = strip_in_hand(app);
        ui.data_mut(|d| {
            d.insert_temp(at_id, to);
            d.insert_temp(hand_id, hand);
        });
    }
}

/// One, two, three dots, round and round, while something is looked for —
/// as the other columns show it.
fn going_dots(ui: &Ui) -> String {
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    ".".repeat(1 + (ui.input(|i| i.time) / 0.4) as usize % 3)
}

/// The first column: the stations.
fn stations_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) -> Rect {
    let height = ui.available_height();
    let taken = ui.allocate_ui(Vec2::new(width, height), |ui| {
        ui.vertical(|ui| {
            if app.songs_in_place() {
                songs_in_the_stations_column(app, ui, m, palette, width);
                return;
            }
            if !stations_head_inside(app) {
                stations_head(app, ui, m, palette);
            }
            without_a_bar(ui, &stations_scroll(app)).auto_shrink([false, false]).show(ui, |ui| {
                list_with_a_head(ui, |ui| station_rows(app, ui, m, palette, width));
            });
        });
    });
    let rect = taken.response.rect;
    let_go_elsewhere(app, ui, rect);
    rect
}

/// Whether the stations' head stands in the list, after the rows over the
/// stations kept: where that is chosen, and not over a list one has gone into,
/// whose rows are what its head names.
fn stations_head_inside(app: &GuiApp) -> bool {
    app.config.ui.filters_over_head && app.filters_at.is_none() && open_list(app).is_none() && !app.radio_doors().is_empty()
}

/// The stations' head: „stationen", or „stationen · suche" while the field asks
/// the directory, and how many („stationen", as „sender" is the column beside
/// it). No „schliessen": the column stands while the radio is open, as the
/// artists' does, and the switch up in the header goes back.
fn stations_head(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette) {
    let count = app.radio_listed().len();
    let trailing = if count == 0 { String::new() } else { text::count(count as u64) };
    let similar = app.query().is_none().then(|| app.radio.as_ref().and_then(|r| r.similar.as_ref().map(|s| s.to.clone()))).flatten();
    if let Some(to) = similar {
        if heading(ui, &tr!("ähnlich wie {}", to), &trailing, None, Some(tr!("schliessen")), m, palette).clicked() {
            if let Some(radio) = app.radio.as_mut() {
                radio.similar = None;
                radio.cursor = 0;
            }
        }
    } else if let Some(list) = open_list(app) {
        let doors = app.radio_doors().len();
        let trailing = if doors > 0 && matches!(list, List::Lands | List::Genres | List::FoundLands) && !asked_again(app, &list) {
            text::count(doors as u64)
        } else {
            trailing
        };
        if heading(ui, &list.title(), &trailing, None, Some(tr!("zurück")), m, palette).clicked() {
            app.step_back_in_radio();
        }
    } else {
        let label = match app.query() {
            Some(_) => tr!("stationen · suche").to_string(),
            None => tr!("stationen").to_string(),
        };
        if app.query().is_none() {
            let mark = match app.config.ui.radio_order.as_str() {
                "a-z" => Some("↓"),
                "z-a" => Some("↑"),
                _ => None,
            };
            if heading(ui, &label, &trailing, mark, None, m, palette).clicked() {
                app.turn_radio_order();
            }
            ui.add_space(HEAD_AIR);
            return;
        }
        match found_layout(app, ui, ui.available_width(), m) {
            Found::Columns(widths) => {
                let top = ui.cursor().top();
                let right = ui.cursor().left() + ui.available_width() - m.marker_pad_x;
                still_heading(ui, &label, "", m, palette);
                found_heads(ui, top, right, widths, m, palette);
            }
            _ => still_heading(ui, &label, &trailing, m, palette),
        }
    }
    ui.add_space(HEAD_AIR);
}

/// The list open in the stations' place, where that is what is shown.
fn open_list(app: &GuiApp) -> Option<List> {
    let radio = app.radio.as_ref().filter(|r| r.similar.is_none())?;
    radio.list.clone().filter(|_| app.query().is_none())
}

/// Whether the directory did not answer for `list`, which then offers only to
/// ask again.
fn asked_again(app: &GuiApp, list: &List) -> bool {
    matches!(app.radio.as_ref().and_then(|r| r.finds.of(list)), Some(Find::Failed))
}

/// The rows over the stations, each a list to open: views, as those over the
/// artists are, in the second tone.
fn door_rows(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    let doors = app.radio_doors();
    if doors.is_empty() {
        return;
    }
    let list = open_list(app);
    let here = app.radio_door();
    let resting = app.radio.as_ref().is_some_and(|r| r.resting);
    let focused = app.stations_in_hand();
    let mut opened: Option<Opens> = None;
    let (over, under) = if stations_head_inside(app) { over_head_air(ui, ui.clip_rect().top(), m) } else { (0.0, BLOCK_AIR) };
    ui.add_space(over);
    let mut last_head: Option<String> = None;
    for (at, door) in doors.iter().enumerate() {
        super::names::register_head(ui, width, &door.head, &mut last_head, m, palette);
        last_head.get_or_insert_default();
        let shown = door.opens == Opens::Songs && app.radio_songs_open;
        let chosen = here == Some(at) && focused && !resting;
        let state = RowState { selected: chosen, focused: chosen, arrow: shown, muted: list.is_none(), counted: true, ..RowState::default() };
        let id = egui::Id::unique(("radio-door", format!("{:?}", door.opens)));
        let count = door.count.map(text::count).unwrap_or_default();
        let response = name_row(ui, id, width, &door.name, &count, super::filter_col::figure_role(&count, Role::Label), state, m, palette);
        keep_visible(ui, response.rect, m, chosen && app.radio_follow);
        if response.clicked() {
            opened = Some(door.opens.clone());
        }
    }
    if list.is_none() {
        ui.add_space(under);
    }
    match opened {
        Some(Opens::Songs) => app.toggle_radio_songs(),
        Some(Opens::List(list)) if app.filters_at.is_some() && matches!(list.behind(), Some(List::Lands | List::Genres)) => app.choose_on_the_list(list),
        Some(Opens::List(list)) => app.open_radio_list(list, false),
        Some(Opens::All) | None => {}
    }
}

/// The lands or genres a land or genre was chosen from, in a column before its
/// stations: the one chosen with the arrow, on the darker plate while the
/// keyboard is here. Headed as their row among the filters, with „zurück" to
/// the filters.
fn list_before_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, before: &List) -> Rect {
    let doors = app.doors_of(before);
    let now = app.radio.as_ref().and_then(|r| r.list.clone()).map(Opens::List);
    let here = app.radio_on_the_list && app.stations_in_hand();
    let follow = app.radio_follow;
    let mut opened: Option<List> = None;
    let mut back = false;
    let taken = ui.allocate_ui(Vec2::new(width, ui.available_height()), |ui| {
        ui.vertical(|ui| {
            if heading(ui, &before.title(), &text::count(doors.len() as u64), None, Some(tr!("zurück")), m, palette).clicked() {
                back = true;
            }
            ui.add_space(HEAD_AIR);
            without_a_bar(ui, &format!("radio-before-{before:?}")).auto_shrink([false, false]).show(ui, |ui| {
                for door in &doors {
                    let chosen = now.as_ref() == Some(&door.opens);
                    let state = RowState { selected: chosen, focused: chosen && here, arrow: chosen, muted: true, counted: true, ..RowState::default() };
                    let id = egui::Id::unique(("radio-before", format!("{:?}", door.opens)));
                    let count = door.count.map(text::count).unwrap_or_default();
                    let response = name_row(ui, id, width, &door.name, &count, super::filter_col::figure_role(&count, Role::Label), state, m, palette);
                    keep_visible(ui, response.rect, m, chosen && follow);
                    if response.clicked() {
                        if let Opens::List(list) = &door.opens {
                            opened = Some(list.clone());
                        }
                    }
                }
            });
        });
    });
    if back {
        app.leave_the_list_before(before.clone());
    } else if let Some(list) = opened {
        app.choose_on_the_list(list);
    }
    taken.response.rect
}

/// How a found station's genre, land and bitrate are set beside its name —
/// see `UiConfig::radio_found`. Only while something was searched for, or
/// like stations are shown: the stations kept are one's own and known.
enum Found {
    Nothing,
    Beside,
    /// In columns this wide: genre, land, format, bitrate.
    Columns([f32; 4]),
}

/// The face of a found station's genre, land and bitrate: label size, set
/// solid rather than tracked — they are facts to read along a list, not words
/// about the interface, and tracked they took as much room as the name.
const FOUND_ROLE: Role = Role::Note;

/// The names of the three columns, as the track list's heads name its own.
const FOUND_HEADS: [&str; 4] = ["genre", "land", "format", "kbit/s"];

/// Which of them is figures, set flush right in the mono cut.
const FOUND_FIGURES: usize = 3;

/// Fewer points than this left for the name, and the columns give way to
/// the words at the row's end.
const FOUND_NAME_LEAST: f32 = 100.0;

fn found_layout(app: &GuiApp, ui: &Ui, width: f32, m: Metrics) -> Found {
    let searching = app.query().is_some() || app.radio.as_ref().is_some_and(|r| r.similar.is_some());
    if !searching && !open_list(app).is_some_and(|list| list.found()) {
        return Found::Nothing;
    }
    if app.query().is_some_and(|q| crate::radio::is_address(&q)) {
        return Found::Beside;
    }
    match app.config.ui.radio_found.as_str() {
        "aus" => Found::Nothing,
        "spalten" => {
            let wide = |words: &[&str], role: Role| {
                words.iter().map(|w| text::line(ui, w, role, Color32::WHITE).size().x).fold(0.0, f32::max).ceil()
            };
            let land = wide(&[crate::lang::t(FOUND_HEADS[1])], Role::Label).max(wide(&["mm"], FOUND_ROLE));
            let codec = wide(&[crate::lang::t(FOUND_HEADS[2])], Role::Label).max(wide(&["aac+"], FOUND_ROLE));
            let kbit = wide(&[FOUND_HEADS[3]], Role::Label).max(wide(&["320"], Role::FiguresLabel));
            let left = width - 2.0 * m.marker_pad_x - land - codec - kbit - 4.0 * FOUND_GAP;
            let genre = (left * 0.35).clamp(48.0, 120.0);
            if left - genre >= FOUND_NAME_LEAST {
                Found::Columns([genre, land, codec, kbit])
            } else {
                Found::Beside
            }
        }
        _ => Found::Beside,
    }
}

/// The columns' names on the head's line, each over its column, ending at
/// `right` as the rows' columns do.
fn found_heads(ui: &Ui, top: f32, right: f32, widths: [f32; 4], m: Metrics, palette: &Palette) {
    let line = text::row_line(ui, m.row, Role::Label);
    let mut end = right;
    for (at, word) in FOUND_HEADS.iter().enumerate().rev() {
        let word = if at == FOUND_FIGURES { *word } else { crate::lang::t(word) };
        let galley = text::line(ui, word, Role::Label, palette.heading());
        let x = if at == FOUND_FIGURES { end - galley.size().x } else { end - widths[at] };
        ui.painter().galley(egui::pos2(x, text::on_line(&galley, top, line)), galley, palette.heading());
        end -= widths[at] + FOUND_GAP;
    }
}

/// The stations kept, or — while something is typed in the search field —
/// what the directory found.
fn station_rows(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    let list = open_list(app);
    if list.as_ref().is_some_and(|list| asked_again(app, list)) {
        say(ui, width, tr!("das verzeichnis antwortet nicht"), Role::Content, palette.faint, m);
    }
    if app.filters_at.is_none() || list.is_some() {
        door_rows(app, ui, m, palette, width);
    }
    if stations_head_inside(app) {
        head_in_list(ui, m, |ui| stations_head(app, ui, m, palette));
    }
    let doors = !app.radio_doors().is_empty();
    let on_a_door = app.radio_door().is_some();
    let follow = std::mem::take(&mut app.radio_follow);
    let Some(radio) = app.radio.as_ref() else { return };
    let searching = app.query().is_some() || radio.similar.is_some() || list.as_ref().is_some_and(List::found);
    let heard: Vec<String> = if list == Some(List::Heard) { radio.stood.iter().map(|t| heard_words(&t.at)).collect() } else { Vec::new() };
    let shown = app.radio_listed();
    let kept: Vec<bool> = shown.iter().map(|s| radio.keeps(s)).collect();
    let cursor = radio.cursor.min(shown.len().saturating_sub(1));
    let focused = app.stations_in_hand();
    let busy = radio.busy() || list.as_ref().is_some_and(|list| matches!(radio.finds.of(list), Some(Find::Asking(_)))) || app.query().is_some_and(|q| q != radio.asked);
    let on_air = app.on_air.as_ref().map(|s| s.url.clone());
    if shown.is_empty() {
        if doors && list.is_some() {
            return;
        }
        let said = match (searching || list == Some(List::FoundLands), busy) {
            (true, true) => format!("{}{}", tr!("sucht …").trim_end_matches(['…', ' ']), going_dots(ui)),
            (true, false) => tr!("nichts gefunden").to_string(),
            (false, _) if list == Some(List::Heard) => tr!("noch nichts gehört").to_string(),
            (false, _) if list.is_some() => tr!("hier ist kein sender mehr gemerkt").to_string(),
            (false, _) => {
                prose(ui, width, tr!("noch keine stationen — oben im suchfeld einen namen suchen oder eine stream-adresse einfügen"), Role::Label, palette.faint, m);
                return;
            }
        };
        say(ui, width, &said, Role::Content, palette.faint, m);
        return;
    }
    let mut play: Option<usize> = None;
    let mut look: Option<usize> = None;
    let mut keep: Option<usize> = None;
    let carried_id = egui::Id::unique("radio-station-carried");
    let by_hand = list.is_none() && !searching && app.radio_by_hand();
    let carried = ui.data(|d| d.get_temp::<usize>(carried_id)).filter(|_| by_hand);
    let register = list.is_none() && !searching && !app.radio_by_hand() && app.config.ui.radio_letters;
    let mut last_letter: Option<String> = None;
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let mut drop_at: Option<(usize, f32)> = None;
    let mut menu: Option<(usize, egui::Pos2)> = None;
    let found = found_layout(app, ui, width, m);
    let naming = app.naming_station.as_ref().map(|(url, entry)| (url.clone(), entry.clone()));
    let pressed_at = ui.input(|i| if i.pointer.any_pressed() { i.pointer.press_origin() } else { None });
    let mut typed_in: Option<Rect> = None;
    for (at, station) in shown.iter().enumerate() {
        if let Some((_, entry)) = naming.as_ref().filter(|(url, _)| *url == station.url) {
            let rect = super::names::typed_line(ui, width, entry, false, m, palette);
            note_cursor_row(ui, "station", rect, at == cursor);
            typed_in = Some(rect);
            continue;
        }
        if register {
            super::names::register_head(ui, width, &super::names::plain_letter(&station.name), &mut last_letter, m, palette);
        }
        let ahead = row_ahead(ui, width, m);
        let over = super::pointer_rests_on(ui, ahead) && carried.is_none()
            && !(kept[at] && !heard.is_empty());
        let id = egui::Id::unique(("radio-station", &station.url));
        let word = match (over, kept[at]) {
            (true, true) => removal_word(ui, id, true),
            (true, false) => tr!("merken"),
            (false, true) if searching => tr!("gemerkt"),
            _ => "",
        };
        let state = RowState {
            playing: on_air.as_deref() == Some(station.url.as_str()),
            selected: at == cursor && !on_a_door && (focused || app.radio_heard_keys.is_some() || app.page_in_hand().is_some() || app.nav_row().is_some()) && !radio.resting,
            focused: focused && !radio.resting,
            offering: over,
            spent: searching && station.silent,
            ..RowState::default()
        };
        if kept[at] && !over {
            removal_word(ui, id, false);
        }
        let facts = station.found_facts();
        let silent = tr!("stumm");
        let genre = if station.silent { silent } else { facts.genre };
        let response = match found {
            Found::Columns(widths) => {
                let cells = [
                    Cell { text: genre, width: widths[0], role: FOUND_ROLE, right: false },
                    Cell { text: facts.land, width: widths[1], role: FOUND_ROLE, right: false },
                    Cell { text: facts.codec, width: widths[2], role: FOUND_ROLE, right: false },
                    Cell { text: facts.bitrate, width: widths[3], role: Role::FiguresLabel, right: true },
                ];
                let word = if over { word } else { "" };
                columned_row(ui, id, width, &station.name, &cells, word, kept[at], state, m, palette)
            }
            Found::Beside if !over => {
                let sound = [facts.codec, facts.bitrate].into_iter().filter(|f| !f.is_empty()).collect::<Vec<_>>().join(" ");
                let said: Vec<&str> =
                    [word, genre, facts.land, sound.as_str()].into_iter().filter(|f| !f.is_empty()).collect();
                name_row(ui, id, width, &station.name, &said.join(crate::gui::text::dot()), FOUND_ROLE, state, m, palette)
            }
            _ => match heard.get(at).filter(|_| !over) {
                Some(when) => name_row(ui, id, width, &station.name, when, FOUND_ROLE, state, m, palette),
                None => name_row(ui, id, width, &station.name, word, Role::Label, state, m, palette),
            },
        };
        note_cursor_row(ui, "station", response.rect, at == cursor);
        keep_visible(ui, response.rect, m, follow && state.selected);
        point_at_word(ui, &response, word, over, m, palette);
        if by_hand && response.drag_started() {
            ui.data_mut(|d| d.insert_temp(carried_id, at));
        }
        if let (Some(_), Some(p)) = (carried, pointer) {
            let rect = response.rect;
            if p.y >= rect.top() && p.y < rect.bottom() || (at == 0 && p.y < rect.top()) || (at + 1 == shown.len() && p.y >= rect.bottom()) {
                let below = p.y >= rect.center().y;
                drop_at = Some(if below { (at + 1, rect.bottom()) } else { (at, rect.top()) });
            }
        }
        if response.secondary_clicked() {
            if let Some(at_pointer) = response.interact_pointer_pos() {
                menu = Some((at, at_pointer));
            }
        }
        if response.clicked() {
            if on_the_word(ui, &response, word, m, palette) {
                if !kept[at] || really(ui, id) {
                    keep = Some(at);
                }
            } else if response.double_clicked() {
                play = Some(at);
            } else {
                look = Some(at);
            }
        }
    }
    if let (Some(rect), Some(at)) = (typed_in, pressed_at) {
        if !rect.contains(at) {
            app.naming_station = None;
        }
    }
    if let Some(from) = carried {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if let Some((_, y)) = drop_at.filter(|(to, _)| *to != from && *to != from + 1) {
            let line = Rect::from_min_size(egui::pos2(ui.min_rect().left(), y.round() - 1.0), Vec2::new(width, 2.0));
            ui.painter().rect_filled(line, 0.0, palette.ink);
        }
        if ui.input(|i| i.pointer.any_released()) {
            ui.data_mut(|d| d.remove_temp::<usize>(carried_id));
            if let (Some((to, _)), Some(radio)) = (drop_at, app.radio.as_mut()) {
                radio.move_kept(from, to);
            }
        }
    }
    if let Some((index, at)) = menu {
        if let Some(radio) = app.radio.as_mut() {
            radio.cursor = index;
            radio.door = None;
        }
        app.row_menu = Some(crate::gui::RowMenu { at, about: crate::gui::About::Station(index) });
    }
    if let Some(at) = keep {
        if let Some(radio) = app.radio.as_mut() {
            radio.toggle_kept(&shown[at]);
        }
    } else if let Some(at) = play.or(look) {
        if let Some(radio) = app.radio.as_mut() {
            radio.cursor = at;
            radio.door = None;
            radio.resting = false;
        }
        if play.is_some() {
            app.play_station(shown[at].clone());
        } else {
            app.look_at_station(shown[at].clone());
            ui.data_mut(|d| d.insert_temp(egui::Id::unique(STRIP_TO_PAGE), true));
        }
    }
}

/// When a station was last tuned in to: „24. nov 10:00".
fn heard_words(at: &str) -> String {
    chrono::NaiveDateTime::parse_from_str(at, "%Y-%m-%d %H:%M").map(day_and_hour).unwrap_or_default()
}

fn day_and_hour(at: chrono::NaiveDateTime) -> String {
    let today = chrono::Local::now().date_naive();
    format!("{} {}", super::podcast_col::short_day(at.date(), today), clock_words(at, false, false, crate::lang::current()))
}

/// Where it is kept that the keyboard just moved in „gerade gehört", for
/// the row it is on to be scrolled into sight.
pub(in crate::gui) fn heard_follow_id() -> egui::Id {
    egui::Id::unique("radio-heard-follow")
}

/// What a click in „gerade gehört" asked for.
enum Heard {
    /// Keep the line heard at this place in `GuiApp::aired`, or let it go.
    Keep(usize),
    /// Show who this is under „informationen".
    About(String),
}

/// Where it is kept that the keyboard just moved onto a song kept, for its
/// row in the songs' own column to be scrolled into sight.
fn songs_follow_id() -> egui::Id {
    egui::Id::unique("radio-songs-follow")
}

/// What the station on the air said it played, at the time it came; where the
/// station publishes a programme, its shows, over it. The newest at the top.
/// Set as the phone sets them: the time at the left in a column of its own,
/// the title beside it, what more there is under the title. With `headed`
/// — the narrow window's one column, which has no other place for them — the
/// parts have heads of their own and the songs kept come last; across the
/// window the column's head says the first, and the songs kept have a column
/// of their own.
fn heard_rows(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, headed: bool) {
    let searching = app.query().is_some();
    let Some(radio) = app.radio.as_ref() else { return };
    let one_column = headed;
    let hidden = searching && one_column;
    let on_air_shown = app.shown_on_air();
    let aired: Vec<crate::radio::Aired> = if hidden || !on_air_shown { Vec::new() } else { app.aired.clone() };
    let songs_kept: Vec<bool> = aired.iter().map(|a| radio.keeps_song(a)).collect();
    let twelve = false;
    let programme = app.programme_shown().map(|p| (p.past.clone(), p.coming.clone(), p.waiting())).filter(|_| !hidden);
    let picture = app.programme_shown().and_then(|p| p.picture_now());
    let wide = app.config.ui.info_picture_wide;
    let heard_now = on_air_shown && app.player.state() == crate::player::PlaybackState::Playing;
    let mut asked: Option<Heard> = None;
    let mut open_url: Option<String> = None;

    let now = chrono::Local::now();
    let lang = crate::lang::current();
    let at = |time: chrono::DateTime<chrono::Local>| clock_words(time.naive_local(), twelve, false, lang);
    let loading = |ui: &mut Ui| {
        let dots = ".".repeat(1 + (ui.input(|i| i.time) / 0.4) as usize % 3);
        say(ui, width, &format!("{}{}", tr!("lade programm"), dots), Role::Label, palette.faint, m);
    };
    let time_width = text::line(ui, "00:00", Role::FiguresLabel, palette.faint)
        .size()
        .x
        .max(text::line(ui, tr!("jetzt"), Role::Label, palette.faint).size().x);
    let indent = time_width + TIME_GAP;
    let silent = app.player.on_air_introduced().is_some_and(|i| !i.titles);
    let why = match (app.on_air.is_some(), silent) {
        _ if !on_air_shown && app.station_shown().is_some() => tr!("der sender ist nicht eingeschaltet"),
        (true, true) => tr!("der sender sagt nicht, was läuft"),
        (true, false) => tr!("der sender hat noch nicht gesagt, was läuft"),
        (false, _) => tr!("es läuft gerade kein sender"),
    };
    let said_why = aired.is_empty() && !one_column;

    let mut programme_drawn = false;
    if let Some((past, coming, waiting)) = &programme {
        if headed {
            ui.add_space(m.row);
            still_heading(ui, tr!("programm"), "", m, palette);
            ui.add_space(HEAD_AIR);
        }
        if *waiting {
            loading(ui);
        }
        for show in past {
            let state = RowState { spent: true, still: true, ..RowState::default() };
            let id = egui::Id::unique(("radio-show", show.start.timestamp(), &show.title));
            timed_row(ui, id, width, &at(show.start), None, time_width, &show.title, &[], "", state, m, palette);
        }
        for (i, show) in coming.iter().take(PROGRAMME_AHEAD).enumerate() {
            let on = i == 0 && show.start <= now;
            let state = RowState { playing: on && heard_now, selected: on && !heard_now, still: true, ..RowState::default() };
            let id = egui::Id::unique(("radio-show", show.start.timestamp(), &show.title));
            timed_row(ui, id, width, &at(show.start), None, time_width, &show.title, &[], "", state, m, palette);
            if on {
                let left = if show.end > now { tr!("noch {}", super::podcast_col::spoken((show.end - now).num_seconds() as f64)) } else { String::new() };
                if let Some(url) = show_under(app, ui, width, indent, picture.as_deref(), wide, &left, &show.about, &show.links, &show.title, m, palette) {
                    open_url = Some(url);
                }
            }
        }
        programme_drawn = true;
    }
    if (programme_drawn || headed) && !aired.is_empty() {
        ui.add_space(m.row);
        still_heading(ui, tr!("gerade gehört"), "", m, palette);
        ui.add_space(HEAD_AIR);
    }
    let said_why = said_why && !programme_drawn;
    if said_why {
        say(ui, width, why, Role::Content, palette.faint, m);
    }
    let keys_at = app.heard_in_hand();
    let follow = ui.data_mut(|d| d.remove_temp::<bool>(heard_follow_id())).unwrap_or(false);
    if follow && keys_at.is_some_and(|k| k >= aired.len()) {
        ui.data_mut(|d| d.insert_temp(songs_follow_id(), true));
    }
    for i in 0..aired.len() {
        let heard = aired_row(ui, width, time_width, m, palette, &aired[i], i, songs_kept[i], twelve, keys_at == Some(i), follow);
        if heard.is_some() {
            asked = heard;
        }
    }
    if app.on_air.is_some() && !programme_drawn && !aired.is_empty() {
        ui.add_space(BLOCK_AIR);
        say(ui, width, tr!("der sender sagt nicht, was als nächstes kommt"), Role::Label, palette.faint, m);
    }

    match asked {
        Some(Heard::About(name)) => app.about_artist(&name),
        Some(Heard::Keep(at)) => app.keep_aired(&aired[at]),
        None => {}
    }
    if let Some(url) = open_url {
        if !crate::lastfm::open_in_browser(&url) {
            app.set_status(tr!("der browser liess sich nicht öffnen"));
        }
    }

    if headed && !hidden && app.radio.as_ref().is_some_and(|r| !r.songs.is_empty()) {
        ui.add_space(m.row);
        let count = app.radio.as_ref().map_or(0, |r| r.songs.len());
        still_heading(ui, tr!("gemerkte lieder"), &text::count(count as u64), m, palette);
        ui.add_space(HEAD_AIR);
        let keys_at = app.heard_in_hand().filter(|_| app.radio_songs_open).and_then(|at| at.checked_sub(app.aired.len()));
        let follow = ui.data_mut(|d| d.remove_temp::<bool>(songs_follow_id())).unwrap_or(false);
        song_rows(app, ui, m, palette, width, keys_at, follow);
    }
}

/// Between the times' column and the titles beside it.
const TIME_GAP: f32 = 12.0;

/// Under the show on now in the programme, in from the left as far as its
/// title: its picture, where the programme gives one, the time it has left,
/// what it is, whole, and where else it is to be found. „informationen" is
/// left to the artists. The address of a link clicked, if one was.
#[allow(clippy::too_many_arguments)]
fn show_under(
    app: &GuiApp,
    ui: &mut Ui,
    width: f32,
    indent: f32,
    picture: Option<&std::path::Path>,
    wide: bool,
    left: &str,
    about: &str,
    links: &[(String, String)],
    title: &str,
    m: Metrics,
    palette: &Palette,
) -> Option<String> {
    let inner = (width - indent).max(60.0);
    let mut clicked = None;
    if let Some(path) = picture {
        ui.add_space(BLOCK_AIR);
        let room = (inner - m.marker_pad_x * 2.0).max(40.0);
        let side = room.clamp(40.0, super::podcast_col::PAGE_PICTURE_MOST);
        ui.horizontal(|ui| {
            ui.add_space(indent + m.marker_pad_x);
            if wide {
                wide_picture(app, ui, room, side, palette, path);
            } else {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
                picture_at(app, ui, rect, palette, path, title);
            }
        });
        ui.add_space(BLOCK_AIR * 0.5);
    }
    ui.horizontal(|ui| {
        ui.add_space(indent);
        ui.vertical(|ui| {
            if !left.is_empty() {
                say(ui, inner, left, Role::Label, palette.faint, m);
            }
            let about = about.trim();
            if !about.is_empty() {
                ui.add_space(BLOCK_AIR * 0.5);
                prose(ui, inner, about, Role::Content, palette.ink, m);
            }
            if !links.is_empty() {
                ui.add_space(BLOCK_AIR);
                say(ui, inner, tr!("mehr lesen"), Role::Label, palette.heading(), m);
                for (words, url) in links {
                    if link_action(ui, inner, &crate::gui::theme::lower(words), m, palette) {
                        clicked = Some(url.clone());
                    }
                }
            }
        });
    });
    ui.add_space(BLOCK_AIR * 0.5);
    clicked
}

/// One line of the programme or of what was heard, as the phone sets it: the
/// time at the left in the mono figures, flush right in a column `time_width`
/// wide — or a word in its place, in `time_colour` —, then the title, with
/// the arrow before it while it plays, and small after the title what stands
/// `beside` it, where there is anything (see [`fits_beside`]); at the end,
/// under the pointer, a word that does something, as in [`name_row`].
#[allow(clippy::too_many_arguments)]
fn timed_row(
    ui: &mut Ui,
    id: egui::Id,
    width: f32,
    time: &str,
    time_colour: Option<Color32>,
    time_width: f32,
    title: &str,
    beside: &[(&str, Color32)],
    end: &str,
    state: RowState,
    m: Metrics,
    palette: &Palette,
) -> Response {
    let (rect, response) = allocate_row(ui, width, m);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    paint_marker(ui, rect, response.id, state, m, palette);
    paint_hover(ui, rect, &response, state, m, palette);
    let hovered = (response.hovered() && !state.still) || state.pointed;
    let ground = behind(ui, state, hovered, palette);
    let content = content_rect(rect, m);

    let (role, colour) = match time_colour {
        Some(colour) => (Role::Label, colour),
        None => (Role::FiguresLabel, state.secondary(palette)),
    };
    let g = text::line_within(ui, time, role, colour, time_width);
    let y = text::beside_content(ui, &g, role, rect.top(), m.row);
    ui.painter().galley(egui::pos2(content.left() + time_width - g.size().x, y), g, colour);
    let left = content.left() + time_width + TIME_GAP;

    let mut right = content.right();
    if !end.is_empty() {
        let width_at_rest = text::line_within(ui, end, Role::Label, palette.mid, content.width() * FIGURE_SHARE).size().x;
        let on_word = response.hover_pos().is_some_and(|at| at.x >= content.right() - width_at_rest - 6.0);
        let end_colour = if on_word { palette.ink } else { palette.mid };
        let g = text::line_within(ui, end, Role::Label, end_colour, content.width() * FIGURE_SHARE);
        let top = text::on_x_middle(ui, &g, Role::Label, marker_rect(rect, m).center().y);
        let word_width = g.size().x;
        ui.painter().galley(egui::pos2(content.right() - word_width, top), g, end_colour);
        right = content.right() - word_width - 12.0;
    }

    let cell = Rect::from_min_max(egui::pos2(left, content.top()), egui::pos2(right.max(left + 1.0), content.bottom()));
    let ink = eased_colour(ui, response.id, state.primary(palette));
    let line = text::row_line(ui, m.row, Role::Content);
    let lead = lead_arrow(ui, id, cell, line, state.playing, ink);
    chosen_cell_text(
        ui,
        Rect::from_min_max(egui::pos2(cell.left() + lead, cell.top()), cell.max),
        id,
        title,
        state.role(),
        ink,
        hovered,
        state.selected,
        ground,
        m,
    );
    if !beside.is_empty() {
        let after = cell.left() + lead + text::full_line(ui, title, state.role(), ink).size().x + MARK_GAP;
        let room = cell.right() - after;
        if room >= BESIDE_LEAST {
            let g = text::runs_within(ui, beside, Role::Label, room);
            let at = egui::pos2(after, text::on_line(&g, rect.top(), line));
            ui.painter().galley(at, g, Color32::PLACEHOLDER);
        }
    }
    response
}

/// Less room than this beside a title says nothing: a letter and the dots.
const BESIDE_LEAST: f32 = 30.0;

/// Whether `beside` fits whole after the title of a [`timed_row`]. Asked of
/// the row at rest: a word that comes up at its end under the pointer must
/// not move the rows under it.
fn fits_beside(ui: &Ui, width: f32, time_width: f32, title: &str, beside: &[(&str, Color32)], state: RowState, m: Metrics) -> bool {
    let line = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(width, m.row));
    let room = content_rect(line, m).width() - time_width - TIME_GAP;
    let arrow = if state.playing { text::line(ui, "→", Role::Content, Color32::PLACEHOLDER).size().x + PLAYING_ARROW_GAP } else { 0.0 };
    let title = text::full_line(ui, title, state.role(), Color32::PLACEHOLDER).size().x;
    let beside = text::runs_within(ui, beside, Role::Label, f32::INFINITY).size().x;
    arrow + title + MARK_GAP + beside <= room
}

/// One line heard, as the phone sets it: the time it came at the left —
/// „jetzt" for the newest (`at` 0), what plays, in the accent with the arrow
/// —, the title, and small beside it who sings, with „gemerkt" in the accent
/// for one kept; where the two do not fit on one line, that stands whole
/// under the title. Under the pointer „merken" at the end, or „entfernen" for one kept.
/// What a click on it asked for.
#[allow(clippy::too_many_arguments)]
fn aired_row(
    ui: &mut Ui,
    width: f32,
    time_width: f32,
    m: Metrics,
    palette: &Palette,
    line: &crate::radio::Aired,
    at: usize,
    kept: bool,
    twelve: bool,
    keyed: bool,
    follow: bool,
) -> Option<Heard> {
    let ahead = row_ahead(ui, width, m);
    let over = super::pointer_rests_on(ui, ahead);
    let id = egui::Id::unique(("radio-aired", at, &line.said));
    if kept && !over {
        removal_word(ui, id, false);
    }
    let end = match (over, kept) {
        (true, true) => removal_word(ui, id, true),
        (true, false) => tr!("merken"),
        (false, _) => "",
    };
    let (time, time_colour) = if at == 0 {
        (tr!("jetzt").to_string(), Some(palette.accent))
    } else {
        (clock_words(line.at.naive_local(), twelve, false, crate::lang::current()), None)
    };
    let state = RowState { playing: at == 0, offering: over, selected: keyed, focused: keyed, ..RowState::default() };
    let artist = line.artist.as_deref().map(crate::gui::theme::lower).unwrap_or_default();
    let mark = if artist.is_empty() { tr!("gemerkt").to_string() } else { format!("{}{}", text::dot(), tr!("gemerkt")) };
    let runs = |on_plate: bool| {
        let tone = |colour| if on_plate { Palette::legible_on(colour, palette.marked(), crate::gui::theme::ON_PLATE_LEAST) } else { colour };
        let mut runs: Vec<(&str, Color32)> = Vec::new();
        if !artist.is_empty() {
            runs.push((artist.as_str(), tone(palette.faint)));
        }
        if kept {
            runs.push((mark.as_str(), tone(palette.accent)));
        }
        runs
    };
    let said = runs(state.plated());
    let one_line = !said.is_empty() && fits_beside(ui, width, time_width, &line.title, &said, state, m);
    let response = timed_row(ui, id, width, &time, time_colour, time_width, &line.title, if one_line { &said } else { &[] }, end, state, m, palette);
    if keyed && follow {
        response.scroll_to_me(None);
    }
    point_at_word(ui, &response, end, over, m, palette);
    if !one_line && !said.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(time_width + TIME_GAP);
            say_runs(ui, (width - time_width - TIME_GAP).max(60.0), &runs(false), Role::Label, m);
        });
    }
    if response.clicked() {
        if over && on_the_word(ui, &response, end, m, palette) {
            if !kept || really(ui, id) {
                return Some(Heard::Keep(at));
            }
        } else if let Some(artist) = &line.artist {
            return Some(Heard::About(artist.clone()));
        }
    }
    None
}

/// The songs kept from the radio, in a column of their own beside the
/// programme, the newest first, as the phone shows them: who and what, under
/// it the station and when. Headed „gemerkte lieder" with how many, which
/// closes it.
fn songs_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    let count = app.radio.as_ref().map_or(0, |r| r.songs.len());
    let trailing = if count == 0 { String::new() } else { text::count(count as u64) };
    let mut close = false;
    ui.allocate_ui(Vec2::new(width, ui.available_height()), |ui| {
        ui.set_width(width);
        ui.vertical(|ui| {
            if side_heading(app, ui, Beside::Songs, tr!("gemerkte lieder"), &trailing, None, 0.0, m, palette).clicked() {
                close = true;
            }
            ui.add_space(HEAD_AIR);
            without_a_bar(ui, "radio-songs").auto_shrink([false, false]).show(ui, |ui| {
                let aired = app.aired.len();
                let keys_at = app.heard_in_hand().filter(|_| app.radio_songs_open).and_then(|at| at.checked_sub(aired));
                let follow = ui.data_mut(|d| d.remove_temp::<bool>(songs_follow_id())).unwrap_or(false);
                song_rows(app, ui, m, palette, width, keys_at, follow);
            });
        });
    });
    if close {
        app.toggle_radio_songs();
    }
}

/// The songs kept in the stations' place, where their filter in the filters'
/// own column opens them, as every other filter opens in the column beside
/// it. Headed „gemerkte lieder" with how many, „zurück" to the stations.
fn songs_in_the_stations_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    let count = app.radio.as_ref().map_or(0, |r| r.songs.len());
    let trailing = if count == 0 { String::new() } else { text::count(count as u64) };
    if heading(ui, tr!("gemerkte lieder"), &trailing, None, Some(tr!("zurück")), m, palette).clicked() {
        app.step_back_in_radio();
    }
    ui.add_space(HEAD_AIR);
    let keys_at = app.radio.as_ref().filter(|r| !r.resting && app.stations_in_hand() && app.radio_door().is_none()).map(|r| r.cursor);
    let follow = std::mem::take(&mut app.radio_follow);
    let clicked = without_a_bar(ui, &stations_scroll(app)).auto_shrink([false, false]).show(ui, |ui| song_rows(app, ui, m, palette, width, keys_at, follow)).inner;
    if let (Some(at), Some(radio)) = (clicked, app.radio.as_mut()) {
        radio.cursor = at;
        radio.door = None;
        radio.resting = false;
        app.radio_heard_keys = None;
    }
}

/// The songs kept, one under the other: who and what — a click shows who
/// sings it under „informationen", „entfernen" at the end lets go of it —
/// and under it, small, the station and when it was kept.
/// `keys_at`: the song the keyboard stands on; `follow` brings it into sight.
/// The song clicked, if one was.
fn song_rows(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, keys_at: Option<usize>, follow: bool) -> Option<usize> {
    let radio = app.radio.as_ref()?;
    let songs: Vec<crate::radio::Song> = radio.songs.clone();
    if songs.is_empty() {
        prose(ui, width, tr!("noch keine lieder — spielt ein sender, unter „gerade gehört“ bei einem lied auf „merken“ klicken"), Role::Label, palette.faint, m);
        return None;
    }
    let mut clicked = None;
    let mut about: Option<String> = None;
    let mut forget: Option<usize> = None;
    for (at, song) in songs.iter().enumerate() {
        let words = if song.artist.is_empty() {
            crate::gui::theme::lower(&song.title)
        } else {
            crate::gui::theme::lower(&format!("{} — {}", song.artist, song.title))
        };
        let ahead = row_ahead(ui, width, m);
        let id = egui::Id::unique(("radio-song", at, &song.title));
        let end = removal_word(ui, id, super::pointer_rests_on(ui, ahead));
        let here = keys_at == Some(at);
        let state = RowState { offering: !end.is_empty(), selected: here, focused: here, ..RowState::default() };
        let response = name_row(ui, id, width, &words, end, Role::Label, state, m, palette);
        if here && follow {
            response.scroll_to_me(None);
        }
        point_at_word(ui, &response, end, !end.is_empty(), m, palette);
        if response.clicked() {
            if on_the_word(ui, &response, end, m, palette) {
                if really(ui, id) {
                    forget = Some(at);
                }
            } else {
                clicked = Some(at);
                if !song.artist.is_empty() {
                    about = Some(song.artist.clone());
                }
            }
        }
        let facts = song_facts(song);
        if !facts.is_empty() {
            say(ui, width, &facts, Role::Label, palette.faint, m);
        }
    }
    if let Some(name) = about {
        app.about_artist(&name);
    }
    if let Some(at) = forget {
        if let Some(radio) = app.radio.as_mut() {
            radio.forget_song(&songs[at]);
        }
    }
    clicked
}

/// Where and when a song was kept: „fip · 27. nov 21:30".
fn song_facts(song: &crate::radio::Song) -> String {
    let mut said: Vec<String> = Vec::new();
    if !song.station.is_empty() {
        said.push(crate::gui::theme::lower(&song.station));
    }
    if let Ok(kept) = chrono::NaiveDateTime::parse_from_str(&song.at, "%Y-%m-%d %H:%M") {
        said.push(day_and_hour(kept));
    }
    said.join(crate::gui::text::dot())
}

/// What is known about a station, for its page and its brief: what the
/// directory says, what it says about itself as its stream begins, and what
/// Wikipedia says.
struct Known {
    station: crate::radio::Station,
    intro: crate::player::stream::Introduction,
    /// Its page: the directory's, else the one it names itself.
    site: String,
    wiki: Option<crate::radio::AboutText>,
    asking: bool,
}

impl Known {
    fn of(app: &mut GuiApp, station: crate::radio::Station) -> Known {
        let intro = (app.player.on_air() == Some(station.url.as_str()))
            .then(|| app.player.on_air_introduced())
            .flatten()
            .unwrap_or_default();
        let site = if station.homepage.is_empty() { intro.url.clone() } else { station.homepage.clone() };
        let lang = crate::lang::current().key();
        let (wiki, asking) = match app.radio.as_mut() {
            Some(radio) => (radio.about(&site).and_then(|a| a.in_lang(lang)).cloned(), radio.asking_about(&site)),
            None => (None, false),
        };
        Known { station, intro, site, wiki, asking }
    }

    /// Land, language, genre, bitrate: those it has, as lines — land and
    /// language on one, the genres on the next, the bitrate on its own.
    ///
    /// Then how many of the directory's users voted for it, and, where the
    /// directory's last look found it silent, that it did.
    fn facts(&self) -> String {
        let genre = if self.station.tags.is_empty() { self.intro.genre.to_lowercase() } else { self.station.tags.clone() };
        let kbit = if self.intro.bitrate.is_empty() { self.station.bitrate.as_str() } else { self.intro.bitrate.as_str() };
        let bitrate = if kbit.is_empty() { String::new() } else { tr!("{} kbit/s", kbit) };
        let votes = match self.station.votes {
            0 => String::new(),
            1 => tr!("1 stimme im verzeichnis").to_string(),
            n => tr!("{} stimmen im verzeichnis", text::count(u64::from(n))),
        };
        let silent = if self.station.silent { tr!("zuletzt stumm, laut verzeichnis").to_string() } else { String::new() };
        let sent_as_hls = self.station.hls || self.intro.hls || crate::player::hls::is_hls(&self.station.url, "");
        let hls = if sent_as_hls { "hls" } else { "" };
        let land = match crate::radio::lands::of(&self.station) {
            code if code == crate::radio::lands::NONE => self.station.country.clone(),
            code => crate::radio::lands::name(&code),
        };
        let said = |parts: &[&str]| parts.iter().filter(|p| !p.trim().is_empty()).copied().collect::<Vec<_>>().join(crate::gui::text::dot());
        [
            said(&[&land, &self.station.language]),
            genre,
            said(&[&self.station.codec, hls, &bitrate]),
            votes,
            silent,
        ]
            .into_iter()
            .filter(|line| !line.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// What Wikipedia says, else what the station says itself, cut to
    /// `most` characters if given; or that it is being asked.
    fn words(&self, ui: &mut Ui, width: f32, most: usize, m: Metrics, palette: &Palette) {
        let lang = crate::lang::current().key();
        let cut = |text: &str| brief(text, most);
        if let Some(wiki) = &self.wiki {
            ui.add_space(BLOCK_AIR * 2.0);
            let said = if wiki.lang == lang { tr!("aus {}", "wikipedia") } else { tr!("aus {} ({})", "wikipedia", wiki.lang) };
            say(ui, width, &said, Role::Label, palette.heading(), m);
            prose(ui, width, &cut(&wiki.text), Role::Content, palette.ink, m);
        } else if self.asking {
            ui.add_space(BLOCK_AIR * 2.0);
            let dots = ".".repeat(1 + (ui.input(|i| i.time) / 0.4) as usize % 3);
            say(ui, width, &format!("{}{}", tr!("lade informationen"), dots), Role::Label, palette.faint, m);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        } else if !self.intro.description.is_empty() {
            ui.add_space(BLOCK_AIR * 2.0);
            say(ui, width, tr!("vom sender selbst"), Role::Label, palette.heading(), m);
            prose(ui, width, &cut(&self.intro.description), Role::Content, palette.ink, m);
        }
    }

    /// The article and the station's page, one under the other under „mehr
    /// lesen", as the artist's are (until then on one line, wrapped when long);
    /// the page clicked.
    fn links(&self, ui: &mut Ui, width: f32, m: Metrics, palette: &Palette) -> Option<String> {
        let mut links: Vec<(String, String)> = Vec::new();
        if let Some(wiki) = &self.wiki {
            links.push((tr!("wikipedia").to_string(), wiki.page.clone()));
        }
        if !self.site.is_empty() {
            let shown = self.site.trim_start_matches("https://").trim_start_matches("http://");
            let shown = shown.split(['?', '#']).next().unwrap_or(shown);
            let shown = shown.trim_start_matches("www.").trim_end_matches('/');
            links.push((shown.to_string(), self.site.clone()));
        }
        if links.is_empty() {
            return None;
        }
        ui.add_space(BLOCK_AIR * 2.0);
        say(ui, width, tr!("mehr lesen"), Role::Label, palette.heading(), m);
        let mut clicked = None;
        for (word, url) in &links {
            if link_action(ui, width, word, m, palette) {
                clicked = Some(url.clone());
            }
        }
        clicked
    }
}

/// What is known about a station, in the second column: the one on the air,
/// else the one under the keyboard. Its picture, the facts, the whole article
/// and the links. A page the keyboard can be in, as an episode's is.
fn station_page(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    let key = crate::gui::app::STATION_PAGE;
    let hand = app.hand_on(key);
    in_page(ui, key, hand, width, m.row, |ui| station_column(app, ui, m, palette, width));
}

fn station_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    let Some(station) = app.station_shown() else {
        ui.vertical(|ui| {
            still_heading(ui, tr!("sender"), "", m, palette);
            ui.add_space(HEAD_AIR);
            say(ui, width, tr!("nichts ausgewählt"), Role::Content, palette.faint, m);
        });
        return;
    };
    let known = Known::of(app, station.clone());
    let mut open_url = None;
    let mut asked: Option<Doing> = None;
    ui.allocate_ui(Vec2::new(width, ui.available_height()), |ui| {
        ui.set_width(width);
        ui.vertical(|ui| {
            still_heading(ui, tr!("sender"), "", m, palette);
            ui.add_space(HEAD_AIR);
            let facts_below = app.config.ui.station_facts_below;
            if facts_below {
                super::artist_col::head_paragraph(ui, width, &station.name, Role::Content, palette.ink, m);
                ui.add_space(BLOCK_AIR);
            }
            let output = without_a_bar(ui, "radio-station-page").auto_shrink([false, false]).show(ui, |ui| {
                scrolling_begins(ui);
                let inner = (width - m.marker_pad_x * 2.0).max(40.0);
                let rect = if facts_below {
                    let side = inner.clamp(40.0, super::podcast_col::PAGE_PICTURE_MOST);
                    let (area, _) = ui.allocate_exact_size(Vec2::new(width, side), Sense::hover());
                    Rect::from_min_size(egui::pos2(content_rect(area, m).left(), area.top()), Vec2::splat(side))
                } else {
                    let side = STATION_PAGE_PICTURE.min(inner / 3.0);
                    let beside = (inner - side - BRIEF_GAP).max(40.0);
                    let name = text::paragraph(ui, &station.name, Role::ContentBold, palette.ink, beside);
                    let facts = text::prose(ui, &known.facts(), Role::Label, palette.faint, beside);
                    let to_facts = head_to_facts(&name, &facts, m);
                    let block = to_facts + facts.size().y;
                    let inset = m.marker_pad_x;
                    let height = side.max(block) + inset;
                    let (area, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
                    let area = Rect::from_min_max(egui::pos2(area.left(), area.top() + inset), area.max);
                    let left = content_rect(area, m).left();
                    let rect = Rect::from_min_size(egui::pos2(left, area.top()), Vec2::splat(side));
                    let x_top = text::baseline(&name) - text::x_rise(ui, Role::ContentBold);
                    let last = to_facts + text::last_baseline(&facts);
                    let words_top = if block < side {
                        text::optically_beside(rect.top(), rect.bottom(), x_top, last).max(area.top())
                    } else {
                        area.top()
                    };
                    let at = egui::pos2(left + side + BRIEF_GAP, words_top);
                    ui.painter().galley(at, name, palette.ink);
                    ui.painter().galley(at + Vec2::new(0.0, to_facts), facts, palette.faint);
                    rect
                };
                station_picture(app, ui, rect, palette, &station);
                let on_picture = ui.interact(rect, egui::Id::unique(("station-page-picture", &station.url)), Sense::click());
                if on_picture.secondary_clicked() && app.radio.as_ref().is_some_and(|r| r.keeps(&station)) {
                    if let Some(at) = on_picture.interact_pointer_pos() {
                        app.row_menu = Some(crate::gui::RowMenu { at, about: crate::gui::About::StationPicture });
                    }
                }
                if facts_below {
                    ui.add_space(super::tracks::ALBUM_HEAD_UNDER);
                    let facts = known.facts();
                    if !facts.is_empty() {
                        let g = text::prose(ui, &facts, Role::Label, palette.faint, inner);
                        let down = text::on_line(&g, 0.0, text::row_line(ui, m.row, Role::Content));
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, (down + g.size().y).max(m.row)), Sense::hover());
                        ui.painter().galley(egui::pos2(content_rect(rect, m).left(), rect.top() + down), g, palette.faint);
                    }
                }
                ui.add_space(BLOCK_AIR * 2.0);
                doings(app, ui, width, &station, m, palette, &mut asked);
                known.words(ui, width, usize::MAX, m, palette);
                open_url = known.links(ui, width, m, palette);
            });
            let above = output.state.clamped_offset().y;
            let below = (output.content_size.y - above - output.inner_rect.height()).max(0.0);
            scrolling_ends(ui, output.inner_rect, above, below);
        });
    });
    if let Some(doing) = asked {
        doing.done(app, &station);
    }
    if let Some(url) = open_url {
        if !crate::lastfm::open_in_browser(&url) {
            app.set_status(tr!("der browser liess sich nicht öffnen"));
        }
    }
}

/// What a word on a station's page asked for.
#[derive(Clone, Copy)]
enum Doing {
    /// Play it, in place of whatever plays.
    Play,
    /// Hold it, or go on: it is the one on the air.
    Toggle,
    /// Keep it among the stations, or let it go.
    Keep,
}

impl Doing {
    fn done(self, app: &mut GuiApp, station: &crate::radio::Station) {
        match self {
            Doing::Play => app.play_station(station.clone()),
            Doing::Toggle => app.toggle_pause(),
            Doing::Keep => {
                if let Some(radio) = app.radio.as_mut() {
                    radio.toggle_kept(station);
                }
            }
        }
    }
}

/// The words on a station's page, in two groups as on the phone: „hören" —
/// „abspielen", or on the air what a press of the play key does —, and
/// „liste" — keeping it, or letting it go, which asks first as a kept row's
/// „entfernen" does.
fn doings(app: &GuiApp, ui: &mut Ui, width: f32, station: &crate::radio::Station, m: Metrics, palette: &Palette, asked: &mut Option<Doing>) {
    use super::podcast_col::Entry;
    let hearing = if app.on_air.as_ref().is_some_and(|on| on.url == station.url) {
        let (word, _) = super::controls::play_word(app.player.state());
        Entry::Action(word.to_string(), Box::new(Doing::Toggle))
    } else {
        Entry::Action(tr!("abspielen").to_string(), Box::new(Doing::Play))
    };
    let kept = app.radio.as_ref().is_some_and(|r| r.keeps(station));
    let key = egui::Id::unique(("station-page-keep", &station.url));
    let keeping = if kept { removal_word(ui, key, true) } else { tr!("merken") };
    let mut chosen = None;
    super::podcast_col::action_groups(
        ui,
        width,
        vec![(tr!("hören"), vec![hearing]), (tr!("liste"), vec![Entry::Action(keeping.to_string(), Box::new(Doing::Keep))])],
        m,
        palette,
        &mut chosen,
    );
    *asked = match chosen {
        Some(Doing::Keep) if kept && !really(ui, key) => None,
        other => other,
    };
}

/// How many of those heard on the station the column names.
const HEARD_HERE: usize = 8;

/// „informationen" while the station names nobody it plays: that it gives no
/// artists to look up just now, what its stream says, and whom it was heard
/// playing before. What the show on now is stands in the programme, so this
/// column is the artists' alone.
fn nobody_named(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    let mut close = false;
    let station = app.on_air.as_ref().map(|s| s.name.clone()).unwrap_or_default();
    let said = app.aired.first().map(|a| a.said.clone());
    let before = app.heard_on_station(&station, HEARD_HERE);
    let kept: Vec<String> = app
        .radio
        .as_ref()
        .map(|r| {
            let mut artists: Vec<String> = Vec::new();
            for song in r.songs.iter().filter(|s| s.station == station && !s.artist.is_empty()) {
                if !artists.iter().any(|a| crate::db::sort_key(a) == crate::db::sort_key(&song.artist)) {
                    artists.push(song.artist.clone());
                }
            }
            artists
        })
        .unwrap_or_default();
    let mut look_up: Option<String> = None;
    ui.allocate_ui(Vec2::new(width, ui.available_height()), |ui| {
        ui.set_width(width);
        ui.vertical(|ui| {
            if side_heading(app, ui, Beside::Side(crate::gui::Fourth::Artist), tr!("informationen"), "", None, 0.0, m, palette).clicked() {
                close = true;
            }
            ui.add_space(HEAD_AIR);
            let said_here = if station.is_empty() {
                tr!("es läuft gerade kein sender")
            } else {
                tr!("der sender stellt gerade keine angaben zu künstler:innen bereit, darum steht hier noch nichts")
            };
            say(ui, width, said_here, Role::Content, palette.faint, m);
            if let Some(said) = said.as_deref().filter(|s| !s.is_empty()) {
                ui.add_space(BLOCK_AIR * 2.0);
                say(ui, width, tr!("der sender sagt gerade"), Role::Label, palette.heading(), m);
                paragraph(ui, width, said, Role::Content, palette.ink, m);
            }
            for (head, artists) in [(tr!("zuletzt hier gehört"), &before), (tr!("gemerkt von hier"), &kept)] {
                if artists.is_empty() {
                    continue;
                }
                ui.add_space(BLOCK_AIR * 2.0);
                say(ui, width, head, Role::Label, palette.heading(), m);
                for artist in artists.iter() {
                    if link_action(ui, width, &crate::gui::theme::lower(artist), m, palette) {
                        look_up = Some(artist.clone());
                    }
                }
            }
        });
    });
    if close {
        app.toggle_artist();
    }
    if let Some(artist) = look_up {
        app.about_artist(&artist);
    }
}

/// The station on the air in brief, at the foot of the stations in the narrow
/// window: its picture with the facts beside it, a few sentences from Wikipedia
/// or its own, then its links.
fn station_brief(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    let Some(station) = app.station_looked_at().or_else(|| app.on_air.clone()) else {
        return;
    };
    let known = Known::of(app, station.clone());

    ui.add_space(m.row);
    still_heading(ui, &station.name, "", m, palette);
    ui.add_space(HEAD_AIR);

    let inner = (width - m.marker_pad_x * 2.0).max(40.0);
    let side = STATION_PICTURE.min(inner / 3.0);
    let beside = (inner - side - BRIEF_GAP).max(40.0);
    let on_air = app.on_air.as_ref().is_some_and(|s| s.url == station.url);
    let show = app.show_on_now().filter(|_| on_air);
    let show = show.map(|show| text::paragraph(ui, &show, Role::Content, palette.ink, beside));
    let facts = text::prose(ui, &known.facts(), Role::Label, palette.faint, beside);
    let above = show.as_ref().map_or(0.0, |g| head_to_facts(g, &facts, m));
    let height = side.max(above + facts.size().y);
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let left = content_rect(area, m).left();
    let picture = Rect::from_min_size(egui::pos2(left, area.top()), Vec2::splat(side));
    station_picture(app, ui, picture, palette, &station);
    let at = egui::pos2(left + side + BRIEF_GAP, area.top());
    if let Some(show) = show {
        ui.painter().galley(at, show, palette.ink);
    }
    ui.painter().galley(at + Vec2::new(0.0, above), facts, palette.faint);
    let mut asked = None;
    ui.add_space(BLOCK_AIR * 2.0);
    doings(app, ui, width, &station, m, palette, &mut asked);
    if let Some(doing) = asked {
        doing.done(app, &station);
    }

    known.words(ui, width, BRIEF_CHARS, m, palette);
    if let Some(url) = known.links(ui, width, m, palette) {
        if !crate::lastfm::open_in_browser(&url) {
            app.set_status(tr!("der browser liess sich nicht öffnen"));
        }
    }
}

/// How many shows of the programme are shown, the one on now among them.
const PROGRAMME_AHEAD: usize = 4;

/// How big the station's picture is on its page with the facts beside it:
/// small enough for what is known of it to stand there.
const STATION_PAGE_PICTURE: f32 = 88.0;

/// How far below the top of what heads the facts — the station's name, the
/// show on now — the facts' galley starts: so that the baselines of the
/// head's last line and the facts' first are a heading's line step apart, as
/// a record's name and the line under it are in the music.
fn head_to_facts(head: &egui::Galley, facts: &egui::Galley, m: Metrics) -> f32 {
    let step = m.row * crate::gui::theme::head_line();
    (text::last_baseline(head) + step - text::baseline(facts)).max(head.size().y)
}
/// How big the station's picture is beside its name.
const STATION_PICTURE: f32 = 56.0;
/// Between the picture and the words beside it.
const BRIEF_GAP: f32 = 12.0;
/// How much of an article the brief keeps.
const BRIEF_CHARS: usize = 280;

/// The first sentences of `text`, as many as fit in about `most` characters,
/// and at least the first — cut at a word, with, if even that is too long.
fn brief(text: &str, most: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= most {
        return text.to_string();
    }
    let mut kept = String::new();
    for sentence in text.split_inclusive(". ") {
        if !kept.is_empty() && kept.chars().count() + sentence.chars().count() > most {
            break;
        }
        kept.push_str(sentence);
    }
    let kept = kept.trim_end().to_string();
    if kept.chars().count() <= most + most / 3 {
        return kept;
    }
    let mut cut: String = kept.chars().take(most).collect();
    if let Some(at) = cut.rfind(' ') {
        cut.truncate(at);
    }
    format!("{}…", cut.trim_end_matches([',', ';', ':']))
}

/// A station's picture as the covers are drawn, once it has been fetched;
/// until then the blank tile with its initial. Held in the window's memory
/// by station and by how it is drawn, not in the covers' cache, whose one
/// picture of what plays the header has at another size.
fn station_picture(app: &GuiApp, ui: &Ui, rect: Rect, palette: &Palette, station: &crate::radio::Station) {
    match crate::radio::picture_path(station) {
        Some(path) => picture_at(app, ui, rect, palette, &path, &station.name),
        None => crate::gui::covers::blank(ui, rect, &station.name, palette, false),
    }
}

/// The picture at `path` as the covers are drawn, held by where it lies —
/// a better one found later (the station's own page, the show on now) is
/// another — or the blank tile with `name`'s initial until it can
/// be read.
pub(super) fn picture_at(app: &GuiApp, ui: &Ui, rect: Rect, palette: &Palette, path: &std::path::Path, name: &str) {
    picture_top(app, ui, rect, rect.height(), palette, path, name);
}

/// As [`picture_at`], cut from below to `tall`: the square `rect` screened
/// as it would be whole, and only its top that high painted — what stands
/// under it takes the rest, the picture's top where it would be.
#[allow(clippy::too_many_arguments)]
pub(super) fn picture_top(app: &GuiApp, ui: &Ui, rect: Rect, tall: f32, palette: &Palette, path: &std::path::Path, name: &str) {
    let shown = (tall / rect.height().max(1.0)).clamp(0.0, 1.0);
    let cut = Rect::from_min_size(rect.min, Vec2::new(rect.width(), rect.height() * shown));
    let dithered = app.config.ui.cover_dither;
    let grain = crate::gui::dither::grain_for(rect.width(), ui.ctx().pixels_per_point(), app.config.ui.picture_fineness());
    let pixels = (rect.width() * ui.ctx().pixels_per_point()).round() as u32;
    let method = crate::gui::dither::Look::of(&app.config.ui);
    let negative = palette.screens_negative();
    let generation = PICTURES_GENERATION.load(std::sync::atomic::Ordering::Relaxed);
    let id = egui::Id::unique(("station-picture", path, grain, dithered, format!("{method:?}"), negative, generation));
    let mut held = held_texture(id).map(Some);
    if held.is_none() {
        let loaded = decoded_picture(ui.ctx(), path).map(|decoded| {
            let image = if dithered {
                crate::gui::covers::screened(&decoded, grain, pixels, method, negative)
            } else {
                let rgba = decoded.to_rgba8();
                egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw())
            };
            let options = if dithered { egui::TextureOptions::NEAREST } else { egui::TextureOptions::LINEAR };
            ui.ctx().load_texture("station-picture", image, options)
        });
        if let Some(handle) = &loaded {
            keep_texture(id, handle.clone());
        }
        held = Some(loaded);
    }
    match held.flatten() {
        Some(handle) => {
            let tint = if dithered { palette.dots() } else { Color32::WHITE };
            if dithered {
                crate::gui::covers::halftone_ground(ui, cut, palette);
            }
            let under = if dithered { palette.tones_under(tint, method.tones) } else { Vec::new() };
            crate::gui::covers::paint_screened_top(ui, cut, shown, MARKER_RADIUS, handle.id(), &under, tint);
        }
        None => crate::gui::covers::blank(ui, cut, name, palette, false),
    }
}

/// A picture as wide as `width`, as tall as its shape asks — screened as the
/// rest are. Room is kept for nothing until it is decoded; one too small to be
/// more than a mark is left out.
///
/// At most `width` wide and `most_tall` high, in its own proportions: one
/// taller than that is narrower, never squeezed; one that would come out under
/// a few points wide is left out.
pub(super) fn wide_picture(app: &GuiApp, ui: &mut Ui, width: f32, most_tall: f32, palette: &Palette, path: &std::path::Path) {
    let Some(decoded) = decoded_picture(ui.ctx(), path) else { return };
    if decoded.width() < 32 || decoded.height() < 32 {
        return;
    }
    let tall_per_wide = decoded.height() as f32 / decoded.width() as f32;
    let (width, height) = if width * tall_per_wide > most_tall { (most_tall / tall_per_wide, most_tall) } else { (width, width * tall_per_wide) };
    if width < PICTURE_LEAST {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let dithered = app.config.ui.cover_dither;
    let grain = crate::gui::dither::grain_for(rect.width(), ui.ctx().pixels_per_point(), app.config.ui.picture_fineness());
    let pixels = (rect.width() * ui.ctx().pixels_per_point()).round() as u32;
    let method = crate::gui::dither::Look::of(&app.config.ui);
    let negative = palette.screens_negative();
    let generation = PICTURES_GENERATION.load(std::sync::atomic::Ordering::Relaxed);
    let id = egui::Id::unique(("wide-picture", path, grain, dithered, format!("{method:?}"), negative, generation));
    let fresh = held_texture(id).or_else(|| {
        let image = if dithered {
            let tall = (grain as f32 * height / width).round() as u32;
            screened_later(ui.ctx(), id, move || crate::gui::covers::screened_wide(&decoded, grain, tall, pixels, method, negative))?
        } else {
            let rgba = decoded.to_rgba8();
            egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw())
        };
        let options = if dithered { egui::TextureOptions::NEAREST } else { egui::TextureOptions::LINEAR };
        let handle = ui.ctx().load_texture("wide-picture", image, options);
        keep_texture(id, handle.clone());
        Some(handle)
    });
    if let Some(handle) = &fresh {
        LAST_WIDE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(path.to_path_buf(), (handle.clone(), std::time::Instant::now()));
    }
    let Some(handle) = fresh.or_else(|| LAST_WIDE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|last| last.get(path)).map(|(h, _)| h.clone())) else {
        if dithered {
            crate::gui::covers::halftone_ground(ui, rect, palette);
        }
        return;
    };
    let tint = if dithered { palette.dots() } else { Color32::WHITE };
    if dithered {
        crate::gui::covers::halftone_ground(ui, rect, palette);
    }
    let under = if dithered { palette.tones_under(tint, method.tones) } else { Vec::new() };
    crate::gui::covers::paint_screened(ui, rect, MARKER_RADIUS, handle.id(), &under, tint);
}

/// The last wide picture shown of each file, to stand in while the one for
/// a new size or look is screened, and when it was shown.
static LAST_WIDE: std::sync::Mutex<Option<std::collections::HashMap<std::path::PathBuf, (egui::TextureHandle, std::time::Instant)>>> = std::sync::Mutex::new(None);

/// What the screening thread made, by what it was made for: `None` while it
/// is under way.
static SCREENED: std::sync::Mutex<Option<std::collections::HashMap<egui::Id, Option<egui::ColorImage>>>> = std::sync::Mutex::new(None);

/// When each was last asked for: one no longer asked for by the time the
/// thread comes to it — a column sliding open asks at every step of the
/// grain — is not screened at all.
static WANTED: std::sync::Mutex<Option<std::collections::HashMap<egui::Id, std::time::Instant>>> = std::sync::Mutex::new(None);

/// How long ago a picture may last have been asked for and still be screened.
const STILL_WANTED: std::time::Duration = std::time::Duration::from_millis(250);

/// One picture to screen, on the screening thread.
type ScreenJob = Box<dyn FnOnce() + Send>;

/// The thread that screens the wide pictures, started at the first.
static SCREENER: std::sync::Mutex<Option<std::sync::mpsc::Sender<ScreenJob>>> = std::sync::Mutex::new(None);

/// The picture made for `id` by `make`, once the screening thread has made it:
/// asked for the first time, it is handed to the thread and `None` comes back
/// until it is done, the window then drawn again.
pub(super) fn screened_later(
    ctx: &egui::Context,
    id: egui::Id,
    make: impl FnOnce() -> egui::ColorImage + Send + 'static,
) -> Option<egui::ColorImage> {
    let mut wanted = WANTED.lock().unwrap_or_else(|e| e.into_inner());
    let asked = wanted.get_or_insert_with(Default::default);
    asked.insert(id, std::time::Instant::now());
    asked.retain(|_, at| at.elapsed() < STILL_WANTED * 40);
    drop(wanted);
    {
        let mut screened = SCREENED.lock().unwrap_or_else(|e| e.into_inner());
        let known = screened.get_or_insert_with(Default::default);
        match known.get(&id) {
            Some(Some(_)) => return known.remove(&id).flatten(),
            Some(None) => return None,
            None => {
                known.insert(id, None);
            }
        }
    }
    let ctx = ctx.clone();
    let job: ScreenJob = Box::new(move || {
        let still_wanted = WANTED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|w| w.get(&id)).is_some_and(|at| at.elapsed() < STILL_WANTED);
        let mut screened = SCREENED.lock().unwrap_or_else(|e| e.into_inner());
        if !still_wanted {
            if let Some(known) = screened.as_mut() {
                known.remove(&id);
            }
            ctx.request_repaint();
            return;
        }
        drop(screened);
        let image = make();
        SCREENED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(id, Some(image));
        ctx.request_repaint();
    });
    let mut sender = SCREENER.lock().unwrap_or_else(|e| e.into_inner());
    let send = sender.get_or_insert_with(|| {
        let (send, take) = std::sync::mpsc::channel::<ScreenJob>();
        std::thread::Builder::new()
            .name("kessler-screen".into())
            .spawn(move || {
                for job in take {
                    job();
                }
            })
            .ok();
        send
    });
    let _ = send.send(job);
    None
}

/// The narrowest a picture is shown, in points: narrower, it is a sliver.
const PICTURE_LEAST: f32 = 32.0;

/// How big a picture is kept once decoded, on its longer side: twice the
/// largest it is shown at, enough for a Retina screen.
const PICTURE_KEPT: u32 = 512;

/// How long a picture not found waits before it is looked for again, at
/// first: each time the file is still as it was, the wait doubles, up to
/// [`PICTURE_AGAIN_MOST_SECS`]. A picture being fetched turns up within the
/// first few looks; one that is not there at all — a station without a
/// logo — would otherwise wake the window every two seconds for good.
const PICTURE_AGAIN_SECS: u64 = 2;
const PICTURE_AGAIN_MOST_SECS: u64 = 64;

/// How long a picture's texture, or the picture decoded, is kept once nothing
/// draws it. Until then every one was kept for good — every episode's own
/// picture, every picture in the notes, at every size and every look it had
/// been shown in — so scrolling through the podcasts only ever grew.
const PICTURE_UNUSED_SECS: u64 = 30;

/// The pictures' textures, by what they were made for, and when each was
/// last drawn.
static TEXTURES: std::sync::Mutex<Option<std::collections::HashMap<egui::Id, (egui::TextureHandle, std::time::Instant)>>> = std::sync::Mutex::new(None);

/// When the pictures were last looked through for ones not drawn.
static PRUNED_AT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// The texture made for `id`, if there is one — drawn now, so kept.
fn held_texture(id: egui::Id) -> Option<egui::TextureHandle> {
    prune_pictures();
    let mut textures = TEXTURES.lock().unwrap_or_else(|e| e.into_inner());
    let (handle, used) = textures.get_or_insert_with(Default::default).get_mut(&id)?;
    *used = std::time::Instant::now();
    Some(handle.clone())
}

/// Keep the texture made for `id`.
fn keep_texture(id: egui::Id, handle: egui::TextureHandle) {
    TEXTURES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(id, (handle, std::time::Instant::now()));
}

/// Let go of the textures and the decoded pictures nothing has drawn for
/// [`PICTURE_UNUSED_SECS`] — looked through every few seconds, not every
/// frame. A texture let go of is freed with its last handle.
fn prune_pictures() {
    let now = std::time::Instant::now();
    {
        let mut at = PRUNED_AT.lock().unwrap_or_else(|e| e.into_inner());
        if at.is_some_and(|at| now.duration_since(at).as_secs() < 5) {
            return;
        }
        *at = Some(now);
    }
    let unused = |used: std::time::Instant| now.duration_since(used).as_secs() >= PICTURE_UNUSED_SECS;
    if let Some(textures) = TEXTURES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        textures.retain(|_, (_, used)| !unused(*used));
    }
    if let Some(decoded) = DECODED.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        decoded.retain(|_, d| !matches!(d, Decoding::Done(_, used) if unused(*used)));
    }
    if let Some(last) = LAST_WIDE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        last.retain(|_, (_, used)| !unused(*used));
    }
}

/// A picture file decoded, or being decoded, or found missing.
enum Decoding {
    Under,
    /// Decoded, and when it was last asked for.
    Done(std::sync::Arc<image::DynamicImage>, std::time::Instant),
    Missing(Missed),
}

/// A picture not found: when it was last looked for, how long until the next
/// look, and how the file stood then — read again only once that changed.
#[derive(Clone, Copy)]
struct Missed {
    at: std::time::Instant,
    wait: u64,
    file: Option<FileStamp>,
}

/// A file's length and when it was last written, or nothing where there is
/// no file.
type FileStamp = (u64, Option<std::time::SystemTime>);

fn file_stamp(path: &std::path::Path) -> Option<FileStamp> {
    std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()))
}

impl Missed {
    fn now(path: &std::path::Path) -> Self {
        Missed { at: std::time::Instant::now(), wait: PICTURE_AGAIN_SECS, file: file_stamp(path) }
    }

    /// Looked at again with the file unchanged: wait twice as long.
    fn again(self) -> Self {
        Missed { at: std::time::Instant::now(), wait: (self.wait * 2).min(PICTURE_AGAIN_MOST_SECS), file: self.file }
    }
}

/// The pictures decoded so far, by their file.
static DECODED: std::sync::Mutex<Option<std::collections::HashMap<std::path::PathBuf, Decoding>>> = std::sync::Mutex::new(None);

/// The picture at `path`, decoded and made small on a thread of its own —
/// `None` while that is under way (the window is drawn again when it is
/// done) or where there is no picture, looked for again in a while.
pub(super) fn decoded_picture(ctx: &egui::Context, path: &std::path::Path) -> Option<std::sync::Arc<image::DynamicImage>> {
    let mut decoded = DECODED.lock().unwrap_or_else(|e| e.into_inner());
    let known = decoded.get_or_insert_with(Default::default);
    match known.get_mut(path) {
        Some(Decoding::Done(image, used)) => {
            *used = std::time::Instant::now();
            return Some(image.clone());
        }
        Some(Decoding::Under) => return None,
        Some(Decoding::Missing(missed)) => {
            let due = missed.at.elapsed().as_secs() >= missed.wait;
            let changed = due && file_stamp(path) != missed.file;
            if !changed {
                if due {
                    *missed = missed.again();
                }
                let left = missed.wait.saturating_sub(missed.at.elapsed().as_secs()).max(1);
                ctx.request_repaint_after(std::time::Duration::from_secs(left));
                return None;
            }
        }
        None => {}
    }
    known.insert(path.to_path_buf(), Decoding::Under);
    drop(decoded);
    decode_later(path.to_path_buf(), ctx.clone());
    None
}

/// How many pictures are decoded at once. Each was given a thread of its own
/// until then, all at once: thirty podcasts' pictures of three thousand points
/// a side, each 36 mb while it is decoded, opened the podcasts at 650 mb, and
/// the memory stayed taken after.
const DECODERS: usize = 2;

/// The pictures waiting to be decoded.
static TO_DECODE: std::sync::Mutex<Option<std::sync::mpsc::Sender<(std::path::PathBuf, egui::Context)>>> = std::sync::Mutex::new(None);

/// Decode `path` on one of the [`DECODERS`], made small, and draw again.
fn decode_later(path: std::path::PathBuf, ctx: egui::Context) {
    let mut sender = TO_DECODE.lock().unwrap_or_else(|e| e.into_inner());
    let send = sender.get_or_insert_with(|| {
        let (send, take) = std::sync::mpsc::channel::<(std::path::PathBuf, egui::Context)>();
        let take = std::sync::Arc::new(std::sync::Mutex::new(take));
        for _ in 0..DECODERS {
            let take = std::sync::Arc::clone(&take);
            std::thread::spawn(move || loop {
                let next = take.lock().unwrap_or_else(|e| e.into_inner()).recv();
                let Ok((path, ctx)) = next else { return };
                decode_now(path, &ctx);
            });
        }
        send
    });
    let _ = send.send((path, ctx));
}

/// Decode `path`, made small, and keep it.
fn decode_now(path: std::path::PathBuf, ctx: &egui::Context) {
    let mut bytes = std::fs::read(&path).ok();
    if let Some(read) = &bytes {
        let podcasts = path.parent().and_then(|p| p.file_name()).is_some_and(|n| n == "podcast-art");
        if podcasts {
            if let Some(small) = crate::podcast::small_picture(read) {
                let part = path.with_extension("part");
                if std::fs::write(&part, &small).is_ok() && std::fs::rename(&part, &path).is_ok() {
                    bytes = Some(small);
                }
            }
        }
    }
    let image = bytes.and_then(|bytes| image::load_from_memory(&bytes).ok()).map(|image| {
        if image.width().max(image.height()) > PICTURE_KEPT {
            image.thumbnail(PICTURE_KEPT, PICTURE_KEPT)
        } else {
            image
        }
    });
    let said = match image {
        Some(image) => Decoding::Done(std::sync::Arc::new(image), std::time::Instant::now()),
        None => Decoding::Missing(Missed::now(&path)),
    };
    DECODED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(path, said);
    ctx.request_repaint();
}

/// One picture decoded let go of, so it is read again: the file was written
/// anew under the same name.
pub(super) fn forget_decoded(path: &std::path::Path) {
    if let Some(decoded) = DECODED.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        decoded.remove(path);
    }
}

/// Every picture decoded let go of, so they are read again — after the
/// podcasts' pictures were fetched anew.
pub(in crate::gui) fn forget_decoded_pictures() {
    *DECODED.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *TEXTURES.lock().unwrap_or_else(|e| e.into_inner()) = None;
    PICTURES_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Counted up as the pictures are let go of, so the textures made of the
/// old ones are not asked for again.
static PICTURES_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The row about to be drawn, for asking whether the pointer is on it —
/// half a point in at the top and the foot, so where two rows meet the
/// pointer is on one of them, not on both.
pub(super) fn row_ahead(ui: &Ui, width: f32, m: Metrics) -> Rect {
    Rect::from_min_size(ui.cursor().min + Vec2::new(0.0, 0.5), Vec2::new(width, (m.row - 1.0).max(1.0)))
}

/// The pointer turns into a hand over the action word at a row's end —
/// „merken", „entfernen" — so it reads as something to press, as the words
/// in the heads do. Only while the word is offered (`offered`), not where
/// the row's end says something that does nothing, like „gemerkt".
pub(super) fn point_at_word(ui: &Ui, response: &Response, word: &str, offered: bool, m: Metrics, palette: &Palette) {
    if !offered || word.is_empty() {
        return;
    }
    let word_width = text::line(ui, word, Role::Label, palette.mid).size().x;
    if response.hover_pos().is_some_and(|at| at.x >= content_rect(response.rect, m).right() - word_width - 6.0) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// How long „wirklich?" waits for the second click, in seconds.
const REALLY_SECS: f64 = 4.0;

/// The row whose „entfernen" was clicked once, and when.
fn really_id() -> egui::Id {
    egui::Id::unique("remove-really")
}

/// The word at the end of a row that can be taken out: „entfernen" under the
/// pointer, and „wirklich?" once it has been clicked — a station kept or a
/// podcast followed went with one stray click. Off the row, the question is
/// let go of. `key` tells the row from every other.
pub(super) fn removal_word(ui: &Ui, key: egui::Id, over: bool) -> &'static str {
    let asked = ui.data(|d| d.get_temp::<(egui::Id, f64)>(really_id()));
    let now = ui.input(|i| i.time);
    match asked {
        Some((asked, at)) if asked == key && over && now - at < REALLY_SECS => tr!("wirklich?"),
        Some((asked, _)) if asked == key => {
            ui.data_mut(|d| d.remove::<(egui::Id, f64)>(really_id()));
            if over { tr!("entfernen") } else { "" }
        }
        _ if over => tr!("entfernen"),
        _ => "",
    }
}

/// A click on „entfernen": the first asks („wirklich?"), the second, while it
/// is asked, does it. True when it is to be done.
pub(super) fn really(ui: &Ui, key: egui::Id) -> bool {
    let now = ui.input(|i| i.time);
    let asked = ui.data(|d| d.get_temp::<(egui::Id, f64)>(really_id()));
    if asked.is_some_and(|(asked, at)| asked == key && now - at < REALLY_SECS) {
        ui.data_mut(|d| d.remove::<(egui::Id, f64)>(really_id()));
        return true;
    }
    ui.data_mut(|d| d.insert_temp(really_id(), (key, now)));
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(REALLY_SECS));
    false
}

/// Whether a click on a row landed on the word at its end.
pub(super) fn on_the_word(ui: &Ui, response: &Response, word: &str, m: Metrics, palette: &Palette) -> bool {
    if word.is_empty() {
        return false;
    }
    let word_width = text::line(ui, word, Role::Label, palette.mid).size().x;
    response
        .interact_pointer_pos()
        .is_some_and(|at| at.x >= content_rect(response.rect, m).right() - word_width - 6.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_brief_keeps_whole_sentences() {
        let text = "NTS is a radio station. It broadcasts from London. It began in 2011 in Dalston.";
        assert_eq!(brief(text, 200), text);
        assert_eq!(brief(text, 60), "NTS is a radio station. It broadcasts from London.");
        assert_eq!(brief(text, 10), "NTS is a…");
    }

    /// Who sings stands beside a short title and under a long one, and the
    /// arrow of the row that plays counts as part of the title.
    #[test]
    fn who_sings_stands_beside_the_title_where_both_fit() {
        let ctx = egui::Context::default();
        crate::gui::theme::install_fonts(&ctx, None, None, None, None, 1.0);
        ctx.run_ui(Default::default(), |ui| {
            let m = Metrics::for_size(1440.0, 900.0);
            let who = [("guster", Color32::WHITE)];
            let fits = |width: f32, title: &str, playing: bool| {
                fits_beside(ui, width, 40.0, title, &who, RowState { playing, ..RowState::default() }, m)
            };
            assert!(fits(380.0, "the elevator", true));
            assert!(!fits(380.0, "concerto for piano and orchestra no. 2 in c minor, op. 18", false));
            let least = |playing| (1..400).find(|w| fits(*w as f32, "the elevator", playing)).expect("it fits somewhere");
            assert!(least(true) > least(false));
        })
        .textures_delta
        .clear();
    }
}
