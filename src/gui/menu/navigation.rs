//! „navigationsdarstellung", under „darstellung": where the filters stand, as
//! small windows side by side with a name under each, to be clicked.

use eframe::egui::{self, Color32, Rect, Sense, Ui, Vec2};

use super::super::text;
use super::super::theme::{self, Palette, Role};
use super::super::GuiApp;
use crate::config::UiConfig;
use super::pages::{name_below, tile_keys, tile_name, TILES_APART};
use super::{explanation, heading, row_height};

/// How tall a window stands for its width.
const TALL: f32 = 0.82;
/// Its margin all round.
const PAD: f32 = 10.0;
/// The size its words are set in, and from one of its rows to the next.
const WORDS: f32 = 8.0;
const ROW: f32 = 11.5;
/// The air between two blocks of rows, and between its two columns.
const AIR: f32 = 6.0;
const BETWEEN: f32 = 10.0;

/// How many windows stand side by side.
const ACROSS: usize = 2;

/// Where the filters stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Between the column's head and the names.
    OverTheNames,
    /// Over the column's head, which stays at the top as they scroll away.
    OverTheHead,
    /// In a column of their own.
    Apart,
}

impl Place {
    const ALL: [Self; 3] = [Self::OverTheNames, Self::OverTheHead, Self::Apart];

    fn of(ui: &UiConfig) -> Self {
        match (ui.filters_apart, ui.filters_over_head) {
            (true, _) => Self::Apart,
            (false, true) => Self::OverTheHead,
            (false, false) => Self::OverTheNames,
        }
    }

    fn keep(self, ui: &mut UiConfig) {
        ui.filters_apart = self == Self::Apart;
        ui.filters_over_head = self == Self::OverTheHead;
    }

    fn said(self) -> &'static str {
        match self {
            Self::OverTheNames => tr!("über den künstler:innen"),
            Self::OverTheHead => tr!("über der überschrift"),
            Self::Apart => tr!("als eigene spalte"),
        }
    }
}

/// The filters over the names, over their head, or in a column of their own
/// (`[ui] filters_over_head`, `filters_apart`).
pub(super) fn navigation_section(app: &mut GuiApp, ui: &mut Ui, palette: &Palette) {
    heading(ui, tr!("navigationsdarstellung"), palette);
    ui.add_space(TILES_APART / 2.0);
    let room = ui.available_width();
    let wide = (room - TILES_APART) / ACROSS as f32;
    let tall = (wide * TALL).round();
    let now = Place::of(&app.config.ui);
    let mut picked = None;
    for (n, places) in Place::ALL.chunks(ACROSS).enumerate() {
        if n > 0 {
            ui.add_space(TILES_APART);
        }
        let names: Vec<Vec<String>> = places.iter().map(|place| name_lines(ui, place.said(), wide)).collect();
        let further = names.iter().map(Vec::len).max().unwrap_or(1).saturating_sub(1) as f32 * name_pitch();
        let (whole, _) = ui.allocate_exact_size(Vec2::new(room, tall + name_below(ui) + further), Sense::hover());
        for (column, &place) in places.iter().enumerate() {
            let left = whole.left() + (wide + TILES_APART) * column as f32;
            let tile = Rect::from_min_size(egui::pos2(left, whole.top()), Vec2::new(wide, whole.height()));
            let response = ui.interact(tile, egui::Id::unique(("navigation-tile", place.said())), Sense::click());
            if tile_keys(app, ui, tile, &response, (column, places.len()), palette) {
                picked = Some(place);
            }
            let window = Rect::from_min_size(tile.min, Vec2::new(wide, tall));
            small_window(ui, window, place, palette);
            for (n, line) in names[column].iter().enumerate() {
                let corner = window.left_bottom() + Vec2::new(0.0, n as f32 * name_pitch());
                tile_name(ui, line, corner, place == now, response.hovered(), palette);
            }
        }
    }
    ui.add_space(TILES_APART / 2.0);
    if let Some(place) = picked.filter(|place| *place != now) {
        place.keep(&mut app.config.ui);
        app.save_config();
    }
    explanation(ui, tr!("über der überschrift rollen sie beim scrollen weg, und die überschrift bleibt oben stehen."), palette);
    explanation(ui, tr!("die eigene spalte (beta) braucht ein breites fenster. von dort gehen auch listen, warteschlange und die seitenspalten auf."), palette);
}

/// From one line of a name to the next: closer than two rows, so it reads as
/// one name, and with room for the line under the one in use.
fn name_pitch() -> f32 {
    (row_height() * 0.85).round()
}

/// A window's name in as many lines as it needs to stay under its window: in
/// a narrow menu the longer one would run into the one beside it.
fn name_lines(ui: &Ui, said: &str, wide: f32) -> Vec<String> {
    lines_of(said, |line| text::line(ui, line, Role::Content, Color32::WHITE).size().x <= wide)
}

