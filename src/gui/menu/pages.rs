//! Pages of the menu: what one setting opens, with a look at what it does.
//!
//! Some settings cannot be told by a word — what a picture in the search field
//! looks like, how coarse a raster is, how the keys read in another order. They
//! have a page of their own in place of the tab's rows, with a preview at its
//! head that answers every row under it. The tabs stay where they are; `esc`,
//! `←` or a click on the page's name lead back to the row it was opened from.

use eframe::egui::{self, Rect, Sense, Ui, Vec2};

use super::super::library::FieldPicture;
use super::super::theme::{self, Palette, Role};
use super::super::{saver, text, GuiApp};
use super::choices::{at_of, choices, choices_under_heading, either};
use super::{heading, keyed, plate, row, row_height, set_in, toggle, with_menu_keys, Press, AN_AUS, HOVER_BLEED};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::gui) enum Page {
    Colours,
    Pictures,
    Field,
    Type,
    Header,
    Icon,
    Saver,
}

impl Page {
    pub(super) fn said(self) -> &'static str {
        match self {
            Self::Colours => tr!("farbschema"),
            Self::Pictures => tr!("bilder"),
            Self::Field => tr!("suchfeld"),
            Self::Type => tr!("schrift"),
            Self::Header => tr!("leiste oben"),
            Self::Icon => tr!("icon"),
            Self::Saver => tr!("bildschirmschoner"),
        }
    }
}

/// The row a page is opened from: what is set there now, and an arrow on.
pub(super) fn page_row(app: &mut GuiApp, ui: &mut Ui, page: Page, value: &str, palette: &Palette) {
    page_row_named(app, ui, page, page.said(), value, palette);
}

/// The same under a name of its own, where the page's stands over the row
/// already.
pub(super) fn page_row_named(app: &mut GuiApp, ui: &mut Ui, page: Page, label: &str, value: &str, palette: &Palette) {
    let response = row(ui, label, &format!("{value}  →"), true, palette);
    if response.clicked() {
        let typed = response.flags.contains(egui::response::Flags::FAKE_PRIMARY_CLICKED);
        app.menu_page = Some(page);
        with_menu_keys(ui.ctx(), |keys| {
            app.menu_page_from = keys.cursor;
            keys.cursor = typed.then_some(1);
            keys.follow = typed;
        });
        ui.ctx().request_repaint();
    }
}

/// Back from a page to the tab it belongs to, the keyboard on the row that
/// opened it. False where no page is open.
pub(in crate::gui) fn leave_page(app: &mut GuiApp, ctx: &egui::Context) -> bool {
    if app.menu_page.take().is_none() {
        return false;
    }
    let from = app.menu_page_from.take();
    with_menu_keys(ctx, |keys| {
        if keys.cursor.is_some() {
            keys.cursor = from;
            keys.follow = true;
        }
    });
    ctx.request_repaint();
    true
}

/// Lets go of what the previews keep once their page is shut: pictures on the
/// graphics card, and a scope each.
pub(super) fn tidy(app: &mut GuiApp) {
    if !app.menu_open {
        app.menu_page = None;
        app.menu_page_from = None;
    }
    if app.menu_page != Some(Page::Field) {
        app.field_previews = None;
    }
    if app.menu_page != Some(Page::Icon) {
        app.icon_previews = None;
    }
    if app.menu_page != Some(Page::Saver) {
        app.saver_preview = None;
    }
}

/// The open page, from its name down.
pub(super) fn page(app: &mut GuiApp, ui: &mut Ui, palette: &Palette, which: Page) {
    if page_head(ui, which, palette) {
        leave_page(app, ui.ctx());
        return;
    }
    ui.add_space(row_height() / 2.0);
    match which {
        Page::Colours => super::theme_list(app, ui, palette),
        Page::Pictures => super::pictures::pictures_page(app, ui, palette),
        Page::Field => field_page(app, ui, palette),
        Page::Type => {
            type_sample(ui, palette);
            super::type_rows(app, ui, palette);
        }
        Page::Header => header_page(app, ui, palette),
        Page::Icon => super::icons::icon_page(app, ui, palette),
        Page::Saver => saver_page(app, ui, palette),
    }
    if which == Page::Colours && app.theme.family() == theme::Theme::Eigenes.family() {
        ui.add_space(row_height() / 2.0);
        super::own_scheme(app, ui, palette);
    }
}

