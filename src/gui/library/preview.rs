//! What the menu's pages show of the window: every picture of the search field
//! at once, and the keys of the line along the top.
//!
//! The pictures are the field's own, drawn by the same code from states of
//! their own, so nothing in the window is started again or read on by looking
//! at them. While nothing plays they move to made-up vibrations, the ones the
//! screen saver draws: numbers, never sound.

use super::field_art::{self, FieldArt, FieldPicture, Moment, Reading};
use super::*;
use crate::gui::scope::Scope;

/// How loud the made-up vibrations are taken to be: about a record's level.
/// As they are, three full voices, every picture would be at its wildest.
const MADE_UP_LEVEL: f32 = 0.3;

/// The previews' own states, kept while their page is open.
pub(in crate::gui) struct FieldPreviews {
    tiles: Vec<Tile>,
    /// Where the book is read to here: its own place, or looking at the menu
    /// would turn the reader's pages.
    reading: Reading,
    book_at: usize,
    scope: Scope,
    meter: Meter,
    /// What is heard this frame, worked out once for all of them.
    heard: Option<(f64, Vec<[f32; 2]>)>,
}

#[derive(Default)]
struct Tile {
    art: FieldArt,
    /// What the picture was last drawn for: between two of its steps it is
    /// only shown again.
    made: Option<Made>,
    texture: Option<egui::TextureHandle>,
}

#[derive(Clone, Copy, PartialEq)]
struct Made {
    step: i64,
    size: (usize, usize),
    negative: bool,
    method: crate::gui::dither::Screen,
    key: u64,
}

impl FieldPreviews {
    fn new(book_at: usize) -> Self {
        Self {
            tiles: FieldPicture::ALL.iter().map(|_| Tile::default()).collect(),
            reading: Reading::under_way(),
            book_at,
            scope: Scope::default(),
            meter: Meter::default(),
            heard: None,
        }
    }

    fn paint(&mut self, app: &mut GuiApp, ui: &Ui, field: Rect, picture: FieldPicture, palette: &Palette) {
        let now = ui.input(|i| i.time);
        let playing = app.player.state() == crate::player::PlaybackState::Playing && !app.spectrum.silent();
        if !self.heard.as_ref().is_some_and(|(at, _)| *at == now) {
            let pairs = if playing {
                app.heard.recent_pairs()
            } else {
                let mut made = crate::gui::saver::vibrations(now);
                made.iter_mut().for_each(|pair| *pair = pair.map(|v| v * MADE_UP_LEVEL));
                made
            };
            self.heard = Some((now, pairs));
        }
        let Some((_, pairs)) = &self.heard else { return };

        if picture == FieldPicture::Meter {
            let made_up = (!playing).then_some(pairs.as_slice());
            std::mem::swap(&mut app.meter, &mut self.meter);
            super::meter::draw_heard(app, ui, field, palette, 1.0, made_up);
            std::mem::swap(&mut app.meter, &mut self.meter);
            return;
        }

        let whole = picture != FieldPicture::Scope;
        let room = picture_room(field, whole);
        let ppp = ui.ctx().pixels_per_point();
        let size = ((room.width() * ppp).round() as usize, (room.height() * ppp).round() as usize);
        if size.0 < 8 || size.1 < 8 {
            return;
        }
        let method = crate::gui::dither::Screen::from_name(&app.config.ui.dither_method);
        let ink = palette.field.lerp_to_gamma(palette.ink, 0.72);
        let Some(tile) = FieldPicture::ALL.iter().position(|p| *p == picture).and_then(|at| self.tiles.get_mut(at)) else {
            return;
        };
        if !whole {
            let look = (size.0, size.1, SCOPE_FIGURES);
            if playing {
                look_in(&mut self.scope, &app.heard, look, now, is_exposed(app.config.ui.scope_rate));
            } else {
                self.scope.untune();
                self.scope.look(pairs, crate::gui::saver::VIBRATION_RATE, look.0, look.1, look.2, now);
            }
            let grey = self.scope.grey();
            let id = put_dots(ui, &mut tile.texture, "preview-scope", &grey, size, method);
            paint_dots(ui, id, field, room, whole, ink);
            ui.ctx().request_repaint_after(picture_step(ui.ctx(), app.config.ui.scope_rate));
            return;
        }

        let tick = field_art::field_tick(app);
        let negative = palette.screens_negative();
        let made = Made { step: (now / tick).floor() as i64, size, negative, method, key: field_art::playing_key(app) };
        if tile.made != Some(made) {
            let duration = app.player.duration().as_secs_f64();
            let on_track = playing && app.player.current_track().is_some() && duration > 0.0;
            let moment = Moment {
                key: made.key,
                now,
                tick,
                level: field_art::loudness_of(pairs),
                progress: on_track.then(|| app.player.position().as_secs_f64() / duration),
                cover: None,
                negative,
            };
            let drawn = field_art::grey_of(&mut tile.art, &mut self.reading, &mut self.book_at, picture, size, &moment);
            let Some(grey) = drawn.grey else { return };
            put_dots(ui, &mut tile.texture, picture.name(), &grey, size, method);
            tile.made = Some(made);
        }
        if let Some(texture) = &tile.texture {
            paint_dots(ui, texture.id(), field, room, whole, ink);
        }
        ui.ctx().request_repaint_after(to_tick(ui.ctx(), tick));
    }
}

