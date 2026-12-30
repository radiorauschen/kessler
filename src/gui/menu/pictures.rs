//! How every picture is drawn, on a page of its own: one choice after the
//! other, each beside the test card drawn that way, so it is seen rather than
//! named. First whether they are screened, in one colour or as they are; only
//! screened are there rasters, a fineness and tones to choose; last the line
//! round them, which goes round every kind.

use eframe::egui::{self, Rect, Sense, Ui, Vec2};

use super::super::dither::{self, Look, Screen};
use super::super::theme::{self, Palette, Role};
use super::super::{covers, text, GuiApp};
use super::choices::{at_of, choices};
use super::pages::{name_below, tile_keys, tile_name, TILES_APART};
use super::{coarseness, heading, row_height, slider};

/// How big the card is beside each raster's name: small, so they are all seen
/// at once.
const SMALL: f32 = 56.0;
/// Between a raster's card and its name.
const SMALL_BESIDE: f32 = 8.0;
/// Between the rasters' two columns: closer than the tiles above, or the
/// longest name would run out of its own, and just so far that the plates
/// of two side by side do not run into each other.
const SMALL_APART: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Dots,
    Tinted,
    Original,
}

impl Style {
    const ALL: [Self; 3] = [Self::Dots, Self::Tinted, Self::Original];

    fn said(self) -> &'static str {
        match self {
            Self::Dots => tr!("gerastert"),
            Self::Tinted => crate::lang::t(Screen::Tinted.name()),
            Self::Original => tr!("im original"),
        }
    }

    fn of(ui: &crate::config::UiConfig) -> Self {
        if !ui.cover_dither {
            Self::Original
        } else if Screen::from_name(&ui.dither_method).has_dots() {
            Self::Dots
        } else {
            Self::Tinted
        }
    }

    /// Put into the settings. One colour is kept as a raster itself, so the
    /// raster there was is kept beside it, to come back to.
    fn store(self, ui: &mut crate::config::UiConfig) {
        let before = raster(ui).name().to_string();
        ui.cover_dither = self != Self::Original;
        ui.dither_method = if self == Self::Tinted { Screen::Tinted.name().to_string() } else { before.clone() };
        ui.raster_before = before;
    }
}

/// The raster the pictures have, or would have again.
fn raster(ui: &crate::config::UiConfig) -> Screen {
    let now = Screen::from_name(&ui.dither_method);
    let before = Screen::from_name(&ui.raster_before);
    match (now.has_dots(), before.has_dots()) {
        (true, _) => now,
        (false, true) => before,
        (false, false) => Screen::default(),
    }
}

/// What the row that opens the page says: how pictures are drawn and, screened,
/// by which raster too. A raster's name alone („zhou-fang") would not say what
/// it is one of. As on the iPhone.
pub(super) fn said(ui: &crate::config::UiConfig) -> String {
    match Style::of(ui) {
        Style::Dots => format!("{}, {}", tr!("raster"), crate::lang::t(raster(ui).name())),
        style => style.said().to_string(),
    }
}

pub(super) fn pictures_page(app: &mut GuiApp, ui: &mut Ui, palette: &Palette) {
    let style = Style::of(&app.config.ui);
    let dots = raster(&app.config.ui);

    heading(ui, tr!("stil"), palette);
    ui.add_space(4.0);
    let across = Style::ALL.len();
    let wide = ((ui.available_width() - TILES_APART * (across - 1) as f32) / across as f32).floor();
    let (whole, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), wide + name_below(ui)), Sense::hover());
    let mut picked = None;
    for (column, one) in Style::ALL.into_iter().enumerate() {
        let corner = egui::pos2(whole.left() + (wide + TILES_APART) * column as f32, whole.top());
        let tile = Rect::from_min_size(corner, Vec2::new(wide, whole.height()));
        let response = ui.interact(tile, ui.scope_id().with(("style", column)), Sense::click());
        if tile_keys(app, ui, tile, &response, (column, across), palette) {
            picked = Some(one);
        }
        let screen = match one {
            Style::Dots => Some(dots),
            Style::Tinted => Some(Screen::Tinted),
            Style::Original => None,
        };
        let picture = Rect::from_min_size(corner, Vec2::splat(wide));
        card(app, ui, picture, screen, palette);
        tile_name(ui, one.said(), picture.left_bottom(), one == style, response.hovered(), palette);
    }
    ui.add_space(row_height() / 2.0);
    if let Some(picked) = picked.filter(|picked| *picked != style) {
        picked.store(&mut app.config.ui);
        app.save_config();
    }

    if style == Style::Dots {
        rasters(app, ui, dots, palette);
    }

    const OUTLINES: [&str; 4] = ["aus", "zart", "tinte", "akzent"];
    let at = at_of(&OUTLINES, app.config.ui.picture_outline.as_str(), 0);
    if let Some(i) = choices(ui, tr!("umrandung"), &[tr!("aus"), tr!("zart"), tr!("tinte"), tr!("akzent")], at, palette) {
        app.config.ui.picture_outline = OUTLINES[i].to_string();
        app.save_config();
    }
}

