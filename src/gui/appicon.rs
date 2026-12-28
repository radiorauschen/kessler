//! The application's icon, drawn while it runs: a tile and a k — or, as
//! chosen, the face from the drawing or the name whole, see [`Motif`].
//!
//! The icon the system shows before kessler starts — in the Finder, the
//! Launchpad, a start menu — is fixed, black and white, and drawn by
//! `bundle/make-icon.py` in Asap. Once the
//! window is up it dresses the icon in what the window is dressed in: the k in
//! the typeface the window is set in, in the scheme's accent on its ground.
//!
//! The tile is the same shape the script draws — on a Mac straight sides
//! and superelliptic corners on Apple's grid, on GNOME and KDE their own
//! desktops' shapes, see [`Shape`] — so the icon changes colour when the
//! window opens and does not change shape.

use eframe::egui::{self, Color32};

use super::glyphs::Mask;

/// How big the icon is drawn, in pixels a side.
pub const SIDE: usize = 512;

/// How tall the k stands on its ink, as a share of the tile's face — on
/// every desktop alike, so the icon reads the same everywhere: a k set a
/// little finer, with the tile round it, as on the iPhone. The shipped
/// pictures (`LETTER` in `bundle/make-icon.py`) set it the same way; macOS
/// lays the layered icon's k over its tile and comes out the same.
const LETTER: f32 = 0.48;

/// [`LETTER`] as a share of the canvas, in the tile this desktop draws.
fn letter_share() -> f32 {
    Shape::here().letter_share()
}

/// How wide the Mac's tile is in a canvas of 1024: Apple's grid, as the
/// shipped icons. Measured beside the system's own apps in the Dock, light
/// icons, it stands as large as they do. In the dark style it can look a
/// touch smaller, its lit rim being nearly the Dock's own grey — but larger
/// it stood out among the light ones.
const MAC_TILE: f32 = 824.0;

/// The ground of the Mac's dark icons, as the system lays it under every
/// icon in that style: a grey a little lighter at the top than at the
/// bottom.
pub const DARK_GROUND: (Color32, Color32) = (Color32::from_rgb(0x21, 0x21, 0x21), Color32::from_rgb(0x0F, 0x0F, 0x0F));

/// How far the k is set by its weight rather than by its outline, across and
/// down: a k centred on its outline has its stem — most of its ink — left of
/// the middle and its bowl and legs low, and looks set too far left and too
/// low. Halfway between the two looks centred.
const BY_WEIGHT: f32 = 0.5;

/// How many looks each pixel of the tile's edge is given, each way.
const LOOKS: usize = 4;

/// What stands on the tile: the same ones, under the same names, as kessler
/// on the iPhone offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motif {
    /// The k, in the accent; a ケ in Japanese.
    Letter,
    /// The face from the drawing under „über", in the accent.
    Face,
    /// „kessler" whole, in the ink.
    Name,
    /// The same over the version, for telling which build is running: only
    /// where builds are tried out.
    Version,
}

impl Motif {
    /// Those there are to choose from.
    pub fn offered() -> &'static [Motif] {
        const ALL: [Motif; 4] = [Motif::Letter, Motif::Face, Motif::Name, Motif::Version];
        if crate::DEV {
            &ALL
        } else {
            &ALL[..3]
        }
    }

    /// From what the config says. Whatever is not offered — a name out of an
    /// older config, the version in a public build — is the letter.
    pub fn from_name(name: &str) -> Motif {
        Self::offered().iter().copied().find(|motif| motif.name() == name).unwrap_or(Motif::Letter)
    }

    /// As the config holds it.
    pub fn name(self) -> &'static str {
        match self {
            Motif::Letter => "buchstabe",
            Motif::Face => "zeichnung 1",
            Motif::Name => "schriftzug",
            Motif::Version => "version",
        }
    }

    /// As the menu says it.
    pub fn said(self) -> &'static str {
        match self {
            Motif::Letter => tr!("buchstabe"),
            Motif::Face => tr!("zeichnung 1"),
            Motif::Name => tr!("schriftzug"),
            Motif::Version => tr!("version"),
        }
    }
}

/// What an icon is drawn in: the tile's ground at its top and at its foot,
/// what stands on it, and the version's figures under the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dress {
    pub grounds: (Color32, Color32),
    pub ink: Color32,
    pub faint: Color32,
}

impl Dress {
    /// For `motif` in `theme`, under the system's icon style. Regular, the
    /// scheme's own colours, in the half `theme` is; dark, those of its dark
    /// half on the ground the system gives its dark icons; clear and tinted,
    /// white there, as the system draws the icons it tints itself.
    pub fn of(motif: Motif, theme: super::theme::Theme, style: crate::media::IconStyle) -> Dress {
        use crate::media::IconStyle;
        let theme = if style == IconStyle::Dark { theme.side(true) } else { theme };
        let (ground, ink, faint) = match motif {
            Motif::Letter | Motif::Face => {
                let (ground, accent) = theme.icon_colours();
                (ground, accent, accent)
            }
            Motif::Name | Motif::Version => name_colours(theme),
        };
        match style {
            IconStyle::Regular => Dress { grounds: (ground, ground), ink, faint },
            IconStyle::Dark => Dress { grounds: DARK_GROUND, ink, faint },
            IconStyle::Systems => Dress { grounds: DARK_GROUND, ink: Color32::WHITE, faint: Color32::from_gray(0xA0) },
        }
    }
}

/// The icon with `motif` on it at `size` pixels, four bytes each and not
/// premultiplied. Where a motif has nothing to be drawn from — Muto did not
/// come along — it is the letter. `None` without a face to draw that in.
pub fn draw(ctx: &egui::Context, motif: Motif, size: usize, shape: Shape, dress: Dress) -> Option<Vec<u8>> {
    let drawn = match motif {
        Motif::Letter => None,
        Motif::Face => face_mark(size, shape).map(|face| compose_face(size, shape, dress, &face)),
        Motif::Name => name_mark(size, shape).map(|name| compose_name(size, shape, dress, &name)),
        Motif::Version => version_marks(size, shape, env!("CARGO_PKG_VERSION")).map(|lines| compose_version(size, shape, dress, &lines)),
    };
    drawn.or_else(|| letter(ctx, size).map(|letter| compose_shaded(size, shape, dress.grounds, dress.ink, Some(&letter))))
}

/// The shape of the tile, after the desktop it is shown on. Everything in
/// canvas units, 0 … 1 across and down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// Apple's grid: 824 of 1024, straight sides and superelliptic corners
    /// — the numbers `make-icon.py` draws with. Also for every desktop that
    /// has no shape of its own.
    Mac,
    /// Adwaita's: a rounded square on GNOME's 128-unit grid, a little
    /// taller than wide, standing on an edge of itself a shade darker —
    /// the lip every GNOME application icon has under its face.
    Gnome,
    /// Breeze's: nearly the whole 48-unit grid, square, the corners only
    /// just turned.
    Kde,
}