/// The page's name with the arrow back, level with the open tab beside it.
/// True when it was clicked.
fn page_head(ui: &mut Ui, which: Page, palette: &Palette) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_height()), Sense::click());
    let (on, press) = keyed(ui, rect, response.clicked());
    if on || response.hovered() {
        let ground = if on { palette.marked() } else { palette.hover };
        ui.painter().rect_filled(plate(rect), theme::ROW_RADIUS, ground);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let written_on = text::row_line(ui, row_height(), Role::Content);
    let mut x = rect.left();
    for (word, role, colour) in [("←", Role::Content, palette.mid), (which.said(), Role::ContentBold, palette.ink)] {
        let g = text::line(ui, word, role, colour);
        let at = egui::pos2(x, text::on_line(&g, rect.top(), written_on));
        x += g.size().x + 6.0;
        ui.painter().galley(at, g, colour);
    }
    response.clicked() || (on && press == Press::Act)
}

/// A preview's ground, as wide as the rows and `tall`, with half a row of air
/// under it.
fn preview_plate(ui: &mut Ui, tall: f32, palette: &Palette) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), tall), Sense::hover());
    ui.painter().rect_filled(rect, theme::ROW_RADIUS, palette.field);
    ui.add_space(row_height() / 2.0);
    rect
}

/// Between pictures side by side, and one above the other: their plates reach
/// [`HOVER_BLEED`] past them on every side and stay clear of each other.
pub(super) const TILES_APART: f32 = 16.0;

/// How far down from a tile's picture its name reaches, to the foot of a „g":
/// the tile ends there, and so the plate stands as far from the name below as
/// from the picture above and beside it.
pub(super) fn name_below(ui: &Ui) -> f32 {
    let probe = text::line(ui, "g", Role::Content, egui::Color32::WHITE);
    let foot = (probe.mesh_bounds.bottom() - text::baseline(&probe)).max(0.0);
    text::row_line(ui, row_height(), Role::Content) + foot
}

/// Every picture the search field can show, moving, each in a field as tall as
/// the real one; the last is the field with nothing in it.
fn field_page(app: &mut GuiApp, ui: &mut Ui, palette: &Palette) {
    let chosen = app.config.ui.field_spectrum.then(|| FieldPicture::from_name(&app.config.ui.field_picture));
    let offered: Vec<Option<FieldPicture>> = FieldPicture::ALL.into_iter().map(Some).chain(std::iter::once(None)).collect();
    let mut picked = None;
    let tall = super::super::library::field_height();
    let wide = (ui.available_width() - TILES_APART) / 2.0;
    let high = tall + name_below(ui);
    for pair in offered.chunks(2) {
        let (whole, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), high), Sense::hover());
        for (column, &picture) in pair.iter().enumerate() {
            let left = whole.left() + (wide + TILES_APART) * column as f32;
            let tile = Rect::from_min_size(egui::pos2(left, whole.top()), Vec2::new(wide, high));
            if field_tile(app, ui, tile, tall, picture, picture == chosen, column, palette) {
                picked = Some(picture);
            }
        }
        ui.add_space(TILES_APART);
    }
    if let Some(picture) = picked.filter(|p| *p != chosen) {
        app.config.ui.field_spectrum = picture.is_some();
        if let Some(picture) = picture {
            app.config.ui.field_picture = picture.name().to_string();
        }
        app.save_config();
    }
    if let Some(chosen) = chosen {
        rate_row(app, ui, chosen, palette);
    }
}

/// One of them: the field, so `tall`, and its name under it. True when it was
/// chosen.
#[allow(clippy::too_many_arguments)]
fn field_tile(app: &mut GuiApp, ui: &mut Ui, tile: Rect, tall: f32, picture: Option<FieldPicture>, chosen: bool, column: usize, palette: &Palette) -> bool {
    let response = ui.interact(tile, ui.scope_id().with(("field-tile", picture.map(FieldPicture::name))), Sense::click());
    let across = if picture.is_none() { column + 1 } else { 2 };
    let act = tile_keys(app, ui, tile, &response, (column, across), palette);
    let field = Rect::from_min_size(tile.min, Vec2::new(tile.width(), tall));
    ui.painter().rect_filled(field, theme::MARKER_RADIUS, palette.field);
    if let Some(picture) = picture {
        super::super::library::field_preview(app, ui, field, picture, palette);
    }
    let said = picture.map_or(tr!("nichts"), FieldPicture::said);
    tile_name(ui, said, field.left_bottom(), chosen, response.hovered(), palette);
    act
}

