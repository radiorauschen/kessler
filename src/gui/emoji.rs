//! Emoji in titles, chapters, names and notes, drawn in the text's own
//! colour.
//!
//! No face kessler brings has emoji: each came out as an empty box. The
//! machine has them, but as colour pictures, which would be the only colour
//! on the page besides the scheme. So each is taken once from the machine's
//! own emoji face and turned into a mask: on a dark ground its light parts
//! carry the ink, on a light one its dark parts, as the covers are screened.
//! What is drawn with the mask is then text like any other — faint where the
//! row is faint, in the accent where something plays.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui::{
    self,
    epaint::text::{has_emoji_presentation, FontPriority, Fonts, GlyphBitmap, GlyphRasterizer, GlyphRasterizerRequest, RasterizedGlyph, TextOptions},
    text::LayoutJob,
    vec2, Color32, ColorImage, FontData, FontDefinitions, FontFamily, FontId, TextFormat,
};

/// How tall an emoji stands, as a share of the text's size: a face, which the
/// others are measured by, so a flag stays flatter than one.
const TALL: f32 = 1.0;

/// How far its foot stands under the baseline, as a share of the text's size.
const BELOW: f32 = 0.18;

/// The air on both sides of it, as a share of the text's size: the pictures
/// fill their width, where letters bring their own air.
const BESIDE: f32 = 0.07;

/// The emoji the others are measured by.
const MEASURE: &str = "\u{1F600}";

/// The size a picture is taken from the face at, once for every size it is
/// then drawn at: near the largest the faces hold.
const TAKEN_AT: f32 = 96.0;

/// The least of its ink an emoji keeps everywhere it is covered, so one that
/// is all in the ground's own tone — a black heart on a dark ground — still
/// shows its shape.
const LEAST_INK: f32 = 0.3;

/// The emoji faces, as their files are called, best first.
const FACES: &[&str] = &[
    "apple color emoji.ttc",
    "notocoloremoji.ttf",
    "noto-coloremoji.ttf",
    "notocoloremoji-regular.ttf",
    "noto-colrv1.ttf",
    "twemoji.ttf",
    "twitter color emoji.ttf",
    "openmojicolor.ttf",
    "joypixels.ttf",
];

/// The machine's emoji face, looked for once, where the first emoji is met.
fn face() -> Option<&'static PathBuf> {
    static FACE: OnceLock<Option<PathBuf>> = OnceLock::new();
    FACE.get_or_init(|| super::theme::font_file(FACES)).as_ref()
}

/// How strongly each pixel of a picture takes the ink, row by row.
struct Mask {
    width: usize,
    height: usize,
    ink: Vec<u8>,
}

impl Mask {
    /// Out of a colour picture: its light, or on a light ground its dark, as
    /// far as each pixel is covered — spread so that the strongest part of
    /// every emoji carries the full ink.
    fn of(picture: &ColorImage, light_ground: bool) -> Option<Mask> {
        let [width, height] = picture.size;
        let parts: Vec<(f32, f32)> = picture
            .pixels
            .iter()
            .map(|p| {
                let cover = p.a() as f32 / 255.0;
                let light = (0.2126 * p.r() as f32 + 0.7152 * p.g() as f32 + 0.0722 * p.b() as f32) / 255.0;
                (cover, if light_ground { (cover - light).max(0.0) } else { light.min(cover) })
            })
            .collect();
        if parts.iter().all(|(cover, _)| *cover == 0.0) {
            return None;
        }
        let most = parts.iter().filter(|(cover, _)| *cover > 0.9).map(|(cover, ink)| ink / cover).fold(0.0, f32::max);
        let spread = if most > 0.05 { 1.0 / most } else { 0.0 };
        let ink = parts
            .iter()
            .map(|(cover, ink)| (LEAST_INK * cover + (1.0 - LEAST_INK) * (ink * spread)).min(*cover))
            .map(|ink| (ink * 255.0).round() as u8)
            .collect();
        Some(Mask { width, height, ink })
    }

    fn longest(&self) -> usize {
        self.width.max(self.height)
    }

    /// Drawn `scale` times as large, each pixel the mean of what it covers.
    fn at(&self, scale: f32) -> Mask {
        let side = |from: usize| ((from as f32 * scale).round() as usize).max(1);
        let (width, height) = (side(self.width), side(self.height));
        let across = shares(self.width, width);
        let down = shares(self.height, height);
        let mut ink = Vec::with_capacity(width * height);
        for rows in &down {
            for columns in &across {
                let row = |y: usize| columns.iter().map(|(x, share)| share * self.ink[y * self.width + x] as f32).sum::<f32>();
                ink.push(rows.iter().map(|(y, share)| share * row(*y)).sum::<f32>().round() as u8);
            }
        }
        Mask { width, height, ink }
    }