impl Shape {
    /// The shape for the desktop this is running on.
    pub fn here() -> Shape {
        if !cfg!(target_os = "linux") {
            return Shape::Mac;
        }
        Self::for_desktop(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
    }

    /// From what `XDG_CURRENT_DESKTOP` says — a list, by colons.
    pub fn for_desktop(desktops: &str) -> Shape {
        let said = desktops.to_ascii_uppercase();
        let names: Vec<&str> = said.split(':').collect();
        if names.contains(&"KDE") {
            Shape::Kde
        } else if names.iter().any(|n| matches!(*n, "GNOME" | "GNOME-CLASSIC" | "UNITY" | "BUDGIE")) {
            Shape::Gnome
        } else {
            Shape::Mac
        }
    }

    /// The tile's face, left, top, right, bottom, and how it is cut at the
    /// corners; and where, under the face, the lip ends.
    fn outline(self) -> (Rect, Corner, f32) {
        match self {
            Shape::Mac => {
                let inset = (1024.0 - MAC_TILE) / 2.0 / 1024.0;
                let face = Rect { left: inset, top: inset, right: 1.0 - inset, bottom: 1.0 - inset };
                (face, Corner::Super { reach: 0.352 * (1.0 - 2.0 * inset), power: 2.9 }, face.bottom)
            }
            Shape::Gnome => {
                let u = 1.0 / 128.0;
                let face = Rect { left: 8.0 * u, top: 8.0 * u, right: 120.0 * u, bottom: 112.0 * u };
                (face, Corner::Round(12.0 * u), 118.0 * u)
            }
            Shape::Kde => {
                let u = 1.0 / 48.0;
                let face = Rect { left: 3.0 * u, top: 3.0 * u, right: 45.0 * u, bottom: 45.0 * u };
                (face, Corner::Round(2.5 * u), face.bottom)
            }
        }
    }

    /// How tall the k stands in this shape, as a share of the canvas:
    /// [`LETTER`] of the face's height.
    pub fn letter_share(self) -> f32 {
        let (face, _, _) = self.outline();
        LETTER * (face.bottom - face.top)
    }

    /// The tile's face as a rectangle of the canvas, 0 … 1.
    pub fn face(self) -> egui::Rect {
        let (face, _, _) = self.outline();
        egui::Rect::from_min_max(egui::pos2(face.left, face.top), egui::pos2(face.right, face.bottom))
    }

    /// Where the letter stands: in the middle of the face.
    fn middle(self) -> (f32, f32) {
        let (face, _, _) = self.outline();
        ((face.left + face.right) / 2.0, (face.top + face.bottom) / 2.0)
    }
}

#[derive(Debug, Clone, Copy)]
struct Rect {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

#[derive(Debug, Clone, Copy)]
enum Corner {
    /// A quarter of a superellipse reaching this far along each side.
    Super { reach: f32, power: f32 },
    /// A quarter circle of this radius.
    Round(f32),
}

/// Whether a point, in canvas units, is inside `rect` cut at its corners.
fn within(x: f32, y: f32, rect: Rect, corner: Corner) -> bool {
    if x < rect.left || x > rect.right || y < rect.top || y > rect.bottom {
        return false;
    }
    let reach = match corner {
        Corner::Super { reach, .. } | Corner::Round(reach) => reach,
    };
    let dx = (rect.left + reach - x).max(x - (rect.right - reach)).max(0.0);
    let dy = (rect.top + reach - y).max(y - (rect.bottom - reach)).max(0.0);
    let power = match corner {
        Corner::Super { power, .. } => power,
        Corner::Round(_) => 2.0,
    };
    (dx / reach).powf(power) + (dy / reach).powf(power) <= 1.0
}

/// How much of each pixel of a `size` canvas the tile covers, 0 … 1, and
/// how much of that is its lip.
fn tile_cover(size: usize, shape: Shape) -> Vec<(f32, f32)> {
    let (face, corner, lip) = shape.outline();
    let under = Rect { top: face.top + (lip - face.bottom), bottom: lip, ..face };
    let mut cover = vec![(0.0, 0.0); size * size];
    let looks = (LOOKS * LOOKS) as f32;
    for py in 0..size {
        for px in 0..size {
            let (mut faced, mut lipped) = (0, 0);
            for ly in 0..LOOKS {
                for lx in 0..LOOKS {
                    let x = (px as f32 + (lx as f32 + 0.5) / LOOKS as f32) / size as f32;
                    let y = (py as f32 + (ly as f32 + 0.5) / LOOKS as f32) / size as f32;
                    if within(x, y, face, corner) {
                        faced += 1;
                    } else if lip > face.bottom && within(x, y, under, corner) {
                        lipped += 1;
                    }
                }
            }
            cover[py * size + px] = ((faced + lipped) as f32 / looks, lipped as f32 / looks);
        }
    }
    cover
}

/// The icon at `size` pixels in `shape`: the tile in `ground`, its lip a
/// shade darker, and `letter` — a mask already drawn at the size it is to
/// stand — in the middle of the face in `ink`. Four bytes a pixel, not
/// premultiplied.
#[cfg(test)]
pub fn compose(size: usize, shape: Shape, ground: Color32, ink: Color32, letter: Option<&Mask>) -> Vec<u8> {
    compose_shaded(size, shape, (ground, ground), ink, letter)
}

/// The same with the ground running from the first colour at the top to the
/// second at the bottom — the dark icons' ground, [`DARK_GROUND`].
pub fn compose_shaded(size: usize, shape: Shape, grounds: (Color32, Color32), ink: Color32, letter: Option<&Mask>) -> Vec<u8> {
    let (mx, my) = shape.middle();
    let marks: Vec<Mark> = letter
        .map(|m| {
            let middle = m.width as f32 / 2.0;
            let across = middle + (weight_across(m) - middle) * BY_WEIGHT;
            let half = m.height as f32 / 2.0;
            let down = half + (weight_down(m) - half) * BY_WEIGHT;
            Mark {
                mask: m,
                left: (mx * size as f32 - across).round() as isize,
                top: (my * size as f32 - down).round() as isize,
                ink,
            }
        })
        .into_iter()
        .collect();
    compose_marks(size, shape, grounds, &marks)
}

/// One mask laid on the tile: where its top left corner stands, in pixels,
/// and in what colour.
struct Mark<'a> {
    mask: &'a Mask,
    left: isize,
    top: isize,
    ink: Color32,
}

/// The tile with each of `marks` laid on it in turn.
fn compose_marks(size: usize, shape: Shape, grounds: (Color32, Color32), marks: &[Mark]) -> Vec<u8> {
    let tile = tile_cover(size, shape);
    let lip_colour = grounds.1.lerp_to_gamma(Color32::BLACK, 0.3);
    let mut out = vec![0u8; size * size * 4];
    for y in 0..size {
        let ground = grounds.0.lerp_to_gamma(grounds.1, y as f32 / (size - 1).max(1) as f32);
        for x in 0..size {
            let at = y * size + x;
            let (cover, lip) = tile[at];
            let mut colour = if cover > 0.0 { ground.lerp_to_gamma(lip_colour, lip / cover) } else { ground };
            for mark in marks {
                let (lx, ly) = (x as isize - mark.left, y as isize - mark.top);
                if lx >= 0 && ly >= 0 && (lx as usize) < mark.mask.width && (ly as usize) < mark.mask.height {
                    let ink_cover = mark.mask.cover[ly as usize * mark.mask.width + lx as usize] as f32 / 255.0;
                    colour = colour.lerp_to_gamma(mark.ink, ink_cover);
                }
            }
            out[at * 4] = colour.r();
            out[at * 4 + 1] = colour.g();
            out[at * 4 + 2] = colour.b();
            out[at * 4 + 3] = (cover * 255.0).round() as u8;
        }
    }
    if shape == Shape::Mac {
        dress_mac(&mut out, &tile, size);
    }
    out
}

/// How wide the name stands, and the version under it, as a share of the
/// tile's face; and how far apart the two, from the foot of the name to the
/// top of the figures, as a share of its height — the iPhone's icons,
/// measured on their canvas of 1024 (790 and 92), which is all face.
const NAME_WIDE: f32 = 790.0 / 1024.0;
const VERSION_BETWEEN: f32 = 92.0 / 1024.0;

/// How far above the middle the name alone stands, as a share of the face's
/// height: a little, as letters weigh low. As on the iPhone.
const NAME_LIFT: f32 = 0.01;

/// The face in the drawing, hood and all, as a square of the drawing's own
/// pixels: its left, its top — above the picture, where there is nothing —
/// and its side. The square the iPhone's icon shows.
const FACE: (f32, f32, f32) = (334.0, -20.0, 365.0);

/// In the square's lower left corner, from this far down the drawing, its
/// next line begins. The iPhone's round corner cuts that off; a square tile
/// would show it as a speck, so it is left out.
const FACE_ENDS: i64 = 340;

/// How far the name has to stand out from the ground it is on, in the WCAG's
/// measure; and the version under it, whose tone is the scheme's third, as on
/// the iPhone — in many schemes a gray too faint to read on a tile in the
/// Dock, and there the second tone takes its place.
const NAME_LEAST: f32 = 4.5;
const VERSION_FAINT_LEAST: f32 = 3.0;

/// The colours the name is set in in `theme`: the ground every icon of that
/// scheme has — the scheme's plain one where the ink could not be read on
/// it —, the ink, and for the version its third tone or its second, see
/// [`VERSION_FAINT_LEAST`].
pub fn name_colours(theme: super::theme::Theme) -> (Color32, Color32, Color32) {
    use super::theme::contrast;
    let palette = theme.palette();
    let tone_on = |ground: Color32| [palette.faint, palette.mid].into_iter().find(|&tone| contrast(ground, tone) >= VERSION_FAINT_LEAST);
    let (own, _) = theme.icon_colours();
    match tone_on(own) {
        Some(tone) if contrast(own, palette.ink) >= NAME_LEAST => (own, palette.ink, tone),
        _ => (palette.ground, palette.ink, tone_on(palette.ground).unwrap_or(palette.mid)),
    }
}

/// `text` in one of Muto's cuts, as wide as [`NAME_WIDE`] of the face of a
/// `size` canvas in `shape`, trimmed to its ink. `None` where the cut is not
/// there to read. Figures with their open zero, as the window sets them.
fn muto_line(size: usize, shape: Shape, cut: &str, text: &str) -> Option<Mask> {
    let data = std::fs::read(super::theme::font_folder(None)?.join("Muto").join(cut)).ok()?;
    let data = if cut.contains("Mono") { super::theme::with_open_zero(&data) } else { data };
    let wide = NAME_WIDE * shape.face().width() * size as f32;
    const PROBE: usize = 200;
    let probe = inked(&super::glyphs::line_in(&data, text, PROBE)?)?;
    let tall = (PROBE as f32 * wide / probe.width.max(1) as f32).round().max(1.0) as usize;
    let first = inked(&super::glyphs::line_in(&data, text, tall)?)?;
    let tall = (tall as f32 * wide / first.width.max(1) as f32).round().max(1.0) as usize;
    inked(&super::glyphs::line_in(&data, text, tall)?)
}

/// „kessler", in Muto's medium: its bold closes up the e and the s at the
/// size of an icon, its regular goes thin there.
pub fn name_mark(size: usize, shape: Shape) -> Option<Mask> {
    muto_line(size, shape, "MutoMedium.otf", "kessler")
}

/// The two lines of the version icon: the name, and `version` under it in
/// Muto Mono's medium, as wide.
pub fn version_marks(size: usize, shape: Shape, version: &str) -> Option<(Mask, Mask)> {
    Some((name_mark(size, shape)?, muto_line(size, shape, "MutoMonoMedium.otf", version)?))
}

/// [`FACE`] out of the drawing, `wide` by `tall` pixels: as wide as it is,
/// and of its height as much as `tall` has room for, the middle of it.
fn face_in(wide: usize, tall: usize) -> Option<Mask> {
    let drawing = image::load_from_memory(super::menu::DRAWING).ok()?.to_luma8();
    let (left, top, side) = FACE;
    let seen = (side * tall as f32 / wide.max(1) as f32).round();
    let top = (top + (side - seen) / 2.0).round() as i64;
    let square = image::GrayImage::from_fn(side as u32, seen.max(1.0) as u32, |x, y| {
        let (x, y) = (left as i64 + i64::from(x), top + i64::from(y));
        let speck = y >= FACE_ENDS && (x as f32) < left + side / 3.0;
        let inside = (0..i64::from(drawing.width())).contains(&x) && (0..i64::from(drawing.height())).contains(&y);
        if inside && !speck {
            *drawing.get_pixel(x as u32, y as u32)
        } else {
            image::Luma([0])
        }
    });
    let cover = image::imageops::resize(&square, wide as u32, tall as u32, image::imageops::FilterType::Lanczos3);
    Some(Mask { width: wide, height: tall, cover: cover.into_raw() })
}

/// The face from the drawing, as large as the tile's own in a `size` canvas.
pub fn face_mark(size: usize, shape: Shape) -> Option<Mask> {
    let face = shape.face();
    let pixels = |v: f32| (v * size as f32).round() as usize;
    face_in(pixels(face.right()) - pixels(face.left()), pixels(face.bottom()) - pixels(face.top()))
}

/// The face alone on a square `side` pixels across, one byte a pixel, for
/// the menu's head — as [`letter_square`] the k.
pub fn face_square(side: usize) -> Option<Vec<u8>> {
    face_in(side, side).map(|mask| mask.cover)
}

/// The tile with the drawing's face over the whole of it.
pub fn compose_face(size: usize, shape: Shape, dress: Dress, face: &Mask) -> Vec<u8> {
    let corner = shape.face().min;
    let pixels = |v: f32| (v * size as f32).round() as isize;
    let mark = Mark { mask: face, left: pixels(corner.x), top: pixels(corner.y), ink: dress.ink };
    compose_marks(size, shape, dress.grounds, &[mark])
}

/// The tile with the name in the middle of it.
pub fn compose_name(size: usize, shape: Shape, dress: Dress, name: &Mask) -> Vec<u8> {
    let middle = shape.face().center() * size as f32;
    let lift = NAME_LIFT * shape.face().height() * size as f32;
    let mark = Mark {
        mask: name,
        left: (middle.x - name.width as f32 / 2.0).round() as isize,
        top: (middle.y - lift - name.height as f32 / 2.0).round() as isize,
        ink: dress.ink,
    };
    compose_marks(size, shape, dress.grounds, &[mark])
}

/// The version icon: the name and the version under it, the two together in
/// the middle of the tile.
pub fn compose_version(size: usize, shape: Shape, dress: Dress, lines: &(Mask, Mask)) -> Vec<u8> {
    let (name, number) = lines;
    let middle = shape.face().center() * size as f32;
    let between = (VERSION_BETWEEN * shape.face().height() * size as f32).round() as isize;
    let block = name.height as isize + between + number.height as isize;
    let top = middle.y.round() as isize - block / 2;
    let left_of = |m: &Mask| (middle.x - m.width as f32 / 2.0).round() as isize;
    let marks = [
        Mark { mask: name, left: left_of(name), top, ink: dress.ink },
        Mark { mask: number, left: left_of(number), top: top + name.height as isize + between, ink: dress.faint },
    ];
    compose_marks(size, shape, dress.grounds, &marks)
}

/// A mask cut down to where it has ink. `None` where it has none.
fn inked(mask: &Mask) -> Option<Mask> {
    let at = |x: usize, y: usize| mask.cover[y * mask.width + x] > 0;
    let rows: Vec<usize> = (0..mask.height).filter(|&y| (0..mask.width).any(|x| at(x, y))).collect();
    let columns: Vec<usize> = (0..mask.width).filter(|&x| (0..mask.height).any(|y| at(x, y))).collect();
    let (&top, &bottom) = (rows.first()?, rows.last()?);
    let (&left, &right) = (columns.first()?, columns.last()?);
    let (width, height) = (right - left + 1, bottom - top + 1);
    let cover = (top..=bottom).flat_map(|y| mask.cover[y * mask.width + left..y * mask.width + left + width].to_vec()).collect();
    Some(Mask { width, height, cover })
}

/// The tile's edge as the edge of a thick piece of glass, in canvas units of
/// 1024: where it faces the light — the upper left — and where it faces
/// away; each band is the tile less the tile blurred by that much, so it is
/// as wide as its number reaches in from the outline.
///
/// The light is caught twice, strongly on the edge facing it and more weakly
/// on the edge opposite, where it comes out of the glass again; a dark line
/// a little further in is the thickness the light bends through; and a broad
/// soft swell, lit on the same two sides and shaded on the others, is the
/// glass curving down to its edge. The same numbers `make-icon.py` uses.
const GLASS_LIGHT: (f32, f32) = (-0.55, -0.85);
/// How sharply the light falls off as the edge turns from it.
const GLASS_FACING: f32 = 1.6;
/// The catch-light: its band, and its strength facing the light and opposite.
const GLASS_CATCH: (f32, f32, f32) = (3.0, 0.95, 0.60);
/// Its softer spread, the same way round.
const GLASS_SPREAD: (f32, f32, f32) = (10.0, 0.35, 0.15);
/// A faint glow all round.
const GLASS_GLOW: (f32, f32) = (20.0, 0.06);
/// The dark line of the glass's thickness: between these two bands, this
/// strong.
const GLASS_THICK: (f32, f32, f32) = (6.0, 14.0, 0.40);
/// The shade between the catch-light and the thickness where the edge faces
/// neither way.
const GLASS_BETWEEN: (f32, f32, f32) = (4.0, 10.0, 0.12);
/// The swell: between these two bands; lit facing the light and opposite,
/// shaded elsewhere.
const GLASS_SWELL: (f32, f32) = (16.0, 44.0);
const GLASS_SWELL_LIT: (f32, f32) = (0.30, 0.18);
const GLASS_SWELL_SHADE: f32 = 0.12;

/// The shadow under the tile, in canvas units of 1024: how far down, how
/// soft, and how dark — as light as the system's own apps cast in the Dock.
const SHADOW_DOWN: f32 = 12.0;
const SHADOW_SOFT: f32 = 14.0;
const SHADOW_STRENGTH: f32 = 0.33;

/// The Mac's tile dressed as the Dock's other icons are: its edge a thick
/// piece of glass — see [`GLASS_LIGHT`] — and a soft shadow under it. The
/// ground inside the edge stays one colour and the letter stays flat.
fn dress_mac(out: &mut [u8], tile: &[(f32, f32)], size: usize) {
    let scale = size as f32 / 1024.0;
    let cover: Vec<f32> = tile.iter().map(|(c, _)| *c).collect();
    let blurred = |sigma: f32| -> Vec<f32> {
        let radius = ((sigma * scale).powi(2) + 0.25).sqrt() - 0.5;
        let radius = radius.round().max(1.0) as usize;
        let mut soft = cover.clone();
        for _ in 0..3 {
            soft = box_blur(&soft, size, radius);
        }
        soft
    };
    let band = |sigma: f32| -> Vec<f32> { cover.iter().zip(blurred(sigma)).map(|(c, s)| (c - s).clamp(0.0, 1.0)).collect() };
    let between = |a: &[f32], b: &[f32], at: usize| (b[at] - a[at]).clamp(0.0, 1.0);
    let soft = blurred(4.0);
    let light = {
        let l = GLASS_LIGHT.0.hypot(GLASS_LIGHT.1);
        (GLASS_LIGHT.0 / l, GLASS_LIGHT.1 / l)
    };
    let catch = band(GLASS_CATCH.0);
    let spread = band(GLASS_SPREAD.0);
    let glow = band(GLASS_GLOW.0);
    let (thin, thick) = (band(GLASS_THICK.0), band(GLASS_THICK.1));
    let (inside, outside) = (band(GLASS_BETWEEN.0), band(GLASS_BETWEEN.1));
    let (swell_in, swell_out) = (band(GLASS_SWELL.0), band(GLASS_SWELL.1));
    for y in 0..size {
        for x in 0..size {
            let at = y * size + x;
            let value = |dx: isize, dy: isize| {
                let (sx, sy) = ((x as isize + dx).clamp(0, size as isize - 1), (y as isize + dy).clamp(0, size as isize - 1));
                soft[sy as usize * size + sx as usize]
            };
            let (gx, gy) = ((value(1, 0) - value(-1, 0)) / 2.0, (value(0, 1) - value(0, -1)) / 2.0);
            let slope = gx.hypot(gy) + 1e-6;
            let (nx, ny) = (-gx / slope, -gy / slope);
            let towards = (nx * light.0 + ny * light.1).clamp(0.0, 1.0).powf(GLASS_FACING);
            let away = (-nx * light.0 - ny * light.1).clamp(0.0, 1.0).powf(GLASS_FACING);
            let swell = between(&swell_in, &swell_out, at);
            let lift = catch[at] * (GLASS_CATCH.1 * towards + GLASS_CATCH.2 * away)
                + spread[at] * (GLASS_SPREAD.1 * towards + GLASS_SPREAD.2 * away)
                + GLASS_GLOW.1 * glow[at]
                + swell * (GLASS_SWELL_LIT.0 * towards + GLASS_SWELL_LIT.1 * away);
            let aside = (1.0 - towards) * (1.0 - away);
            let drop = GLASS_BETWEEN.2 * between(&inside, &outside, at) * aside
                + GLASS_THICK.2 * between(&thin, &thick, at)
                + GLASS_SWELL_SHADE * swell * aside;
            if lift <= 0.0 && drop <= 0.0 {
                continue;
            }
            for c in 0..3 {
                let v = f32::from(out[at * 4 + c]) / 255.0;
                let v = (v + lift * (1.0 - v)) * (1.0 - drop);
                out[at * 4 + c] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    let down = (SHADOW_DOWN * scale).round() as usize;
    let mut shadow = vec![0.0f32; size * size];
    for y in down..size {
        shadow[y * size..(y + 1) * size].copy_from_slice(&cover[(y - down) * size..(y - down + 1) * size]);
    }
    let radius = (SHADOW_SOFT * scale / 1.7).round().max(1.0) as usize;
    for _ in 0..3 {
        shadow = box_blur(&shadow, size, radius);
    }
    for at in 0..size * size {
        let tile_alpha = cover[at];
        let shade = shadow[at] * SHADOW_STRENGTH * (1.0 - tile_alpha);
        let alpha = tile_alpha + shade;
        if alpha <= 0.0 || shade <= 0.0 {
            continue;
        }
        for c in 0..3 {
            out[at * 4 + c] = (f32::from(out[at * 4 + c]) * tile_alpha / alpha).round() as u8;
        }
        out[at * 4 + 3] = (alpha * 255.0).round().min(255.0) as u8;
    }
}

/// One box blur of `radius`, across and then down; three in a row are near
/// enough to a Gaussian.
fn box_blur(values: &[f32], size: usize, radius: usize) -> Vec<f32> {
    let width = (2 * radius + 1) as f32;
    let pass = |src: &[f32], across: bool| -> Vec<f32> {
        let mut dst = vec![0.0; src.len()];
        for line in 0..size {
            let get = |i: isize| -> f32 {
                if i < 0 || i >= size as isize {
                    return 0.0;
                }
                let i = i as usize;
                if across { src[line * size + i] } else { src[i * size + line] }
            };
            let mut sum: f32 = (-(radius as isize)..=radius as isize).map(get).sum();
            for i in 0..size {
                let at = if across { line * size + i } else { i * size + line };
                dst[at] = sum / width;
                sum += get(i as isize + radius as isize + 1) - get(i as isize - radius as isize);
            }
        }
        dst
    };
    pass(&pass(values, true), false)
}

/// The k in the window's face, at the height the icon wants it at a `size`
/// canvas — measured on its ink, so a face with tall ascenders and one with
/// short come out the same height. `None` when the window is in egui's own
/// face.
///
/// In Japanese the icon is a ケ, the first of ケスラー, drawn from the Japanese face
/// kessler brings — its bold, as the Mac's k is — since none of the window's
/// own faces has a katakana to draw it from.
pub fn letter(ctx: &egui::Context, size: usize) -> Option<Mask> {
    if crate::lang::current() == crate::lang::Lang::Ja {
        if let Some(data) = japanese_face() {
            if let Some(mask) = sized(size, |pixels| super::glyphs::letter_in(&data, 'ケ', pixels, &[("wght", KE_WEIGHT)])) {
                return Some(mask);
            }
        }
    }
    sized(size, |pixels| super::glyphs::letter(ctx, 'k', pixels))
}

/// The same letter with its ink `ink` pixels tall, for the symbol in the menu
/// bar — the k in its box there.
pub fn small_letter(ctx: &egui::Context, ink: usize) -> Option<Mask> {
    letter(ctx, (ink as f32 / letter_share()).round() as usize)
}

/// The bundled Japanese face for the icon: bold where there is one.
pub(super) fn japanese_face() -> Option<Vec<u8>> {
    let (regular, bold) = super::theme::bundled_fallback()?;
    std::fs::read(bold.unwrap_or(regular)).ok()
}

/// Where in Asap the icon's k is drawn: weight 700, width 85. The same place in
/// the shipped icon (`bundle/make-icon.py`) and the one the window draws,
/// whatever the window's own width and weight, so the k does not jump when the
/// app opens or closes. A face with axes of its own is set at the same place,
/// as far as its axes reach.
pub const ICON_AT: &[(&str, f32)] = &[("wdth", 85.0), ("wght", 700.0)];

/// How heavy the ケ is drawn, on the Japanese face's weight axis: its bold.
pub(super) const KE_WEIGHT: f32 = 700.0;

/// Once at the canvas' size to measure, once at the size that measures.
fn sized(size: usize, draw: impl Fn(f32) -> Option<Mask>) -> Option<Mask> {
    let probe = draw(size as f32)?;
    let ink = (probe.height as f32 - 2.0).max(1.0);
    draw(size as f32 * letter_share() * size as f32 / ink)
}

/// The k alone, on a square `size` pixels across, where the tile sets it:
/// its cover, one byte a pixel. For the menu's head while nothing plays, the
/// k on the plate the pictures play on — in the face the window is set in, at
/// its width and its bold, so it reads as the window's own letter rather than
/// the icon's. A face without a weight axis gives the icon's k (from its bold
/// file); Japanese the ケ as on the icon. `None` as for [`letter`].
pub fn letter_square(ctx: &egui::Context, size: usize) -> Option<Vec<u8>> {
    let own = match super::theme::weights() {
        Some((_, bold)) if crate::lang::current() != crate::lang::Lang::Ja => {
            let at = [("wdth", super::theme::font_width()), ("wght", bold)];
            sized(size, |pixels| super::glyphs::window_letter(ctx, 'k', pixels, &at))
        }
        _ => None,
    };
    let mask = match own {
        Some(mask) => mask,
        None => letter(ctx, size)?,
    };
    let middle = mask.width as f32 / 2.0;
    let across = middle + (weight_across(&mask) - middle) * BY_WEIGHT;
    let left = (size as f32 / 2.0 - across).round() as isize;
    let top = (size as f32 / 2.0 - mask.height as f32 / 2.0).round() as isize;
    let mut out = vec![0u8; size * size];
    for y in 0..size {
        for x in 0..size {
            let (lx, ly) = (x as isize - left, y as isize - top);
            if lx >= 0 && ly >= 0 && (lx as usize) < mask.width && (ly as usize) < mask.height {
                out[y * size + x] = mask.cover[ly as usize * mask.width + lx as usize];
            }
        }
    }
    Some(out)
}

/// Where a mask's ink balances, across.
fn weight_down(mask: &Mask) -> f32 {
    let (mut sum, mut moment) = (0.0f32, 0.0f32);
    for (at, &c) in mask.cover.iter().enumerate() {
        let c = c as f32;
        sum += c;
        moment += c * ((at / mask.width) as f32 + 0.5);
    }
    if sum > 0.0 { moment / sum } else { mask.height as f32 / 2.0 }
}

fn weight_across(mask: &Mask) -> f32 {
    let (mut sum, mut moment) = (0.0f32, 0.0f32);
    for (at, &c) in mask.cover.iter().enumerate() {
        let c = c as f32;
        sum += c;
        moment += c * ((at % mask.width) as f32 + 0.5);
    }
    if sum > 0.0 { moment / sum } else { mask.width as f32 / 2.0 }
}

/// The same pixels premultiplied, as the Mac wants them.
pub fn premultiplied(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = p[3] as u32;
            let m = |c: u8| ((c as u32 * a + 127) / 255) as u8;
            [m(p[0]), m(p[1]), m(p[2]), p[3]]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No scheme dresses the running icon as the closed one is — a white k on
    /// black — or the Dock could not tell the two apart.
    #[test]
    fn no_scheme_looks_closed() {
        use super::super::theme::Theme;
        let near = |c: Color32, to: u8| [c.r(), c.g(), c.b()].iter().all(|&v| v.abs_diff(to) < 24);
        for theme in Theme::all() {
            let (ground, ink) = theme.icon_colours();
            assert!(!(near(ground, 0) && near(ink, 255)), "{theme:?} looks like the closed icon");
        }
    }

    /// The version icon: „kessler" over the version, each as wide as the
    /// iPhone's sets them, the name in the scheme's ink above the figures in
    /// its third tone, on its ground.
    #[test]
    fn the_version_icon_says_name_over_number() {
        let size = 256;
        let shape = Shape::Mac;
        let lines = version_marks(size, shape, "1.5.534").expect("Muto is in fonts/");
        let (face, _, _) = shape.outline();
        let wide = NAME_WIDE * (face.right - face.left) * size as f32;
        for line in [&lines.0, &lines.1] {
            assert!((line.width as f32 - wide).abs() <= 3.0, "{} wide, wanted {wide}", line.width);
        }
        let dress = Dress::of(Motif::Version, super::super::theme::Theme::KoenHell, crate::media::IconStyle::Regular);
        let (ground, ink, faint) = (dress.grounds.0, dress.ink, dress.faint);
        let rgba = compose_version(size, shape, dress, &lines);
        let near = |at: usize, c: Color32| (0..3).all(|i| rgba[at * 4 + i].abs_diff([c.r(), c.g(), c.b()][i]) < 8);
        let (mut name_low, mut number_high) = (0, size);
        let inside = |v: f32| (v * size as f32).round() as usize;
        for y in inside(face.top) + 16..inside(face.bottom) - 16 {
            for x in inside(face.left) + 16..inside(face.right) - 16 {
                let at = y * size + x;
                if near(at, ink) {
                    name_low = name_low.max(y);
                }
                if near(at, faint) {
                    number_high = number_high.min(y);
                }
            }
        }
        assert!(name_low < number_high, "the name stands above the version: {name_low} {number_high}");
        assert!(near(size / 2 * size + size / 2, ground) || near(size / 2 * size + size / 2, ink), "the ground fills the tile");
    }

    /// Both lines of the version icon read on every scheme's ground.
    #[test]
    fn every_version_icon_is_legible() {
        use super::super::theme::{contrast, Theme};
        for theme in Theme::all() {
            let (ground, ink, faint) = name_colours(theme);
            assert!(contrast(ground, ink) >= NAME_LEAST, "{theme:?}: the name, {}", contrast(ground, ink));
            assert!(contrast(ground, faint) >= VERSION_FAINT_LEAST, "{theme:?}: the version, {}", contrast(ground, faint));
        }
    }

    /// What an older config says, and what is no icon at all, is the letter;
    /// what the menu offers is read back as itself.
    #[test]
    fn an_icon_is_read_by_its_name() {
        for &motif in Motif::offered() {
            assert_eq!(Motif::from_name(motif.name()), motif);
        }
        assert_eq!(Motif::from_name("wie die farben"), Motif::Letter);
        assert_eq!(Motif::from_name(""), Motif::Letter);
        assert_eq!(Motif::from_name(&crate::config::UiConfig::default().icon), Motif::Letter);
    }

    /// The face and the name stand on the tile in its shape on every
    /// desktop: in their colour, on the ground, and nothing past its edge.
    #[test]
    fn the_face_and_the_name_stand_on_the_tile() {
        let size = 256;
        for shape in [Shape::Mac, Shape::Gnome, Shape::Kde] {
            let tile = tile_cover(size, shape);
            for motif in [Motif::Face, Motif::Name] {
                let dress = Dress { grounds: (Color32::WHITE, Color32::WHITE), ink: Color32::BLUE, faint: Color32::BLUE };
                let rgba = match motif {
                    Motif::Face => compose_face(size, shape, dress, &face_mark(size, shape).expect("the drawing is in the program")),
                    _ => compose_name(size, shape, dress, &name_mark(size, shape).expect("Muto is in fonts/")),
                };
                let inked = (0..size * size).filter(|&n| rgba[n * 4] < 60 && rgba[n * 4 + 2] > 200 && rgba[n * 4 + 3] == 255).count();
                let bare = (0..size * size).filter(|&n| rgba[n * 4] > 240 && rgba[n * 4 + 3] == 255).count();
                assert!(inked > size * size / 200, "{shape:?} {motif:?}: {inked} inked");
                assert!(bare > size * size / 4, "{shape:?} {motif:?}: {bare} bare");
                let stray = (0..size * size).filter(|&n| tile[n].0 == 0.0 && rgba[n * 4 + 3] > 0 && rgba[n * 4 + 2] > 0).count();
                assert_eq!(stray, 0, "{shape:?} {motif:?}: ink off the tile");
            }
        }
    }

    /// Every icon in every scheme written out, to look at: a sheet for each
    /// [`Motif`] with a pair a scheme, light beside dark, as the Dock shows
    /// them, and one with every shape and icon style:
    /// `KESSLER_ICON_OUT=… cargo test every_icon_picture -- --ignored`.
    #[test]
    #[ignore]
    fn every_icon_picture() {
        use super::super::theme::Theme;
        use crate::media::IconStyle;
        let out = std::path::PathBuf::from(std::env::var("KESSLER_ICON_OUT").unwrap_or_else(|_| "icons".into()));
        std::fs::create_dir_all(&out).unwrap();
        let muto = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/Muto/MutoBold.otf")).unwrap();
        let drawn = |motif: Motif, size: usize, shape: Shape, dress: Dress| -> image::RgbaImage {
            let rgba = match motif {
                Motif::Letter => {
                    let letter = sized(size, |p| super::super::glyphs::letter_in(&muto, 'k', p, &[])).unwrap();
                    compose_shaded(size, shape, dress.grounds, dress.ink, Some(&letter))
                }
                Motif::Face => compose_face(size, shape, dress, &face_mark(size, shape).unwrap()),
                Motif::Name => compose_name(size, shape, dress, &name_mark(size, shape).unwrap()),
                Motif::Version => compose_version(size, shape, dress, &version_marks(size, shape, env!("CARGO_PKG_VERSION")).unwrap()),
            };
            image::RgbaImage::from_raw(size as u32, size as u32, rgba).unwrap()
        };
        let mut pairs: Vec<(Theme, Theme)> = Vec::new();
        for theme in Theme::all() {
            let (light, dark) = (theme.side(false), theme.side(true));
            if !pairs.contains(&(light, dark)) {
                pairs.push((light, dark));
            }
        }
        let size = 160;
        let sheet = |across: usize, down: usize| image::RgbaImage::from_pixel((across * size) as u32, (down * size) as u32, image::Rgba([0xE8, 0xE8, 0xE8, 255]));
        let across = 5;
        for &motif in Motif::offered() {
            let mut all = sheet(across * 2, pairs.len().div_ceil(across));
            for (at, (light, dark)) in pairs.iter().enumerate() {
                for (half, theme) in [light, dark].into_iter().enumerate() {
                    let tile = drawn(motif, size, Shape::Mac, Dress::of(motif, *theme, IconStyle::Regular));
                    image::imageops::overlay(&mut all, &tile, ((at % across * 2 + half) * size) as i64, (at / across * size) as i64);
                }
            }
            all.save(out.join(format!("{}.png", motif.name()))).unwrap();
        }
        let rows = [
            (Shape::Mac, IconStyle::Regular),
            (Shape::Gnome, IconStyle::Regular),
            (Shape::Kde, IconStyle::Regular),
            (Shape::Mac, IconStyle::Dark),
            (Shape::Mac, IconStyle::Systems),
        ];
        let mut all = sheet(Motif::offered().len(), rows.len());
        for (down, (shape, style)) in rows.into_iter().enumerate() {
            for (at, &motif) in Motif::offered().iter().enumerate() {
                let tile = drawn(motif, size, shape, Dress::of(motif, Theme::KoenHell, style));
                image::imageops::overlay(&mut all, &tile, (at * size) as i64, (down * size) as i64);
            }
        }
        all.save(out.join("shapes.png")).unwrap();
    }

    /// Every scheme's k stands out on its icon's ground.
    #[test]
    fn every_icon_k_is_legible() {
        use super::super::theme::{contrast, Theme};
        for theme in Theme::all() {
            if matches!(theme, Theme::Eigenes | Theme::EigenesDunkel) {
                continue;
            }
            let (ground, ink) = theme.icon_colours();
            assert!(contrast(ground, ink) >= 3.0, "{theme:?}: {}", contrast(ground, ink));
        }
    }

    /// The Mac's tile is on Apple's grid: square in the middle, rounded at
    /// the corners, nothing outside.
    #[test]
    fn the_tile_is_on_the_grid() {
        let size = 128;
        let cover = tile_cover(size, Shape::Mac);
        let at = |x: usize, y: usize| cover[y * size + x].0;
        assert_eq!(at(64, 64), 1.0);
        assert_eq!(at(2, 64), 0.0, "outside the grid");
        assert_eq!(at(64, 13), 1.0, "the straight side");
        assert_eq!(at(14, 14), 0.0, "the corner is cut");
        assert!(at(20, 20) > 0.5, "but not by much");
    }

    /// GNOME's stands on a lip; KDE's nearly fills the canvas.
    #[test]
    fn each_desktop_has_its_shape() {
        let size = 128;
        let gnome = tile_cover(size, Shape::Gnome);
        assert_eq!(gnome[64 * size + 64], (1.0, 0.0));
        assert_eq!(gnome[115 * size + 64], (1.0, 1.0), "the lip under the face");
        assert_eq!(gnome[122 * size + 64].0, 0.0);
        let kde = tile_cover(size, Shape::Kde);
        assert_eq!(kde[9 * size + 64].0, 1.0, "close to the edge");
        assert_eq!(kde[0].0, 0.0);
        assert_eq!(Shape::for_desktop("ubuntu:GNOME"), Shape::Gnome);
        assert_eq!(Shape::for_desktop("KDE"), Shape::Kde);
        assert_eq!(Shape::for_desktop("LXDE-pi-wayfire"), Shape::Mac);
        assert_eq!(Shape::for_desktop(""), Shape::Mac);
    }

    /// The letter stands in the middle in the ink; the rest is the ground.
    #[test]
    fn the_letter_stands_in_the_middle() {
        let mask = Mask { width: 4, height: 4, cover: vec![255; 16] };
        let ground = Color32::from_rgb(0, 43, 54);
        let ink = Color32::from_rgb(181, 137, 0);
        let pixels = compose(64, Shape::Mac, ground, ink, Some(&mask));
        let px = |x: usize, y: usize| &pixels[(y * 64 + x) * 4..(y * 64 + x) * 4 + 4];
        assert_eq!(px(31, 31), &[181, 137, 0, 255]);
        assert_eq!(px(20, 32), &[0, 43, 54, 255]);
        assert_eq!(px(0, 0)[3], 0);
        let pre = premultiplied(&[200, 100, 50, 128]);
        assert_eq!(pre, vec![100, 50, 25, 128]);
    }

    /// The Japanese icon's ケ can be drawn from the face kessler brings,
    /// and stands as tall as a k would.
    #[test]
    fn the_japanese_icon_has_its_ke() {
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fonts/M PLUS 1 Code/MPLUS1Code-Variable.ttf"
        ))
        .unwrap();
        let mask = sized(256, |p| super::super::glyphs::letter_in(&data, 'ケ', p, &[("wght", KE_WEIGHT)])).expect("a ケ");
        let ink = mask.cover.iter().filter(|&&c| c > 128).count();
        assert!(ink > 1000, "{ink} inked");
    }

    /// Not a test so much as a look: every shape in a few schemes, in Asap
    /// as the window first opens in it, and the last row bolder — written to
    /// `KESSLER_ICONS` (a PNG).
    #[test]
    #[ignore]
    fn icon_pictures() {
        use super::super::theme::Theme;
        let path = std::env::var("KESSLER_ICONS").unwrap_or("/tmp/icons.png".into());
        let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/Asap/Asap-Variable.ttf")).unwrap();
        let bold = font.clone();
        let size = 256;
        let letter = sized(size, |p| super::super::glyphs::letter_in(&font, 'k', p, ICON_AT)).unwrap();
        let heavy = sized(size, |p| super::super::glyphs::letter_in(&bold, 'k', p, &[("wdth", 85.0), ("wght", 900.0)])).unwrap();
        let japanese = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fonts/M PLUS 1 Code/MPLUS1Code-Variable.ttf"
        ))
        .unwrap();
        let ke = sized(size, |p| super::super::glyphs::letter_in(&japanese, 'ケ', p, &[("wght", KE_WEIGHT)])).unwrap();
        let themes = [
            Theme::SolarisiertDunkel,
            Theme::MacosHell,
            Theme::Hudson,
            Theme::Koen,
            Theme::PcEngine,
            Theme::PaysageDHiver,
            Theme::PaysageDHiverHell,
        ];
        let rows = [
            (Shape::Mac, &letter),
            (Shape::Gnome, &letter),
            (Shape::Kde, &letter),
            (Shape::Mac, &heavy),
            (Shape::Mac, &ke),
        ];
        let mut sheet = image::RgbaImage::from_pixel((size * themes.len()) as u32, (size * rows.len()) as u32, image::Rgba([128, 128, 128, 255]));
        for (row, (shape, letter)) in rows.iter().enumerate() {
            for (col, theme) in themes.iter().enumerate() {
                let p = theme.palette();
                let px = compose(size, *shape, p.ground, p.accent, Some(letter));
                let icon = image::RgbaImage::from_raw(size as u32, size as u32, px).unwrap();
                image::imageops::overlay(&mut sheet, &icon, (col * size) as i64, (row * size) as i64);
            }
        }
        sheet.save(path).unwrap();
    }

