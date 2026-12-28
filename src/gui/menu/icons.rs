//! The menu's page for the application's icon: each one there is, small, as
//! the system will show it, with its name beside it — as on the iPhone.

use std::sync::mpsc::{channel, Receiver};

use eframe::egui::{self, Color32, Rect, Sense, TextureHandle, Ui, Vec2};

use super::super::appicon::{self, Dress, Motif, Shape};
use super::super::theme::Palette;
use super::super::GuiApp;
use super::pages::{tile_keys, tile_name, TILES_APART};
use super::row_height;

/// How wide the tile of each stands, as on the iPhone's page.
const PICTURE: f32 = 56.0;
/// Between a tile and its name.
const BESIDE: f32 = 12.0;

/// What the pictures were drawn from: how many pixels across, the typeface
/// and the language the k is drawn in, and the colours of each.
type Drawn = (usize, Option<String>, crate::lang::Lang, Vec<Dress>);

/// The pictures on the page, drawn on a thread of their own — together they
/// take longer than a frame has — and kept while the page is open.
pub(in crate::gui) struct IconPreviews {
    from: Drawn,
    coming: Option<Receiver<Vec<Option<Vec<u8>>>>>,
    shown: Vec<Option<TextureHandle>>,
}

/// Every icon beside its name, two in a row.
pub(super) fn icon_page(app: &mut GuiApp, ui: &mut Ui, palette: &Palette) {
    let shape = Shape::here();
    let face = shape.face();
    let canvas = PICTURE / face.width();
    ready(app, ui, shape, canvas);
    let chosen = Motif::from_name(&app.config.ui.icon);
    let wide = (ui.available_width() - TILES_APART) / 2.0;
    let mut picked = None;
    for (down, pair) in Motif::offered().chunks(2).enumerate() {
        let (whole, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), PICTURE), Sense::hover());
        for (column, &motif) in pair.iter().enumerate() {
            let left = whole.left() + (wide + TILES_APART) * column as f32;
            let tile = Rect::from_min_size(egui::pos2(left, whole.top()), Vec2::new(wide, PICTURE));
            let response = ui.interact(tile, ui.scope_id().with(("icon-tile", motif.name())), Sense::click());
            if tile_keys(app, ui, tile, &response, (column, pair.len()), palette) {
                picked = Some(motif);
            }
            let texture = app.icon_previews.as_ref().and_then(|p| p.shown.get(down * 2 + column)).and_then(Option::as_ref);
            if let Some(texture) = texture {
                let middle = egui::pos2(tile.left() + PICTURE / 2.0, tile.center().y);
                let at = Rect::from_min_size(middle - face.center().to_vec2() * canvas, Vec2::splat(canvas));
                let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(texture.id(), at, whole, Color32::WHITE);
            }
            let corner = egui::pos2(tile.left() + PICTURE + BESIDE, tile.center().y - row_height() / 2.0);
            tile_name(ui, motif.said(), corner, motif == chosen, response.hovered(), palette);
        }
        ui.add_space(TILES_APART);
    }
    if let Some(motif) = picked.filter(|m| *m != chosen) {
        app.config.ui.icon = motif.name().to_string();
        app.save_config();
    }
}

/// Has the pictures drawn where there are none yet or what they are made of
/// has changed; until the new ones are there the old ones stay.
fn ready(app: &mut GuiApp, ui: &Ui, shape: Shape, canvas: f32) {
    let size = (canvas * ui.ctx().pixels_per_point()).round().max(8.0) as usize;
    let dresses: Vec<Dress> = Motif::offered().iter().map(|&motif| Dress::of(motif, app.resolved, app.icon_style.0)).collect();
    let from = (size, app.typeface.clone(), crate::lang::current(), dresses);
    let previews = app.icon_previews.get_or_insert_with(|| IconPreviews { from: (0, None, crate::lang::current(), Vec::new()), coming: None, shown: Vec::new() });
    if previews.from != from {
        let (send, take) = channel();
        let ctx = ui.ctx().clone();
        let dresses = from.3.clone();
        std::thread::Builder::new()
            .name("kessler-icons".into())
            .spawn(move || {
                let drawn = Motif::offered().iter().zip(dresses).map(|(&motif, dress)| appicon::draw(&ctx, motif, size, shape, dress)).collect();
                if send.send(drawn).is_ok() {
                    ctx.request_repaint();
                }
            })
            .ok();
        previews.from = from;
        previews.coming = Some(take);
    }
    if let Some(drawn) = previews.coming.as_ref().and_then(|coming| coming.try_recv().ok()) {
        let side = previews.from.0;
        previews.coming = None;
        previews.shown = drawn
            .into_iter()
            .map(|rgba| {
                let image = egui::ColorImage::from_rgba_unmultiplied([side, side], &rgba?);
                Some(ui.ctx().load_texture("icon-preview", image, egui::TextureOptions::LINEAR))
            })
            .collect();
    }
}