    fn bitmap(&self) -> ColorImage {
        ColorImage::new([self.width, self.height], self.ink.iter().map(|ink| Color32::from_white_alpha(*ink)).collect())
    }
}

/// For each of `to` places along a side, which of the `from` it covers and by
/// what share.
fn shares(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    let step = from as f32 / to as f32;
    (0..to)
        .map(|at| {
            let (start, end) = (at as f32 * step, (at + 1) as f32 * step);
            (start.floor() as usize..(end.ceil() as usize).min(from))
                .map(|i| (i, ((i + 1) as f32).min(end) - (i as f32).max(start)))
                .filter(|(_, share)| *share > 0.0)
                .map(|(i, share)| (i, share / step))
                .collect()
        })
        .collect()
}

/// The colour picture of one emoji out of the face at `path`, none where the
/// face has none or not as one — a sequence it does not know.
fn picture(path: &std::path::Path, emoji: &str) -> Option<ColorImage> {
    let data = super::theme::fallback_bytes(path)?;
    let family = FontFamily::Proportional;
    let mut definitions = FontDefinitions::empty();
    definitions.font_data.insert("emoji".into(), Arc::new(FontData::from_static(data)));
    definitions.families.insert(family.clone(), vec!["emoji".into()]);
    let options = TextOptions { subpixel_binning: false, ..Default::default() };
    let mut fonts = Fonts::new(options, definitions);
    let format = TextFormat { font_id: FontId::new(TAKEN_AT, family), ..Default::default() };
    let galley = fonts.with_pixels_per_point(1.0).layout_job(LayoutJob::single_section(emoji.to_owned(), format));
    let mut drawn = galley.rows.iter().flat_map(|row| &row.glyphs).filter(|glyph| !glyph.uv_rect.is_nothing());
    let (first, more) = (drawn.next()?, drawn.next());
    if !first.is_color || more.is_some() {
        return None;
    }
    let [left, top] = first.uv_rect.min.map(usize::from);
    let [right, bottom] = first.uv_rect.max.map(usize::from);
    let atlas = fonts.image();
    let pixels = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))).map(|at| atlas[at]).collect();
    Some(ColorImage::new([right - left, bottom - top], pixels))
}

/// The masks made so far, for one ground.
struct Masks {
    light_ground: bool,
    made: HashMap<String, Option<Mask>>,
}

impl Masks {
    fn of(&mut self, emoji: &str) -> Option<&Mask> {
        let light_ground = self.light_ground;
        self.made
            .entry(emoji.to_owned())
            .or_insert_with(|| picture(face()?, emoji).and_then(|picture| Mask::of(&picture, light_ground)))
            .as_ref()
    }

    /// An emoji as egui sets it into a line of text `size` pixels tall.
    fn drawn(&mut self, emoji: &str, size: f32) -> Option<RasterizedGlyph> {
        let measure = self.of(MEASURE).map(Mask::longest);
        let mask = self.of(emoji)?;
        let tall = size * TALL;
        let drawn = mask.at(tall / measure.unwrap_or(mask.longest()) as f32);
        let top = (size * BELOW - (tall + drawn.height as f32) / 2.0).round();
        let beside = (size * BESIDE).round();
        Some(RasterizedGlyph {
            advance_px: drawn.width as f32 + beside * 2.0,
            bitmap: GlyphBitmap { image: drawn.bitmap(), offset_px: vec2(beside, top), is_color: false },
        })
    }
}

/// What egui asks before its faces, and what it asks after them: an emoji
/// comes back as a mask before a face can draw it, a sign that no face has —
/// ☎, ✂ — where the emoji face has it. Everything else is left to the faces.
/// Made anew where the ground turns light or dark, the masks with it.
fn rasterizers(light_ground: bool) -> Vec<GlyphRasterizer> {
    let masks = Arc::new(Mutex::new(Masks { light_ground, made: HashMap::new() }));
    let after = Arc::clone(&masks);
    let draw = |masks: &Mutex<Masks>, asked: &GlyphRasterizerRequest<'_>| masks.lock().ok()?.drawn(asked.cluster, asked.font_size_px);
    vec![
        GlyphRasterizer::new("kessler::emoji", move |asked| has_emoji_presentation(asked.cluster).then(|| draw(&masks, asked)).flatten())
            .with_priority(FontPriority::Highest),
        GlyphRasterizer::new("kessler::signs", move |asked| draw(&after, asked)).with_priority(FontPriority::Lowest),
    ]
}