/// `picture` moving in `field`, as the search field shows it.
pub(in crate::gui) fn field_preview(app: &mut GuiApp, ui: &Ui, field: Rect, picture: FieldPicture, palette: &Palette) {
    let mut previews = app.field_previews.take().unwrap_or_else(|| Box::new(FieldPreviews::new(app.config.ui.book_at)));
    previews.paint(app, ui, field, picture, palette);
    app.field_previews = Some(previews);
}

/// How tall [`header_preview`]'s plate is: the keys' line, and under it the
/// timeline with room for the chapters' numbers and their arrow.
pub(in crate::gui) const HEADER_PREVIEW_TALL: f32 = 98.0;

/// The transport as the header sets it, in `plate`: the keys at its right in
/// their look and order, what plays at its left, and the timeline under them,
/// in the middle of an episode with chapters, or, without the podcasts, of a
/// track. Only to be looked at.
pub(in crate::gui) fn header_preview(app: &GuiApp, ui: &Ui, plate: Rect, palette: &Palette) {
    const PAD: f32 = 12.0;
    let modes = !app.config.ui.modes_in_queue;
    let middle = plate.top() + 22.0;
    let cells = header_cells(plate.right() - PAD + KEY_AIR, middle + RING_CELL / 2.0, key_widths(ui, palette), modes, ios_order());
    for (index, cell) in cells.iter().enumerate() {
        let (label, role, key) = preview_key(index);
        paint_key(ui, *cell, label, role, key_colour(key, palette), false, palette);
    }
    let left = plate.left() + PAD;
    let end = cells.iter().map(|cell| cell.left()).fold(plate.right(), f32::min) - PAD;
    let mut x = left;
    for (words, role, colour) in [(tr!("titel|name"), Role::ContentBold, palette.accent), (tr!("künstler:in"), Role::Content, palette.mid)] {
        let g = text::line(ui, words, role, colour);
        if x + g.size().x > end {
            break;
        }
        let at = egui::pos2(x, middle - text::ink_middle(ui, Role::Content, 0.0));
        x += g.size().x + 8.0;
        ui.painter().galley(at, g, colour);
    }
    let rule = Rect::from_min_max(egui::pos2(left, plate.bottom() - 30.0), egui::pos2(plate.right() - PAD, plate.bottom() - 14.0));
    let shown = Shown {
        look: TimelineLook::of(&app.config.ui),
        whose: "menu",
        starts: if app.config.ui.podcasts { &[0.0, 0.2, 0.36, 0.62, 0.82] } else { &[] },
        progress: 0.42,
        colour: palette.accent,
        loaded: 0.0,
        hot: 0.0,
        knob: 0.0,
        held: false,
        lit: None,
        named: None,
        above: true,
        plated: true,
    };
    shown.paint(ui, rule, palette);
}