    /// Every scheme's icon in the Mac's shape, 1024 square, as the window
    /// draws it in Muto where the copy has it (else Asap) — the frames of the
    /// animated logo, written to `KESSLER_ICON_FRAMES` (a folder).
    #[test]
    #[ignore]
    fn icon_frames() {
        use super::super::theme::Theme;
        let dir = std::path::PathBuf::from(std::env::var("KESSLER_ICON_FRAMES").unwrap_or("/tmp/icon-frames".into()));
        std::fs::create_dir_all(&dir).unwrap();
        let muto = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/Muto/MutoBold.otf"));
        let size = 1024;
        let letter = match &muto {
            Ok(data) => sized(size, |p| super::super::glyphs::letter_in(data, 'k', p, &[])).unwrap(),
            Err(_) => {
                let asap = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/Asap/Asap-Variable.ttf")).unwrap();
                sized(size, |p| super::super::glyphs::letter_in(&asap, 'k', p, ICON_AT)).unwrap()
            }
        };
        for (n, theme) in Theme::all().iter().enumerate() {
            let (ground, accent) = theme.icon_colours();
            let px = compose(size, Shape::Mac, ground, accent, Some(&letter));
            let icon = image::RgbaImage::from_raw(size as u32, size as u32, px).unwrap();
            icon.save(dir.join(format!("{n:02}-{theme:?}.png"))).unwrap();
        }
    }