/// What there is to choose while pictures are screened.
fn rasters(app: &mut GuiApp, ui: &mut Ui, chosen: Screen, palette: &Palette) {
    heading(ui, tr!("raster"), palette);
    ui.add_space(4.0);
    let offered: Vec<Screen> = Screen::ALL.into_iter().filter(|screen| screen.has_dots()).collect();
    let wide = ((ui.available_width() - SMALL_APART) / 2.0).floor();
    let mut picked = None;
    for pair in offered.chunks(2) {
        let (whole, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), SMALL), Sense::hover());
        for (column, &one) in pair.iter().enumerate() {
            let corner = egui::pos2(whole.left() + (wide + SMALL_APART) * column as f32, whole.top());
            let tile = Rect::from_min_size(corner, Vec2::new(wide, SMALL));
            let response = ui.interact(tile, ui.scope_id().with(("raster", one.name())), Sense::click());
            if tile_keys(app, ui, tile, &response, (column, pair.len()), palette) {
                picked = Some(one);
            }
            card(app, ui, Rect::from_min_size(corner, Vec2::splat(SMALL)), Some(one), palette);
            let line = text::row_line(ui, row_height(), Role::Content) - text::ink_height(ui, Role::Content) / 2.0;
            let name = egui::pos2(corner.x + SMALL + SMALL_BESIDE, tile.center().y - line);
            tile_name(ui, crate::lang::t(one.name()), name, one == chosen, response.hovered(), palette);
        }
        ui.add_space(TILES_APART);
    }
    if let Some(picked) = picked {
        app.config.ui.dither_method = picked.name().to_string();
        app.config.ui.raster_before = picked.name().to_string();
        app.save_config();
    }

    let fineness = app.config.ui.picture_fineness();
    let (moved, settled) = slider(ui, tr!("feinheit"), fineness, coarseness(fineness), palette);
    if let Some(moved) = moved {
        app.config.ui.dither_fineness = moved;
    }
    if settled {
        app.save_config();
    }
    let tones = app.config.ui.dither_tones.clamp(2, 4);
    if let Some(i) = choices(ui, tr!("töne"), &[tr!("zwei"), tr!("drei"), tr!("vier")], usize::from(tones) - 2, palette) {
        app.config.ui.dither_tones = i as u8 + 2;
        app.save_config();
    }
}

/// A picture made for looking at a screen with: a ground running from dark to
/// light, for the tones; a ball lit from the upper left, for a soft passage; a
/// flat triangle and a flat square, for slanted and straight edges. Drawn, not
/// shipped as a file — and so nobody's cover. In colour as most covers are, the
/// ball nearer the middle and the two flat shapes at its feet, left and right.
fn test_card() -> &'static image::DynamicImage {
    static PICTURE: std::sync::OnceLock<image::DynamicImage> = std::sync::OnceLock::new();
    PICTURE.get_or_init(|| {
        const SIDE: u32 = 400;
        type Colour = [f32; 3];
        let between = |a: Colour, b: Colour, t: f32| -> Colour { [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0)) };
        let colour_at = |x: f32, y: f32| -> Colour {
            if (0.60..=0.90).contains(&x) && (0.58..=0.88).contains(&y) {
                return [0.05, 0.27, 0.30];
            }
            let (top, left, right, foot) = ((0.27, 0.50), 0.08, 0.46, 0.88);
            if y <= foot && y >= top.1 {
                let down = (y - top.1) / (foot - top.1);
                if x >= top.0 - (top.0 - left) * down && x <= top.0 + (right - top.0) * down {
                    return [0.98, 0.85, 0.42];
                }
            }
            let (cx, cy, r) = (0.50, 0.40, 0.27);
            let (dx, dy) = ((x - cx) / r, (y - cy) / r);
            if dx * dx + dy * dy <= 1.0 {
                let dz = (1.0 - dx * dx - dy * dy).sqrt();
                let lit = (-0.45 * dx - 0.55 * dy + 0.70 * dz).max(0.0).powf(1.3);
                let body = between([0.22, 0.03, 0.12], [0.98, 0.42, 0.30], lit);
                return between(body, [1.0, 0.95, 0.88], (lit - 0.82) / 0.18);
            }
            between([0.08, 0.10, 0.30], [0.99, 0.78, 0.60], x * 0.45 + y * 0.55)
        };
        let picture = image::RgbImage::from_fn(SIDE, SIDE, |px, py| {
            let mut sum = [0.0f32; 3];
            for i in 0..3 {
                for j in 0..3 {
                    let x = (px as f32 + (i as f32 + 0.5) / 3.0) / SIDE as f32;
                    let y = (py as f32 + (j as f32 + 0.5) / 3.0) / SIDE as f32;
                    let colour = colour_at(x, y);
                    for (sum, part) in sum.iter_mut().zip(colour) {
                        *sum += part;
                    }
                }
            }
            image::Rgb(sum.map(|part| (part / 9.0 * 255.0).round().clamp(0.0, 255.0) as u8))
        });
        image::DynamicImage::ImageRgb8(picture)
    })
}

