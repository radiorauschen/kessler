//! The menu drawn without a window, into pictures to be looked at.
//!
//! Every tab and every page, laid out by the program's own code and filled in
//! by a small rasteriser here: no window opens and no screen is needed. Run by
//! hand, with a home of its own so no settings are touched — see
//! `notes/bauen.md`.

use std::collections::HashMap;

use eframe::egui::{self, epaint, Color32, Event, Key, Modifiers, RawInput, Rect, TextureId};

use super::super::theme::Metrics;
use super::super::GuiApp;
use super::Page;

const SIZE: [f32; 2] = [1180.0, 800.0];

/// The window as the menu sees it, frame after frame.
struct Stage {
    ctx: egui::Context,
    app: GuiApp,
    now: f64,
    scale: f32,
    textures: HashMap<TextureId, epaint::ColorImage>,
}

impl Stage {
    fn new(change: impl FnOnce(&mut crate::config::Config)) -> Self {
        let mut config = crate::config::Config::default();
        let dir = std::env::temp_dir().join(format!("kessler-shots-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder for the database");
        config.database_path = Some(dir.join("library.db"));
        config.ui.language = "de".into();
        config.ui.music = true;
        config.ui.radio = true;
        config.ui.podcasts = true;
        change(&mut config);
        super::note_features(&config.ui);
        let ctx = egui::Context::default();
        let app = GuiApp::new(config, &ctx).expect("the program opens");
        Self { ctx, app, now: 100.0, scale: 2.0, textures: HashMap::new() }
    }

    /// One frame with `events`, handed to the keys as the window does.
    fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        self.now += 0.05;
        let window = Rect::from_min_size(egui::Pos2::ZERO, SIZE.into());
        let mut input = RawInput { screen_rect: Some(window), time: Some(self.now), focused: true, events, ..RawInput::default() };
        input.viewports.entry(input.viewport_id).or_default().native_pixels_per_point = Some(self.scale);
        let ctx = self.ctx.clone();
        let app = &mut self.app;
        let mut out = ctx.run_ui(input, |ui| {
            app.handle_keys(ui.ctx()).expect("the keys");
            ui.painter().rect_filled(window, 0.0, app.palette.ground);
            super::render(app, ui, window, Metrics::for_size(window.width(), window.height()).with_air().with_margins());
        });
        for (id, delta) in out.textures_delta.set.iter().flat_map(|(id, deltas)| deltas.iter().map(move |delta| (id, delta))) {
            let egui::ImageData::Color(image) = &delta.image;
            match delta.pos {
                None => drop(self.textures.insert(*id, (**image).clone())),
                Some([x, y]) => {
                    let whole = self.textures.get_mut(id).expect("a texture to patch");
                    for row in 0..image.size[1] {
                        let (from, to) = (row * image.size[0], (y + row) * whole.size[0] + x);
                        whole.pixels[to..to + image.size[0]].copy_from_slice(&image.pixels[from..from + image.size[0]]);
                    }
                }
            }
        }
        out.textures_delta.clear();
        out
    }

    fn settle(&mut self) {
        for _ in 0..30 {
            self.frame(Vec::new());
        }
    }

    fn press(&mut self, key: Key) {
        let event = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        self.frame(vec![event(true)]);
        self.frame(vec![event(false)]);
        self.frame(Vec::new());
    }

    fn shoot(&mut self, name: &str) {
        let Some(dir) = std::env::var_os("KESSLER_SHOTS") else { return };
        let out = self.frame(Vec::new());
        let (wide, tall) = ((SIZE[0] * self.scale) as usize, (SIZE[1] * self.scale) as usize);
        let mut canvas = vec![Color32::BLACK; wide * tall];
        let mut triangles = Vec::new();
        for clipped in self.ctx.tessellate(out.shapes, self.scale) {
            let epaint::Primitive::Mesh(mesh) = clipped.primitive else { continue };
            let Some(texture) = self.textures.get(&mesh.texture_id) else { continue };
            for corners in mesh.indices.as_chunks::<3>().0 {
                let corners = corners.map(|i| mesh.vertices[i as usize]);
                triangles.push((clipped.clip_rect * self.scale, corners, texture));
            }
        }
        const BANDS: usize = 4;
        let rows = tall.div_ceil(BANDS);
        std::thread::scope(|scope| {
            for (n, band) in canvas.chunks_mut(wide * rows).enumerate() {
                let (triangles, scale) = (&triangles, self.scale);
                scope.spawn(move || {
                    for (clip, corners, texture) in triangles {
                        fill(band, n * rows, wide, scale, *clip, corners, texture);
                    }
                });
            }
        });
        let bytes: Vec<u8> = canvas.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        image::save_buffer(path, &bytes, wide as u32, tall as u32, image::ColorType::Rgb8).expect("the picture is written");
    }
}