/// Have the window's emoji drawn in the text's colour, on a light ground or a
/// dark one.
pub fn install(ctx: &egui::Context, light_ground: bool) {
    ctx.set_glyph_rasterizers(rasterizers(light_ground));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture whose left half is black and whose right half is white, one
    /// clear row over it.
    fn halves() -> ColorImage {
        let row = [Color32::BLACK, Color32::BLACK, Color32::WHITE, Color32::WHITE];
        let clear = [Color32::TRANSPARENT; 4];
        ColorImage::new([4, 3], [clear, row, row].concat())
    }

    #[test]
    fn the_light_carries_the_ink_on_a_dark_ground_and_the_dark_on_a_light_one() {
        let dark = Mask::of(&halves(), false).unwrap();
        let least = (LEAST_INK * 255.0).round() as u8;
        assert_eq!(dark.ink[..4], [0; 4]);
        assert_eq!(dark.ink[4..8], [least, least, 255, 255]);
        let light = Mask::of(&halves(), true).unwrap();
        assert_eq!(light.ink[4..8], [255, 255, least, least]);
    }

    /// One in a single tone is drawn in the full ink, however near that tone
    /// is to the ground.
    #[test]
    fn a_plain_one_takes_the_full_ink() {
        let red = ColorImage::filled([2, 2], Color32::from_rgb(200, 0, 0));
        for light_ground in [false, true] {
            assert!(Mask::of(&red, light_ground).unwrap().ink.iter().all(|ink| *ink == 255));
        }
        let black = ColorImage::filled([2, 2], Color32::BLACK);
        assert!(Mask::of(&black, false).unwrap().ink.iter().all(|ink| *ink == (LEAST_INK * 255.0).round() as u8));
        assert!(Mask::of(&ColorImage::filled([2, 2], Color32::TRANSPARENT), false).is_none());
    }

    #[test]
    fn drawn_smaller_it_keeps_its_ink() {
        let mask = Mask { width: 7, height: 5, ink: (0..35).map(|i| i * 7).collect() };
        let mean = |mask: &Mask| mask.ink.iter().map(|ink| *ink as f32).sum::<f32>() / mask.ink.len() as f32;
        for scale in [0.1, 0.3, 0.6, 1.0] {
            let drawn = mask.at(scale);
            assert!((mean(&drawn) - mean(&mask)).abs() < 1.0, "{scale}");
        }
        assert_eq!(mask.at(1.0).ink, mask.ink);
    }

    #[test]
    fn letters_and_marks_are_left_to_the_faces() {
        let first = &rasterizers(false)[0];
        for cluster in ["a", "7", "→", "♥", "é", "日"] {
            let asked = GlyphRasterizerRequest { cluster, family: &FontFamily::Proportional, font_size_px: 15.0, subpixel_offset_px: 0.0 };
            assert!((first.rasterize)(&asked).is_none(), "{cluster}");
        }
    }

    /// Where the machine has an emoji face, an emoji comes out of it as a
    /// mask as tall as the text, a sequence as one, a flag flatter.
    #[test]
    fn an_emoji_is_a_mask_as_tall_as_the_text() {
        if face().is_none() {
            return;
        }
        let first = &rasterizers(false)[0];
        let drawn = |cluster| {
            let asked = GlyphRasterizerRequest { cluster, family: &FontFamily::Proportional, font_size_px: 30.0, subpixel_offset_px: 0.0 };
            (first.rasterize)(&asked).unwrap_or_else(|| panic!("{cluster}"))
        };
        for cluster in ["\u{1F600}", "\u{1F1E9}\u{1F1EA}", "\u{1F469}\u{200D}\u{1F467}", "\u{1F44B}\u{1F3FD}", "1\u{FE0F}\u{20E3}"] {
            let glyph = drawn(cluster);
            let [width, height] = glyph.bitmap.image.size;
            assert!(!glyph.bitmap.is_color, "{cluster}");
            assert!(width.max(height) <= 36 && height >= 18, "{cluster}: {width} × {height}");
            assert!(glyph.bitmap.image.pixels.iter().any(|p| p.a() > 200), "{cluster}");
        }
    }
}