/// What a card was made for: screened, its grain, by what, in how many tones,
/// from the negative, and how many pixels wide.
type Made = (bool, u32, &'static str, u8, bool, u32);

/// The test card in `rect`, screened by `screen` as every picture would be, or
/// as it is without one.
fn card(app: &GuiApp, ui: &Ui, rect: Rect, screen: Option<Screen>, palette: &Palette) {
    let ppp = ui.ctx().pixels_per_point();
    let pixels = (rect.width() * ppp).round() as u32;
    let mut look = Look::of(&app.config.ui);
    if let Some(screen) = screen {
        look = Look { screen, tones: if screen.has_dots() { app.config.ui.dither_tones.clamp(2, 4) } else { 2 } };
    }
    let dithered = screen.is_some();
    let negative = dithered && palette.screens_negative();
    let grain = if dithered { dither::grain_for(rect.width(), ppp, app.config.ui.picture_fineness()) } else { pixels };
    let made: Made = (dithered, grain, screen.map_or("", Screen::name), look.tones, negative, pixels);
    let kept = ui.scope_id().with(("test-card", made.2, pixels));
    let texture = match ui.data(|d| d.get_temp::<(Made, egui::TextureHandle)>(kept)).filter(|(was, _)| *was == made) {
        Some((_, texture)) => texture,
        None => {
            let image = if dithered {
                covers::screened(test_card(), grain, pixels, look, negative)
            } else {
                let picture = image::imageops::thumbnail(&test_card().to_rgb8(), pixels, pixels);
                egui::ColorImage::from_rgb([pixels as usize; 2], picture.as_raw())
            };
            let options = if dithered { egui::TextureOptions::NEAREST } else { egui::TextureOptions::LINEAR };
            let texture = ui.ctx().load_texture("test-card", image, options);
            ui.data_mut(|d| d.insert_temp(kept, (made, texture.clone())));
            texture
        }
    };
    if dithered {
        covers::halftone_ground(ui, rect, palette);
        let under = palette.tones_under(palette.dots(), look.tones);
        covers::paint_screened(ui, rect, theme::MARKER_RADIUS, texture.id(), &under, palette.dots());
    } else {
        covers::paint_screened(ui, rect, theme::MARKER_RADIUS, texture.id(), &[], egui::Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_raster_comes_back_after_one_colour_and_the_original() {
        let mut ui = crate::config::UiConfig { dither_method: "atkinson".into(), ..Default::default() };
        assert_eq!(Style::of(&ui), Style::Dots);
        for style in [Style::Tinted, Style::Original, Style::Tinted, Style::Dots] {
            style.store(&mut ui);
            assert_eq!(Style::of(&ui), style);
            assert_eq!(raster(&ui), Screen::Atkinson);
        }
        assert_eq!(ui.dither_method, "atkinson");
    }

    #[test]
    fn the_row_names_the_style_and_then_the_raster() {
        let mut ui = crate::config::UiConfig::default();
        for screen in Screen::ALL.into_iter().filter(|screen| screen.has_dots()) {
            ui.dither_method = screen.name().into();
            assert_eq!(said(&ui), format!("raster, {}", screen.name()));
        }
        Style::Tinted.store(&mut ui);
        assert_eq!(said(&ui), "eingefärbt");
        Style::Original.store(&mut ui);
        assert_eq!(said(&ui), "im original");
    }
}