/// `said` broken between words wherever a line no longer `fits`.
fn lines_of(said: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in said.split(' ') {
        let longer = lines.last().map(|line| format!("{line} {word}")).filter(|line| fits(line));
        match (lines.last_mut(), longer) {
            (Some(line), Some(longer)) => *line = longer,
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// A window of the music, small: the header, the first column as it stands
/// that way, and the records beside it.
fn small_window(ui: &Ui, window: Rect, place: Place, palette: &Palette) {
    let painter = ui.painter().with_clip_rect(window.intersect(ui.clip_rect()));
    painter.rect_filled(window, theme::MARKER_RADIUS, palette.field);
    let inside = window.shrink(PAD);

    let middle = inside.top() + 3.0;
    let field = Rect::from_min_size(inside.min, Vec2::new(inside.width() * 0.2, 6.0));
    painter.rect_filled(field, 1.0, palette.marked());
    painter.hline(field.right() + 8.0..=inside.right() - 16.0, middle, egui::Stroke::new(1.0, palette.rule));
    for dot in 0..3 {
        painter.circle_filled(egui::pos2(inside.right() - 1.0 - dot as f32 * 3.5, middle), 1.0, palette.mid);
    }

    let top = field.bottom() + AIR * 1.5;
    let wide = (inside.width() - BETWEEN) / 2.0;
    let columns = [0.0, wide + BETWEEN].map(|x| Rect::from_min_size(egui::pos2(inside.left() + x, top), Vec2::new(wide, inside.bottom() - top)));
    let write = |column: Rect, blocks: &[(&[&str], Color32)]| {
        let painter = painter.with_clip_rect(column.expand2(Vec2::new(0.0, PAD)).intersect(painter.clip_rect()));
        let mut y = column.top();
        for (words, colour) in blocks {
            for word in *words {
                painter.galley(egui::pos2(column.left(), y), text::line_sized(ui, word, Role::Content, WORDS, *colour), *colour);
                y += ROW;
            }
            y += AIR;
        }
    };

    let (head, view, name) = (palette.heading(), palette.mid, palette.ink);
    let chosen = format!("→ {}", tr!("alle alben"));
    const NAMES: [&str; 5] = ["atlas", "kolibri", "nordlicht", "polar", "zephyr"];
    const RECORDS: [&str; 6] = ["anti-ödipus", "atmosphären", "heterotopie", "membran", "resonanz", "rhizom"];
    let artists = format!("{} ↓", tr!("künstler:innen"));
    let filters = [&chosen, tr!("zuletzt hinzugefügt"), tr!("genres")];
    match place {
        Place::Apart => {
            let filters = [tr!("alle künstler:innen"), &chosen, tr!("zuletzt hinzugefügt"), tr!("genres")];
            let lists = [tr!("listen"), tr!("warteschlange")];
            let side = [tr!("informationen"), "equalizer"];
            write(columns[0], &[(&[tr!("navigation")], head), (&filters, view), (&lists, view), (&side, view)]);
        }
        Place::OverTheHead => write(columns[0], &[(&filters, view), (&[&artists], head), (&NAMES, name)]),
        Place::OverTheNames => write(columns[0], &[(&[&artists], head), (&filters, view), (&NAMES, name)]),
    }
    write(columns[1], &[(&[&format!("{} ↓", tr!("alle alben"))], head), (&RECORDS, name)]);
}

#[cfg(test)]
mod tests {
    use super::{lines_of, Place};
    use crate::config::Config;

    #[test]
    fn a_long_name_breaks_between_words() {
        let within = |most: usize| move |line: &str| line.chars().count() <= most;
        assert_eq!(lines_of("über den künstler:innen", within(40)), ["über den künstler:innen"]);
        assert_eq!(lines_of("über den künstler:innen", within(16)), ["über den", "künstler:innen"]);
        assert_eq!(lines_of("über den künstler:innen", within(5)), ["über", "den", "künstler:innen"]);
        assert_eq!(lines_of("アーティストの上", within(4)), ["アーティストの上"]);
    }

    /// The settings of a version that had this as a switch read as they were:
    /// on stays on, and without the key the filters stand over the names.
    #[test]
    fn an_older_config_keeps_where_the_filters_stand() {
        let read = |text: &str| toml::from_str::<Config>(text).unwrap().ui.filters_apart;
        assert!(read("[ui]\nfilters_apart = true\n"));
        assert!(!read("[ui]\nshow_genres = true\n"));
    }

    /// Each choice is read back as itself from what it writes, and a file that
    /// does not know the newer one stands where it did.
    #[test]
    fn every_place_is_kept_and_read_back() {
        for place in Place::ALL {
            let mut config = Config::default();
            place.keep(&mut config.ui);
            let read: Config = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
            assert_eq!(Place::of(&read.ui), place);
        }
        let of = |text: &str| Place::of(&toml::from_str::<Config>(text).unwrap().ui);
        assert_eq!(of("[ui]\nshow_genres = true\n"), Place::OverTheNames);
        assert_eq!(of("[ui]\nfilters_apart = false\n"), Place::OverTheNames);
        assert_eq!(of("[ui]\nfilters_apart = true\n"), Place::Apart);
    }
}