    /// A few schemes' icons as the regular and as the dark icon style draws
    /// them, in Muto where the copy has it, side by side on the Dock's light
    /// and dark — written to `KESSLER_DARK_ICONS`.
    #[test]
    #[ignore]
    fn dark_icons() {
        use super::super::theme::Theme;
        let path = std::env::var("KESSLER_DARK_ICONS").unwrap_or("/tmp/dark-icons.png".into());
        let muto = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/Muto/MutoBold.otf")).unwrap();
        let size = 256;
        let letter = sized(size, |p| super::super::glyphs::letter_in(&muto, 'k', p, &[])).unwrap();
        let themes = [Theme::SolarisiertDunkel, Theme::MacosHell, Theme::Hudson, Theme::Koen, Theme::PcEngine];
        let mut sheet = image::RgbaImage::from_pixel((size * themes.len()) as u32, (size * 2) as u32, image::Rgba([0xE8, 0xE8, 0xED, 255]));
        for y in size..size * 2 {
            for x in 0..size * themes.len() {
                sheet.put_pixel(x as u32, y as u32, image::Rgba([0x10, 0x10, 0x12, 255]));
            }
        }
        for (col, theme) in themes.iter().enumerate() {
            let (ground, accent) = theme.icon_colours();
            let light = compose(size, Shape::Mac, ground, accent, Some(&letter));
            let dark = compose_shaded(size, Shape::Mac, DARK_GROUND, theme.side(true).palette().accent, Some(&letter));
            for (row, px) in [light, dark].into_iter().enumerate() {
                let icon = image::RgbaImage::from_raw(size as u32, size as u32, px).unwrap();
                image::imageops::overlay(&mut sheet, &icon, (col * size) as i64, (row * size) as i64);
            }
        }
        sheet.save(path).unwrap();
    }
}