/// One triangle, its colour and texture carried across it, over what is in
/// `band`: the rows of the picture from `top` on.
fn fill(band: &mut [Color32], top: usize, wide: usize, scale: f32, clip: Rect, corners: &[epaint::Vertex; 3], texture: &epaint::ColorImage) {
    let [a, b, c] = corners.map(|v| v.pos * scale);
    let area = (b - a).rot90().dot(c - a);
    let bounds = Rect::from_points(&[a, b, c]).intersect(clip);
    let (first, last) = (bounds.top().max(top as f32) as usize, bounds.bottom().ceil().max(0.0) as usize);
    if area.abs() < 1e-6 || last <= top {
        return;
    }
    let texel = |u: f32, v: f32| {
        let spot = |v: f32, size: usize| ((v * size as f32) as usize).min(size - 1);
        texture.pixels[spot(v, texture.size[1]) * texture.size[0] + spot(u, texture.size[0])]
    };
    let shade = |ink: [f32; 4], texel: Color32| {
        let texel = texel.to_array();
        [0, 1, 2, 3].map(|i: usize| ink[i] * f32::from(texel[i]) / 255.0)
    };
    let inks = corners.map(|k| k.color.to_array().map(f32::from));
    let [first_corner, others @ ..] = corners;
    let plain = others
        .iter()
        .all(|k| k.color == first_corner.color && k.uv == first_corner.uv)
        .then(|| shade(inks[0], texel(first_corner.uv.x, first_corner.uv.y)));
    for y in first..last.min(top + band.len() / wide) {
        for x in bounds.left().max(0.0) as usize..(bounds.right().ceil().max(0.0) as usize).min(wide) {
            let at = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
            if at.x < clip.left() || at.x > clip.right() || at.y < clip.top() || at.y > clip.bottom() {
                continue;
            }
            let p = (c - b).rot90().dot(at - b) / area;
            let q = (a - c).rot90().dot(at - c) / area;
            let r = 1.0 - p - q;
            if p < 0.0 || q < 0.0 || r < 0.0 {
                continue;
            }
            let over = plain.unwrap_or_else(|| {
                let mix = |i: usize| inks[0][i] * p + inks[1][i] * q + inks[2][i] * r;
                let [ka, kb, kc] = corners.map(|k| k.uv);
                shade([mix(0), mix(1), mix(2), mix(3)], texel(ka.x * p + kb.x * q + kc.x * r, ka.y * p + kb.y * q + kc.y * r))
            });
            let under = &mut band[(y - top) * wide + x];
            let was = under.to_array();
            let made = [0, 1, 2].map(|i: usize| (over[i] + f32::from(was[i]) * (1.0 - over[3] / 255.0)).round().clamp(0.0, 255.0) as u8);
            *under = Color32::from_rgb(made[0], made[1], made[2]);
        }
    }
}

const PAGES: [Page; 7] = [Page::Colours, Page::Pictures, Page::Field, Page::Type, Page::Header, Page::Saver, Page::Icon];

/// Every tab and page in each language, and the ways through them.
#[test]
#[ignore = "draws pictures; needs a home of its own"]
fn the_menu_is_drawn() {
    let config = std::env::var("KESSLER_SHOTS_LANGUAGE").unwrap_or_else(|_| "de".into());
    let ground = std::env::var("KESSLER_SHOTS_GROUND").unwrap_or_default();
    let brightness = std::env::var("KESSLER_SHOTS_BRIGHTNESS").unwrap_or_else(|_| "hell".into());
    let mut stage = Stage::new(|c| {
        c.ui.language = config.clone();
        c.ui.brightness = brightness;
        if !ground.is_empty() {
            c.ui.ground = ground;
        }
    });
    stage.app.menu_open = true;
    stage.app.config.ui.saver_after = 5;
    for tab in super::tabs_shown() {
        stage.app.menu_tab = tab;
        stage.settle();
        stage.shoot(&format!("{config}-tab-{tab}"));
    }
    stage.app.menu_tab = 1;
    stage.app.config.ui.field_spectrum = true;
    for (n, page) in PAGES.into_iter().enumerate() {
        stage.settle();
        stage.app.menu_page = Some(page);
        stage.settle();
        stage.shoot(&format!("{config}-page-{n}"));
    }

    stage.app.menu_page = Some(Page::Pictures);
    stage.app.config.ui.dither_method = "eingefärbt".into();
    stage.settle();
    stage.shoot(&format!("{config}-page-1-tinted"));

    stage.app.menu_page = Some(Page::Header);
    stage.app.config.ui.window_bar = "kreise".into();
    stage.settle();
    stage.shoot(&format!("{config}-page-4-circles"));

    let mut stage = Stage::new(|_| {});
    stage.app.menu_open = true;
    stage.settle();
    let cursor = |stage: &Stage| {
        let mut at = None;
        super::with_menu_keys(&stage.ctx, |keys| at = keys.cursor);
        at
    };
    stage.press(Key::ArrowRight);
    assert_eq!(cursor(&stage), Some(0), "on the language");
    stage.press(Key::ArrowDown);
    assert_eq!(stage.app.config.ui.scroll_speed, "normal");
    stage.press(Key::ArrowRight);
    assert_eq!(stage.app.config.ui.scroll_speed, "schnell");
    stage.press(Key::ArrowRight);
    assert_eq!(stage.app.config.ui.scroll_speed, "schnell", "held at the last");
    stage.press(Key::ArrowLeft);
    stage.press(Key::ArrowLeft);
    assert_eq!(stage.app.config.ui.scroll_speed, "langsam");
    stage.press(Key::ArrowDown);
    assert_eq!(stage.app.config.ui.saver_after, 0);
    stage.press(Key::Enter);
    assert_ne!(stage.app.config.ui.saver_after, 0, "the saver on, and the way to its settings under it");
    stage.press(Key::ArrowDown);
    stage.press(Key::Enter);
    assert_eq!(stage.app.menu_page, Some(Page::Saver));
    assert_eq!(cursor(&stage), Some(1));
    stage.press(Key::Escape);
    assert_eq!((stage.app.menu_page, stage.app.menu_open, cursor(&stage)), (None, true, Some(3)));
    stage.press(Key::ArrowLeft);
    assert_eq!(cursor(&stage), None, "back in the tabs");
    stage.press(Key::Escape);
    assert!(!stage.app.menu_open);
}
