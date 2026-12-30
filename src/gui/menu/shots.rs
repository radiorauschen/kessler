//! The menu, and the library's first column, drawn without a window, into
//! pictures to be looked at.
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
    size: [f32; 2],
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
        Self { size: SIZE, ctx, app, now: 100.0, scale: 2.0, textures: HashMap::new() }
    }

    /// One frame with `events`, handed to the keys as the window does.
    fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        self.now += 0.05;
        let window = Rect::from_min_size(egui::Pos2::ZERO, self.size.into());
        let mut input = RawInput { screen_rect: Some(window), time: Some(self.now), focused: true, events, ..RawInput::default() };
        input.viewports.entry(input.viewport_id).or_default().native_pixels_per_point = Some(self.scale);
        let ctx = self.ctx.clone();
        let app = &mut self.app;
        let mut out = ctx.run_ui(input, |ui| {
            app.handle_keys(ui.ctx()).expect("the keys");
            ui.painter().rect_filled(window, 0.0, app.palette.ground);
            if !app.menu_open {
                super::super::library::render(app, ui);
                return;
            }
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
        self.frames(30);
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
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
        let (wide, tall) = ((self.size[0] * self.scale) as usize, (self.size[1] * self.scale) as usize);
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

/// Words in sight in a frame, each with where its line stands.
fn words_in(shapes: &[epaint::ClippedShape]) -> Vec<(String, Rect)> {
    fn gather(shape: &epaint::Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
        match shape {
            epaint::Shape::Text(text) => {
                let rect = Rect::from_min_size(text.pos, text.galley.size());
                if rect.is_positive() && clip.contains(rect.center()) {
                    out.push((text.galley.text().replace('\u{f700}', "a"), rect));
                }
            }
            epaint::Shape::Vec(shapes) => shapes.iter().for_each(|shape| gather(shape, clip, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    shapes.iter().for_each(|clipped| gather(&clipped.shape, clipped.clip_rect, &mut out));
    out
}

/// Where the search field, whose words begin as a head's do, is over.
const UNDER_THE_FIELD: f32 = 100.0;

impl Stage {
    /// How high the first word in sight that begins with `word` stands, by its
    /// middle, in the first column.
    fn level_of(&mut self, word: &str) -> Option<f32> {
        let shapes = self.frame(Vec::new()).shapes;
        words_in(&shapes).into_iter().find(|(said, rect)| (said == word || word.len() > 1 && said.starts_with(word)) && rect.left() < 100.0 && rect.top() > UNDER_THE_FIELD).map(|(_, rect)| rect.center().y)
    }

    /// The „n" of the filter and of the head beside it stand as high at their
    /// tops, to the pixel, however they are set.
    fn small_letters_level(&mut self, filter: &str, head: &str) {
        let shapes = self.frame(Vec::new()).shapes;
        let top = |word: &str| {
            let text = shapes.iter().find_map(|clipped| match &clipped.shape {
                epaint::Shape::Text(text) if text.galley.text().replace('\u{f700}', "a").starts_with(word) && text.pos.y > UNDER_THE_FIELD => Some(text),
                _ => None,
            });
            let text = text.unwrap_or_else(|| panic!("{word} is not there"));
            let row = &text.galley.rows[0];
            let n = row.glyphs.iter().find(|g| g.chr == 'n').expect("an n");
            let set = ((text.pos.y + row.pos.y) * self.scale).round() / self.scale;
            set + n.pos.y + n.uv_rect.offset.y
        };
        let (filter_at, head_at) = (top(filter), top(head));
        assert!((filter_at - head_at).abs() * self.scale < 1.01, "{filter} at {filter_at}, {head} at {head_at}");
    }

    /// The wheel turned by `by` points over the first column; the pointer goes
    /// away again.
    fn scroll(&mut self, by: f32) {
        self.frame(vec![Event::PointerMoved(egui::pos2(150.0, 500.0))]);
        let wheel = Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, by), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE };
        self.frame(vec![wheel]);
        self.settle();
        self.frame(vec![Event::PointerGone]);
        self.settle();
    }

    fn click(&mut self, at: egui::Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        self.frame(vec![Event::PointerGone]);
        self.settle();
    }
}

/// With the filters over the head of their list the head goes up with them and
/// stays level with the heads beside it, and the names go by under it.
#[test]
#[ignore = "moves HOME; run alone"]
fn the_head_stays_at_the_top_once_the_filters_are_gone() {
    let home = std::env::temp_dir().join(format!("kessler-head-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("HOME", &home) };
    let mut stage = Stage::new(|c| {
        let ui = &mut c.ui;
        ui.filters_over_head = true;
        (ui.show_all_artists, ui.show_recent, ui.show_heard, ui.show_unheard, ui.show_compilations, ui.show_genres) = (true, true, true, true, true, true);
        (ui.artist_letters, ui.artist_letter_bar, ui.artist_total) = (true, true, true);
        (ui.radio_lands, ui.radio_genres, ui.radio_songs, ui.radio_discover, ui.radio_letters) = (true, true, true, true, true);
        ui.radio_order = "a-z".into();
        (ui.podcast_newest, ui.podcast_open, ui.podcast_fetched) = (true, true, true);
        ui.podcast_order = "a-z".into();
        let db = crate::db::Database::open(c.database_path.as_ref().unwrap()).unwrap();
        for (n, name) in names().enumerate() {
            db.upsert_track(&track(&format!("titel {n}"), &name, &format!("album {}", n % 40))).unwrap();
        }
    });
    stage.size = [1440.0, 900.0];
    stage.settle();
    stage.shoot("music-top");
    let head = "künstler:innen";
    let beside = "alben";
    let level = {
        let shapes = stage.frame(Vec::new()).shapes;
        words_in(&shapes).into_iter().find(|(said, _)| said.starts_with(beside)).map(|(_, rect)| rect.center().y).expect("a head beside it")
    };
    let row = stage.level_of("zuletzt gehört").unwrap() - stage.level_of("zuletzt hinzugefügt").unwrap();
    let ctx = stage.ctx.clone();
    for face in ["asap", "muto"] {
        stage.app.set_typeface(&ctx, face);
        for scale in [1.0, 1.25, 1.5, 3.0, 2.0] {
            stage.scale = scale;
            stage.frames(3);
            stage.small_letters_level("alle alben", beside);
        }
    }
    stage.settle();
    let at_rest = stage.level_of(head).unwrap();
    assert!(at_rest > stage.level_of("genres").unwrap() + row * 0.9, "the head under them");
    assert!(stage.level_of("aamu").unwrap() > at_rest, "and the names under the head");

    stage.scroll(-60.0);
    stage.shoot("music-half");
    let half = stage.level_of(head).unwrap();
    assert!((at_rest - half - 60.0).abs() < 1.0, "{at_rest} {half}");
    stage.scroll(-900.0);
    stage.shoot("music-docked");
    let docked = stage.level_of(head).unwrap();
    assert!((docked - level).abs() < 0.6, "{docked} {level}");
    assert_eq!(stage.level_of("genres"), None);
    let shapes = stage.frame(Vec::new()).shapes;
    let in_the_way: Vec<_> = words_in(&shapes).into_iter().filter(|(_, r)| r.left() < 100.0 && r.center().y > docked - row && r.center().y < docked + row * 0.7).collect();
    assert_eq!(in_the_way.len(), 1, "{in_the_way:?}");

    let order = stage.app.artist_sort;
    stage.click(egui::pos2(60.0, docked));
    assert_ne!(stage.app.artist_sort, order);
    while stage.app.artist_sort != order {
        stage.app.cycle_artist_order().unwrap();
    }

    stage.app.focus = crate::gui::Column::Artists;
    stage.app.untouched = false;
    let rows = stage.app.artists.len();
    let first = crate::gui::ArtistRow::Named(0).index();
    stage.app.select(crate::gui::Column::Artists, first + rows - 1).unwrap();
    stage.app.scroll_to = Some(crate::gui::Column::Artists);
    stage.settle();
    for _ in 0..rows + 12 {
        stage.press(Key::ArrowUp);
        stage.frames(8);
        let Some(name) = stage.app.selected_artist() else { break };
        let at = stage.level_of(&name).unwrap_or_else(|| panic!("{name} is out of sight"));
        let head = stage.level_of(head).unwrap();
        assert!(at > head + row * 0.9, "{name} at {at} under the head at {head}");
    }
    for _ in 0..8 {
        stage.press(Key::ArrowUp);
        stage.settle();
    }
    assert!((stage.level_of(head).unwrap() - at_rest).abs() < 1.0, "back at the top");

    for letters in [true, false] {
        stage.app.config.ui.artist_letters = letters;
        stage.scroll(5000.0);
        stage.frame(vec![Event::PointerMoved(egui::pos2(150.0, 600.0))]);
        stage.settle();
        let shapes = stage.frame(Vec::new()).shapes;
        let bar = words_in(&shapes).into_iter().find(|(said, rect)| said == "m" && (100.0..700.0).contains(&rect.left()));
        let (_, m) = bar.expect("the bar's letter");
        stage.click(m.center());
        stage.settle();
        stage.shoot(if letters { "music-letter" } else { "music-letter-bare" });
        assert!((stage.level_of(head).unwrap() - level).abs() < 0.6);
        let at = stage.level_of(if letters { "m" } else { "mäkelä" }).unwrap();
        assert!(at > level + row * 0.6 && at < level + row * 1.9, "{at} under {level}");
    }
    stage.app.config.ui.artist_letters = true;

    stage.scroll(5000.0);
    stage.frame(vec![Event::PointerMoved(egui::pos2(150.0, 600.0))]);
    stage.settle();
    stage.shoot("music-bar");
    stage.frame(vec![Event::PointerGone]);

    stage.size = [420.0, 800.0];
    stage.settle();
    stage.shoot("narrow-top");
    stage.scroll(-900.0);
    stage.shoot("narrow-docked");
    assert!(stage.level_of(head).is_some() && stage.level_of("genres").is_none());
    stage.size = [1440.0, 900.0];

    use crate::radio::lists::List;
    stage.app.read_from(true, false);
    let mut radio = Box::new(crate::radio::Radio::open());
    radio.kept = names().map(|name| crate::radio::Station { url: format!("http://{name}"), name, ..Default::default() }).collect();
    stage.app.radio = Some(radio);
    stage.settle();
    stage.shoot("radio-top");
    assert!(stage.level_of("stationen").unwrap() > stage.level_of("entdecken").unwrap());
    stage.scroll(-900.0);
    stage.shoot("radio-docked");
    assert!((stage.level_of("stationen").unwrap() - level).abs() < 0.6);
    assert_eq!(stage.level_of("entdecken"), None);
    stage.app.open_radio_list(List::Discover, false);
    stage.settle();
    stage.shoot("radio-list");
    assert!((stage.level_of("entdecken").unwrap() - level).abs() < 0.6);

    stage.app.show_podcasts();
    stage.app.podcasts.kept.show = names().map(|name| crate::podcast::Show { feed: format!("http://{name}"), title: name, ..Default::default() }).collect();
    stage.settle();
    stage.shoot("podcasts-top");
    assert!(stage.level_of("abos").unwrap() > stage.level_of("offen").unwrap());
    stage.scroll(-900.0);
    stage.shoot("podcasts-docked");
    assert!((stage.level_of("abos").unwrap() - level).abs() < 0.6);
    assert_eq!(stage.level_of("offen"), None);

    stage.app.config.ui.filters_over_head = false;
    stage.app.read_from(false, false);
    stage.settle();
    stage.scroll(5000.0);
    stage.shoot("music-as-before");
    assert!((stage.level_of(head).unwrap() - level).abs() < 0.6);
    assert!(stage.level_of("genres").unwrap() > level);
    let _ = std::fs::remove_dir_all(&home);
}

fn track(title: &str, artist: &str, album: &str) -> crate::gui::Track {
    let day = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).and_then(|d| d.and_hms_opt(0, 0, 0)).unwrap();
    crate::gui::Track {
        id: 0,
        path: format!("/x/{title}.mp3").into(),
        title: title.into(),
        artist: artist.into(),
        album_artist: String::new(),
        album: album.into(),
        genre: "g".into(),
        year: None,
        track_number: None,
        disc_number: None,
        duration_secs: 60.0,
        bitrate: None,
        sample_rate: None,
        file_size: 1,
        format: "mp3".into(),
        rating: 0,
        play_count: 0,
        last_played: None,
        date_added: day,
        date_modified: day,
        file_hash: None,
        has_artwork: false,
    }
}

/// Made up: three for every letter.
fn names() -> impl Iterator<Item = String> {
    let ends = ["amu", "äkelä", "orrin"];
    ('a'..='z').flat_map(move |letter| ends.map(|end| format!("{letter}{end}")))
}