/// A tile among others, `at` of so many in its row: its plate under the
/// pointer or the keyboard, as far past it on every side, and the keys between
/// them. True when it is taken.
pub(super) fn tile_keys(app: &mut GuiApp, ui: &mut Ui, tile: Rect, response: &egui::Response, at: (usize, usize), palette: &Palette) -> bool {
    let (column, across) = at;
    let (on, press) = keyed(ui, tile, response.clicked());
    if on {
        with_menu_keys(ui.ctx(), |keys| {
            keys.slider_seen = true;
            match press {
                Press::Less if column > 0 => keys.cursor = keys.cursor.map(|at| at - 1),
                Press::More if column + 1 < across => keys.cursor = keys.cursor.map(|at| at + 1),
                _ => {}
            }
        });
        if column == 0 && press == Press::Less {
            if !leave_page(app, ui.ctx()) {
                with_menu_keys(ui.ctx(), |keys| {
                    if keys.tabbed {
                        (keys.on_tabs, keys.cursor) = (true, None);
                    }
                });
            }
            return false;
        }
    }
    if on || response.hovered() {
        let ground = if on { palette.marked() } else { palette.hover };
        ui.painter().rect_filled(tile.expand(HOVER_BLEED), theme::ROW_RADIUS, ground);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked() || (on && press == Press::Act)
}

/// A tile's name on a row's line from `corner` down, underlined on the one in
/// use, as answers side by side are.
pub(super) fn tile_name(ui: &Ui, said: &str, corner: egui::Pos2, chosen: bool, hovered: bool, palette: &Palette) {
    let colour = if chosen || hovered { palette.ink } else { palette.mid };
    let g = text::line(ui, said, Role::Content, colour);
    let at = egui::pos2(corner.x, text::on_line(&g, corner.y, text::row_line(ui, row_height(), Role::Content)));
    let (width, baseline) = (g.size().x, at.y + text::baseline(&g));
    ui.painter().galley(at, g, colour);
    if chosen {
        super::super::library::paint_underline(ui, at.x, width, baseline, text::ink_height(ui, Role::Content), colour);
    }
}

/// How often the picture in the field moves, against what it costs: each of
/// its frames is the whole window redrawn. The quiet ones share a rate; the
/// scope and the needles have their own.
fn rate_row(app: &mut GuiApp, ui: &mut Ui, picture: FieldPicture, palette: &Palette) {
    use super::super::library::{field_rate, meter_rate, EXPOSED_RATE, FIELD_RATES, METER_RATES, SECOND_RATE};
    match picture {
        FieldPicture::Scope => {
            const RATES: [u32; 5] = [SECOND_RATE, EXPOSED_RATE, 8, 12, 20];
            let words = [tr!("1, mit der uhr"), tr!("4, belichtet"), "8", "12", "20"];
            let at = at_of(&RATES, app.config.ui.scope_rate, RATES.len() - 1);
            if let Some(i) = choices(ui, tr!("bilder je sekunde"), &words, at, palette) {
                app.config.ui.scope_rate = RATES[i];
                app.save_config();
            }
        }
        FieldPicture::Meter => {
            let mut rates = METER_RATES;
            rates.reverse();
            let at = at_of(&rates, meter_rate(app.config.ui.meter_rate), 0);
            if let Some(i) = numbers(ui, tr!("schritte je sekunde"), &rates, at, palette) {
                app.config.ui.meter_rate = rates[i];
                app.save_config();
            }
        }
        _ => {
            let at = at_of(&FIELD_RATES, field_rate(app.config.ui.field_rate), 0);
            if let Some(i) = numbers(ui, tr!("schritte je sekunde"), &FIELD_RATES, at, palette) {
                app.config.ui.field_rate = FIELD_RATES[i];
                app.save_config();
            }
        }
    }
}

fn numbers(ui: &mut Ui, label: &str, all: &[u32], at: usize, palette: &Palette) -> Option<usize> {
    let words: Vec<String> = all.iter().map(u32::to_string).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    choices(ui, label, &words, at, palette)
}

/// A few lines as the lists set them: a head, the one playing, one that is
/// not, and the facts under them.
fn type_sample(ui: &mut Ui, palette: &Palette) {
    const PAD: f32 = 12.0;
    let tall = row_height();
    let plate = preview_plate(ui, tall * 4.0 + PAD * 2.0, palette);
    let facts = format!("2018{}jazz{}42 min", text::dot(), text::dot());
    let lines = [
        (tr!("künstler:innen"), Role::Label, palette.heading(), ""),
        (tr!("was gerade läuft"), Role::ContentBold, palette.accent, "4:33"),
        (tr!("schöne grüsse, 0 bis 9"), Role::Content, palette.ink, "12:08"),
        (facts.as_str(), Role::Label, palette.mid, ""),
    ];
    for (n, (words, role, colour, figures)) in lines.into_iter().enumerate() {
        let top = plate.top() + PAD + tall * n as f32;
        let line = text::row_line(ui, tall, role);
        let g = text::line_within(ui, words, role, colour, plate.width() - PAD * 2.0);
        let at = egui::pos2(plate.left() + PAD, text::on_line(&g, top, line));
        ui.painter().galley(at, g, colour);
        let g = text::line(ui, figures, Role::Figures, colour);
        let at = egui::pos2(plate.right() - PAD - g.size().x, text::on_line(&g, top, line));
        ui.painter().galley(at, g, colour);
    }
}

/// The line along the top: its keys as they are set here, then what stands
/// where in it.
fn header_page(app: &mut GuiApp, ui: &mut Ui, palette: &Palette) {
    let plate = preview_plate(ui, super::super::library::HEADER_PREVIEW_TALL, palette);
    super::super::library::header_preview(app, ui, plate, palette);
    const LOOKS: [&str; 3] = ["worte", "dreiecke", "zeichen"];
    let at = at_of(&LOOKS, app.config.ui.key_look.as_str(), 0);
    if let Some(i) = choices(ui, tr!("tasten"), &[tr!("worte"), tr!("dreiecke"), tr!("zeichen")], at, palette) {
        app.config.ui.key_look = LOOKS[i].to_string();
        super::super::library::note_key_look(LOOKS[i]);
        app.save_config();
    }
    if app.config.ui.podcasts {
        use super::super::library::TimelineLook;
        let at = at_of(&TimelineLook::ALL, TimelineLook::of(&app.config.ui), 0);
        if let Some(i) = choices(ui, tr!("zeitleiste"), &[tr!("striche"), tr!("kreise"), tr!("pfeil")], at, palette) {
            app.config.ui.timeline = TimelineLook::ALL[i].key().to_string();
            app.save_config();
        }
    }
    let in_queue = app.config.ui.modes_in_queue;
    if either(ui, tr!("wiederholen, mischen"), [tr!("in der leiste oben"), tr!("über der warteschlange")], in_queue, palette) {
        app.config.ui.modes_in_queue = !in_queue;
        app.save_config();
    }
    if !app.config.ui.modes_in_queue {
        set_in(ui, |ui| {
            let ios = app.config.ui.key_order == "wie ios";
            if either(ui, tr!("anordnung"), [tr!("kessler|reihenfolge"), tr!("wie ios")], ios, palette) {
                app.config.ui.key_order = if ios { "kessler" } else { "wie ios" }.to_string();
                super::super::library::note_key_order(&app.config.ui.key_order);
                app.save_config();
            }
        });
    }
    use super::super::library::PlayingAt;
    let places = PlayingAt::ALL.map(|place| crate::lang::t(place.name()));
    let at = at_of(&PlayingAt::ALL, PlayingAt::of(&app.config.ui), 0);
    if let Some(i) = choices(ui, tr!("was läuft"), &places, at, palette) {
        PlayingAt::ALL[i].store(&mut app.config.ui);
        app.save_config();
    }
    if cfg!(target_os = "macos") {
        const BUTTONS: [&str; 3] = ["system", "drei farben", "einfarbig"];
        let at = at_of(&BUTTONS, app.config.ui.window_buttons.as_str(), 0);
        if let Some(i) = choices(ui, tr!("fensterknöpfe"), &[tr!("system"), tr!("drei farben"), tr!("einfarbig")], at, palette) {
            app.config.ui.window_buttons = BUTTONS[i].to_string();
            app.save_config();
        }
    }
    if cfg!(target_os = "linux") {
        const BARS: [&str; 3] = ["system", "kreise", "ohne"];
        let at = at_of(&BARS, app.config.ui.window_bar.as_str(), 0);
        if let Some(i) = choices(ui, tr!("fensterleiste"), &[tr!("system"), tr!("kreise"), tr!("ohne")], at, palette) {
            app.config.ui.window_bar = BARS[i].to_string();
            app.save_config();
        }
        if BARS[at] == "kreise" {
            let three = app.config.ui.window_buttons == "drei farben";
            if either(ui, tr!("fensterknöpfe"), [tr!("einfarbig"), tr!("drei farben")], three, palette) {
                app.config.ui.window_buttons = if three { "einfarbig" } else { "drei farben" }.to_string();
                app.save_config();
            }
            let left = app.config.ui.window_circles_at == "links";
            if either(ui, tr!("knöpfe stehen"), [tr!("links"), tr!("rechts")], !left, palette) {
                app.config.ui.window_circles_at = if left { "rechts" } else { "links" }.to_string();
                app.save_config();
            }
        }
    }
}

/// How long the window waits before a screen saver that has just been
/// turned on starts.
const SAVER_FIRST: u32 = 5;

/// The screen saver in its tab: whether there is one, and only then the way to
/// its settings.
pub(super) fn saver_rows(app: &mut GuiApp, ui: &mut Ui, palette: &Palette) {
    let on = app.config.ui.saver_after != 0;
    if toggle(ui, tr!("bildschirmschoner"), on, AN_AUS, palette).clicked() {
        app.config.ui.saver_after = if on { 0 } else { SAVER_FIRST };
        app.save_config();
    }
    if on {
        let said = saver::said(&app.config.ui.saver_picture);
        set_in(ui, |ui| page_row_named(app, ui, Page::Saver, tr!("einstellungen"), said, palette));
    }
}

/// The screen saver as it will look, small, over what sets it.
fn saver_page(app: &mut GuiApp, ui: &mut Ui, palette: &Palette) {
    let plate = preview_plate(ui, (ui.available_width() * 0.5).round(), palette);
    saver::preview(app, ui, plate, palette);
    let after = app.config.ui.saver_after;
    let waits: Vec<u32> = saver::AFTER.iter().copied().filter(|m| *m != 0).collect();
    let words: Vec<String> = waits.iter().map(|m| tr!("{} min", m)).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if let Some(i) = choices(ui, tr!("startet nach"), &words, at_of(&waits, after, 0), palette) {
        app.config.ui.saver_after = waits[i];
        app.save_config();
    }
    if row(ui, "", tr!("jetzt zeigen"), true, palette).clicked() {
        let now = ui.input(|i| i.time);
        app.saver.show_now(now);
    }

    ui.add_space(row_height() / 2.0);
    heading(ui, tr!("zeigt"), palette);
    let pictures = saver::PICTURES;
    let at = at_of(&pictures, app.config.ui.saver_picture.as_str(), 0);
    if let Some(i) = choices_under_heading(ui, &pictures.map(saver::said), at, palette) {
        app.config.ui.saver_picture = pictures[i].to_string();
        app.save_config();
    }
    let words = pictures[at] == saver::WORDS;
    let scope = !words && pictures[at] != saver::DRAWINGS && FieldPicture::from_name(pictures[at]) == FieldPicture::Scope;
    if !(scope || words) {
        return;
    }
    ui.add_space(row_height() / 2.0);
    let ui_config = &mut app.config.ui;
    let mut changed = false;
    if scope && either(ui, tr!("wann"), [tr!("nur bei musik"), tr!("auch ohne musik")], ui_config.saver_silent, palette) {
        ui_config.saver_silent = !ui_config.saver_silent;
        changed = true;
    }
    let sizes = [tr!("klein"), tr!("mittel"), tr!("gross"), tr!("ganzes fenster")];
    if let Some(i) = choices(ui, tr!("grösse"), &sizes, usize::from(ui_config.saver_size), palette) {
        ui_config.saver_size = i as u8;
        changed = true;
    }
    if scope {
        let at = at_of(&saver::DOTS, ui_config.saver_dots.clamp(1, 3), 0);
        if let Some(i) = choices(ui, tr!("punkte"), &[tr!("fein"), tr!("mittel"), tr!("grob")], at, palette) {
            ui_config.saver_dots = saver::DOTS[i];
            changed = true;
        }
        let glows = [tr!("kurz"), tr!("mittel"), tr!("lang")];
        if let Some(i) = choices(ui, tr!("nachleuchten"), &glows, usize::from(ui_config.saver_glow), palette) {
            ui_config.saver_glow = i as u8;
            changed = true;
        }
        let strengths = [tr!("zart"), tr!("mittel"), tr!("kräftig")];
        if let Some(i) = choices(ui, tr!("deckkraft"), &strengths, usize::from(ui_config.saver_strength), palette) {
            ui_config.saver_strength = i as u8;
            changed = true;
        }
        let colours = [tr!("akzent"), tr!("wandernd"), tr!("verlauf")];
        if let Some(i) = choices(ui, tr!("farben"), &colours, usize::from(ui_config.saver_colours), palette) {
            ui_config.saver_colours = i as u8;
            changed = true;
        }
        ui.add_space(row_height() / 2.0);
        heading(ui, tr!("raster"), palette);
        let chosen = super::Screen::from_name(&ui_config.saver_dither_method);
        if let Some(method) = super::screen_list(ui, palette, chosen) {
            ui_config.saver_dither_method = method.name().to_string();
            changed = true;
        }
    }
    if changed {
        app.save_config();
    }
}
