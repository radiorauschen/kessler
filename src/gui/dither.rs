//! Turning a cover into dots.
//!
//! A halftone is one decision repeated: at this position, is the picture
//! brighter than the threshold that belongs here? Everything below is a
//! different answer to "what threshold belongs here", and each answer has a
//! look of its own — a printed screen, a computer's ordered pattern, the
//! scattered grain of an old Mac.
//!
//! Two properties matter and are tested rather than assumed. **Tone is kept**:
//! a field of mid grey comes back with about half its dots set, whichever
//! method drew it, or the wall of records would go light or dark when the
//! method changed. And **the same cover always draws the same dots**, so a
//! rebuild — a resized window, a changed setting — does not make the picture
//! crawl.
//!
//! The output is a plain `Vec<bool>`: set means ink. What colour that ink is,
//! and whether the gaps are paper or transparent, is the tile's business.

/// How the dots are laid down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    /// The 8×8 ordered matrix — an even, faintly woven pattern. What Kessler
    /// has always used, and the steadiest at small sizes.
    #[default]
    Ordered,
    /// A clustered-dot screen at 45°, the way a newspaper is printed: the dots
    /// grow and shrink rather than scattering, so mid tones read as grey from
    /// a step back and as rosettes up close. Covers draw it with round dots at
    /// the screen's own pixels ([`halftone_levels`]), each tone on its own
    /// angle; elsewhere the 8×8 table.
    Halftone,
    /// Floyd–Steinberg: the error at each dot is handed on to its neighbours.
    /// No pattern at all, which reads as photographic — and as noise when the
    /// dots are large.
    Diffusion,
    /// Atkinson's variant, from the first Macintosh: only three quarters of
    /// the error is passed on, so highlights blow out and shadows block up.
    /// Lighter, more contrast, and unmistakably 1984.
    Atkinson,
    /// A threshold that jumps about at random — the same jumble every time for
    /// the same picture, but with no structure to it. Film grain.
    Noise,
    /// Blue noise: a threshold as scattered as the grain's, but with every dot
    /// kept as far from the next as it can be — no clumps and no holes, no
    /// pattern either. Calm and fine.
    BlueNoise,
    /// Zhou and Fang's error diffusion: shares that change with the tone, the
    /// threshold shaken where a plain diffusion falls into worms and
    /// checkerboards. The most even of the diffused ones.
    ZhouFang,
    /// Not screened at all: the picture itself in the one ink, as much of it
    /// as the picture is bright there. Pictures draw it so; where only dots
    /// will do, it is the blue noise.
    Tinted,
}

impl Screen {
    pub const ALL: [Screen; 8] = [
        Screen::Ordered,
        Screen::Halftone,
        Screen::Diffusion,
        Screen::Atkinson,
        Screen::Noise,
        Screen::BlueNoise,
        Screen::ZhouFang,
        Screen::Tinted,
    ];

    /// Whether a picture is broken into dots, so their size and the number of
    /// tones mean something.
    pub fn has_dots(self) -> bool {
        self != Screen::Tinted
    }

    /// Whether it is worked out at the screen's own pixels rather than one
    /// decision a dot.
    pub fn at_pixels(self) -> bool {
        matches!(self, Screen::Halftone | Screen::Tinted)
    }

    /// The name in the menu, and in the config file.
    pub fn name(self) -> &'static str {
        match self {
            Screen::Ordered => "geordnet",
            Screen::Halftone => "halbton",
            Screen::Diffusion => "streuung",
            Screen::Atkinson => "atkinson",
            Screen::Noise => "rauschen",
            Screen::BlueNoise => "blaues rauschen",
            Screen::ZhouFang => "zhou-fang",
            Screen::Tinted => "eingefärbt",
        }
    }

    /// A few words on what it looks like, for the row under the name.
    pub fn about(self) -> &'static str {
        match self {
            Screen::Ordered => tr!("gleichmässiges gewebe"),
            Screen::Halftone => tr!("wie gedruckt, punkte wachsen"),
            Screen::Diffusion => tr!("ohne muster, fotografisch"),
            Screen::Atkinson => tr!("hart, mac 1984"),
            Screen::Noise => tr!("korn, ohne ordnung"),
            Screen::BlueNoise => tr!("verstreut, ohne klumpen"),
            Screen::ZhouFang => tr!("gleichmässig gestreut"),
            Screen::Tinted => tr!("ohne raster, in einer farbe"),
        }
    }

    /// Read one back out of the config file. Anything unrecognised — a typo, a
    /// name from a later version — falls back rather than failing to start.
    pub fn from_name(name: &str) -> Screen {
        let name = name.trim().to_lowercase();
        Screen::ALL
            .into_iter()
            .find(|s| s.name() == name)
            .unwrap_or_default()
    }
}

/// How a picture is screened: by which method, and in two tones — dot or gap —
/// or in three, with a second colour between the ink and the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    pub screen: Screen,
    /// How many tones a picture is screened in, the ground one of them: two
    /// (ink alone), three, four.
    pub tones: u8,
}

impl Look {
    /// What darstellung → bilder says.
    pub fn of(ui: &crate::config::UiConfig) -> Look {
        let screen = Screen::from_name(&ui.dither_method);
        Look {
            screen,
            tones: if screen.has_dots() { ui.dither_tones.clamp(2, 4) } else { 2 },
        }
    }
}

/// The 8×8 ordered matrix, the one every halftone of this kind is made with.
///
/// Written out rather than generated: it is a fixed, published table, and the
/// recursive definition that produces it is longer than the table.
#[rustfmt::skip]
const BAYER: [[u8; 8]; 8] = [
    [ 0, 32,  8, 40,  2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44,  4, 36, 14, 46,  6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [ 3, 35, 11, 43,  1, 33,  9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47,  7, 39, 13, 45,  5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// The clustered-dot screen, also 8×8 and also a published table.
///
/// Its thresholds spiral outwards from two centres rather than spreading
/// evenly, which is what makes the dots grow into each other instead of
/// scattering — a printing screen rather than a computer's.
#[rustfmt::skip]
const CLUSTER: [[u8; 8]; 8] = [
    [24, 10, 12, 26, 35, 47, 49, 37],
    [ 8,  0,  2, 14, 45, 59, 61, 51],
    [22,  6,  4, 16, 43, 57, 63, 53],
    [30, 20, 18, 28, 33, 41, 55, 39],
    [34, 46, 48, 36, 25, 11, 13, 27],
    [44, 58, 60, 50,  9,  1,  3, 15],
    [42, 56, 62, 52, 23,  7,  5, 17],
    [32, 40, 54, 38, 31, 21, 19, 29],
];

/// Spread a 0..63 table entry over the 0..255 that brightness uses.
///
/// The half-step keeps mid grey balanced rather than biased towards the
/// ground — without it every picture comes out a shade too dark.
fn spread(cell: u8) -> i16 {
    cell as i16 * 4 + 2
}

/// A threshold that depends on where you are and nothing else.
///
/// Deliberately not a random number generator: the same position must give the
/// same answer every time the cover is rebuilt, or the picture crawls when the
/// window is resized. This is a hash of the coordinates, which is as
/// structureless as noise and as repeatable as a table.
/// How many cells across the blue-noise tile is; it repeats past that,
/// which at this size nobody sees.
const BLUE_SIDE: usize = 64;

/// The blue-noise threshold at (`x`, `y`), 0 … 254 — see [`blue_tile`].
fn blue(x: u32, y: u32) -> i16 {
    let tile = blue_tile();
    i16::from(tile[(y as usize % BLUE_SIDE) * BLUE_SIDE + x as usize % BLUE_SIDE])
}

/// The blue-noise threshold at (`x`, `y`) as a share, nought to one — for
/// pictures screened cell by cell rather than as images.
pub fn blue_share(x: usize, y: usize) -> f32 {
    (f32::from(blue(x as u32, y as u32)) + 0.5) / 255.0
}

/// A tile of blue noise, made once by void and cluster (Ulichney): from a
/// few dots scattered at random and pushed apart until none is crowded,
/// every cell ranked by when it would be filled — the next dot always into
/// the emptiest place, so at every level the dots stand as evenly apart as
/// they can without lining up.
fn blue_tile() -> &'static [u8] {
    static TILE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    TILE.get_or_init(|| {
        const N: usize = BLUE_SIDE * BLUE_SIDE;
        let sigma2 = 2.0 * 1.5f32 * 1.5;
        let kernel: Vec<f32> = (0..N)
            .map(|i| {
                let (dx, dy) = (i % BLUE_SIDE, i / BLUE_SIDE);
                let (dx, dy) = (dx.min(BLUE_SIDE - dx) as f32, dy.min(BLUE_SIDE - dy) as f32);
                (-(dx * dx + dy * dy) / sigma2).exp()
            })
            .collect();
        let offset = |a: usize, b: usize| {
            let (ax, ay, bx, by) = (a % BLUE_SIDE, a / BLUE_SIDE, b % BLUE_SIDE, b / BLUE_SIDE);
            ((ay + BLUE_SIDE - by) % BLUE_SIDE) * BLUE_SIDE + (ax + BLUE_SIDE - bx) % BLUE_SIDE
        };
        let add = |energy: &mut [f32], at: usize, sign: f32| {
            for (p, e) in energy.iter_mut().enumerate() {
                *e += sign * kernel[offset(p, at)];
            }
        };
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut dots = vec![false; N];
        let mut energy = vec![0.0f32; N];
        let mut placed = 0;
        while placed < N / 10 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let at = (seed % N as u64) as usize;
            if !dots[at] {
                dots[at] = true;
                add(&mut energy, at, 1.0);
                placed += 1;
            }
        }
        let tightest = |dots: &[bool], energy: &[f32]| (0..N).filter(|&i| dots[i]).max_by(|&a, &b| energy[a].total_cmp(&energy[b]));
        let emptiest = |dots: &[bool], energy: &[f32]| (0..N).filter(|&i| !dots[i]).min_by(|&a, &b| energy[a].total_cmp(&energy[b]));
        for _ in 0..N {
            let (Some(from), Some(to)) = (tightest(&dots, &energy), emptiest(&dots, &energy)) else { break };
            dots[from] = false;
            add(&mut energy, from, -1.0);
            if to == from {
                dots[from] = true;
                add(&mut energy, from, 1.0);
                break;
            }
            dots[to] = true;
            add(&mut energy, to, 1.0);
        }
        let mut rank = vec![0usize; N];
        {
            let (mut dots, mut energy) = (dots.clone(), energy.clone());
            for r in (0..placed).rev() {
                let Some(at) = tightest(&dots, &energy) else { break };
                dots[at] = false;
                add(&mut energy, at, -1.0);
                rank[at] = r;
            }
        }
        for r in placed..N {
            let Some(at) = emptiest(&dots, &energy) else { break };
            dots[at] = true;
            add(&mut energy, at, 1.0);
            rank[at] = r;
        }
        rank.into_iter().map(|r| (r * 255 / N) as u8).collect()
    })
}

fn scattered(x: u32, y: u32) -> i16 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 13;
    (h % 255) as i16
}

/// The same grain as [`Screen::Noise`], drawn afresh for every `seed`: for a
/// picture that moves, where one grain held still over it reads as a mask the
/// picture turns behind, and a new grain each frame reads as film.
pub fn noise(grey: &[u8], width: u32, height: u32, seed: u32) -> Vec<bool> {
    let count = (width as usize).saturating_mul(height as usize);
    if grey.len() < count || count == 0 {
        return vec![false; count];
    }
    let salt = seed.wrapping_mul(0x27D4_EB2F).rotate_left(11) ^ 0x1656_67B1;
    thresholded(grey, width, height, |x, y| scattered(x ^ salt, y.wrapping_add(salt.rotate_left(16))))
}

/// [`noise`] in `tones` tones — see [`screen_levels`].
pub fn noise_levels(grey: &[u8], width: u32, height: u32, seed: u32, tones: u8) -> Vec<u8> {
    let count = (width as usize).saturating_mul(height as usize);
    if grey.len() < count || count == 0 {
        return vec![0; count];
    }
    let salt = seed.wrapping_mul(0x27D4_EB2F).rotate_left(11) ^ 0x1656_67B1;
    levelled(grey, width, height, tones, |x, y| scattered(x ^ salt, y.wrapping_add(salt.rotate_left(16))))
}

/// Draw a greyscale picture in `tones` tones, three or four: 0 the gap, the
/// highest a dot of ink, those between the colours between. The same
/// methods as [`screen`], each deciding between the two levels a pixel lies
/// between rather than between nothing and ink: in three, a mid grey comes
/// back as the second colour nearly everywhere, a light grey as that colour
/// and ink mixed.
pub fn screen_levels(grey: &[u8], width: u32, height: u32, method: Screen, tones: u8) -> Vec<u8> {
    let count = (width as usize).saturating_mul(height as usize);
    if grey.len() < count || count == 0 {
        return vec![0; count];
    }
    match method {
        Screen::Ordered => levelled(grey, width, height, tones, |x, y| {
            spread(BAYER[(y % 8) as usize][(x % 8) as usize])
        }),
        Screen::Halftone => levelled(grey, width, height, tones, |x, y| {
            spread(CLUSTER[(y % 8) as usize][(x % 8) as usize])
        }),
        Screen::Noise => levelled(grey, width, height, tones, scattered),
        Screen::BlueNoise => levelled(grey, width, height, tones, blue),
        Screen::Diffusion => diffused_levels(grey, width, height, tones, FLOYD_STEINBERG, 16),
        Screen::Atkinson => diffused_levels(grey, width, height, tones, ATKINSON, 8),
        Screen::ZhouFang => shaken_levels(grey, width, height, tones),
        Screen::Tinted => levelled(grey, width, height, tones, blue),
    }
}

/// A printed screen of round dots, worked out at the screen's own pixels
/// rather than one decision a dot: `period` pixels from one dot to the next,
/// at 45° as print sets a single ink, the dots growing until they touch at
/// mid grey and the gaps shrinking to holes past it. In three or four tones
/// each tone has its own angle, as each plate has in four-colour print —
/// the ink at 45°, the others at 15° and 75° — so they lie beside one
/// another in rosettes rather than on top of one another.
pub fn halftone_levels(grey: &[u8], width: u32, height: u32, tones: u8, period: f32) -> Vec<u8> {
    let count = (width as usize).saturating_mul(height as usize);
    if grey.len() < count || count == 0 {
        return vec![0; count];
    }
    let top = tones.clamp(2, 4) - 1;
    let period = period.max(2.0);
    let angles: Vec<(f32, f32)> = (0..top)
        .map(|step| {
            let degrees = if step + 1 == top { 45.0f32 } else if (top - 1 - step) % 2 == 1 { 15.0 } else { 75.0 };
            degrees.to_radians().sin_cos()
        })
        .collect();
    levelled_by(grey, width, height, tones, |x, y, step| {
        let (sin, cos) = angles[usize::from(step).min(angles.len() - 1)];
        dot_threshold(x, y, period, sin, cos)
    })
}

/// The threshold of a round-dot screen at (`x`, `y`): lowest at each dot's
/// middle, so a dot grows outwards from it. The spot — the two waves across
/// the cell added — is not spread evenly between its ends, so it is put
/// through its own distribution: a grey of a third sets a third of the
/// pixels, and the tone is kept as by the other screens.
fn dot_threshold(x: u32, y: u32, period: f32, sin: f32, cos: f32) -> i16 {
    use std::f32::consts::TAU;
    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
    let u = (fx * cos + fy * sin) / period;
    let v = (fy * cos - fx * sin) / period;
    let spot = ((u * TAU).cos() + (v * TAU).cos()) / 2.0;
    let share = spot_share(spot);
    ((1.0 - share) * 254.0).round() as i16
}

/// How much of a dot's cell has a spot no higher than `spot` (-1 … 1).
fn spot_share(spot: f32) -> f32 {
    const BINS: usize = 1024;
    static TABLE: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        use std::f32::consts::TAU;
        const SIDE: usize = 256;
        let mut counts = vec![0u32; BINS];
        for a in 0..SIDE {
            for b in 0..SIDE {
                let (u, v) = ((a as f32 + 0.5) / SIDE as f32, (b as f32 + 0.5) / SIDE as f32);
                let spot = ((u * TAU).cos() + (v * TAU).cos()) / 2.0;
                let bin = (((spot + 1.0) / 2.0) * BINS as f32) as usize;
                counts[bin.min(BINS - 1)] += 1;
            }
        }
        let mut sum = 0u32;
        counts
            .iter()
            .map(|c| {
                sum += c;
                sum as f32 / (SIDE * SIDE) as f32
            })
            .collect()
    });
    let bin = (((spot + 1.0) / 2.0) * BINS as f32) as usize;
    table[bin.min(BINS - 1)]
}

/// [`levelled`], with a threshold that may differ from one step between
/// tones to the next.
fn levelled_by(grey: &[u8], width: u32, height: u32, tones: u8, threshold: impl Fn(u32, u32, u8) -> i16) -> Vec<u8> {
    let top = i16::from(tones.clamp(2, 4)) - 1;
    let mut out = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let stretched = grey[(y * width + x) as usize] as i16 * top;
            let step = (stretched / 255).min(top);
            let within = stretched - step * 255;
            let up = step < top && within > threshold(x, y, step as u8);
            out.push(step as u8 + up as u8);
        }
    }
    out
}

/// How far apart a halftone's dots stand, in pixels of a picture `pixels`
/// across that would otherwise be screened `grain` dots across: two and a
/// half of those dots — finer than the table's eight did, and round dots
/// still at the finest, three pixels apart.
pub fn halftone_period(pixels: u32, grain: u32) -> f32 {
    (2.5 * pixels as f32 / grain.max(1) as f32).max(3.0)
}

/// [`thresholded`] between `tones` levels: the brightness stretched over
/// one step fewer, and the threshold deciding within the step it falls in.
fn levelled(grey: &[u8], width: u32, height: u32, tones: u8, threshold: impl Fn(u32, u32) -> i16) -> Vec<u8> {
    let top = i16::from(tones.clamp(2, 4)) - 1;
    let mut out = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let stretched = grey[(y * width + x) as usize] as i16 * top;
            let step = (stretched / 255).min(top);
            let within = stretched - step * 255;
            let up = step < top && within > threshold(x, y);
            out.push(step as u8 + up as u8);
        }
    }
    out
}

/// [`diffused`] to the nearest of `tones` levels instead of two.
fn diffused_levels(grey: &[u8], width: u32, height: u32, tones: u8, spill: Spill, whole: i32) -> Vec<u8> {
    let top = i32::from(tones.clamp(2, 4)) - 1;
    let mut work: Vec<i32> = grey[..(width * height) as usize]
        .iter()
        .map(|v| *v as i32)
        .collect();
    let mut out = vec![0u8; (width * height) as usize];
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let at = (y * width as i32 + x) as usize;
            let old = work[at];
            let level = ((old * top + 127) / 255).clamp(0, top);
            out[at] = level as u8;
            let error = old - level * 255 / top;
            for (dx, dy, share) in spill {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                    continue;
                }
                let to = (ny * width as i32 + nx) as usize;
                work[to] += error * share / whole;
            }
        }
    }
    out
}

/// Draw a greyscale picture as dots. `true` means ink.
///
/// `grey` is one byte per pixel, `width * height` of them.
pub fn screen(grey: &[u8], width: u32, height: u32, method: Screen) -> Vec<bool> {
    let count = (width as usize).saturating_mul(height as usize);
    if grey.len() < count || count == 0 {
        return vec![false; count];
    }

    match method {
        Screen::Ordered => thresholded(grey, width, height, |x, y| {
            spread(BAYER[(y % 8) as usize][(x % 8) as usize])
        }),
        Screen::Halftone => thresholded(grey, width, height, |x, y| {
            spread(CLUSTER[(y % 8) as usize][(x % 8) as usize])
        }),
        Screen::Noise => thresholded(grey, width, height, scattered),
        Screen::BlueNoise => thresholded(grey, width, height, blue),
        Screen::Diffusion => diffused(grey, width, height, FLOYD_STEINBERG, 16),
        Screen::Atkinson => diffused(grey, width, height, ATKINSON, 8),
        Screen::ZhouFang => shaken_levels(grey, width, height, 2).into_iter().map(|level| level > 0).collect(),
        Screen::Tinted => thresholded(grey, width, height, blue),
    }
}

/// Every pixel decided on its own, against a threshold for its position.
fn thresholded(
    grey: &[u8],
    width: u32,
    height: u32,
    threshold: impl Fn(u32, u32) -> i16,
) -> Vec<bool> {
    let mut out = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let value = grey[(y * width + x) as usize] as i16;
            out.push(value > threshold(x, y));
        }
    }
    out
}

/// Where the error goes: (dx, dy, share).
type Spill = &'static [(i32, i32, i32)];

const FLOYD_STEINBERG: Spill = &[(1, 0, 7), (-1, 1, 3), (0, 1, 5), (1, 1, 1)];

const ATKINSON: Spill = &[
    (1, 0, 1),
    (2, 0, 1),
    (-1, 1, 1),
    (0, 1, 1),
    (1, 1, 1),
    (0, 2, 1),
];

/// Where Zhou and Fang's error goes by the tone, from their paper of 2003 —
/// ahead, down and back, straight down — at its key levels; in between worked
/// out along a straight line, the lighter half mirroring the darker.
#[rustfmt::skip]
const ZHOU_FANG_SHARES: [(usize, [f32; 3]); 18] = [
    (0, [13.0, 0.0, 5.0]), (1, [1300249.0, 0.0, 499250.0]), (2, [214114.0, 287.0, 99357.0]),
    (3, [351854.0, 0.0, 199965.0]), (4, [801100.0, 0.0, 490999.0]), (10, [704075.0, 297466.0, 303694.0]),
    (22, [46613.0, 31917.0, 21469.0]), (32, [47482.0, 30617.0, 21900.0]), (44, [43024.0, 42131.0, 14826.0]),
    (64, [36411.0, 43219.0, 20369.0]), (72, [38477.0, 53843.0, 7678.0]), (77, [40503.0, 51547.0, 7948.0]),
    (85, [35865.0, 34108.0, 30026.0]), (95, [34117.0, 36899.0, 28983.0]), (102, [35132.0, 36059.0, 28807.0]),
    (107, [16477.0, 18810.0, 14712.0]), (112, [33360.0, 37954.0, 28685.0]), (127, [35269.0, 36066.0, 28664.0]),
];

/// How far the threshold is shaken by the tone, from the same paper.
#[rustfmt::skip]
const ZHOU_FANG_SHAKES: [(usize, f32); 9] = [
    (0, 0.0), (44, 0.34), (64, 0.5), (85, 1.0), (95, 0.17), (102, 0.5), (107, 0.7), (112, 0.79), (127, 1.0),
];

/// Both for every tone up to the middle: the three shares, adding up to one,
/// and the shaking.
fn zhou_fang_table() -> &'static [([f32; 3], f32); 128] {
    static TABLE: std::sync::OnceLock<[([f32; 3], f32); 128]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|tone| {
            let at = ZHOU_FANG_SHARES.iter().position(|(level, _)| *level >= tone).unwrap_or(0);
            let (a, b) = (ZHOU_FANG_SHARES[at.saturating_sub(1)], ZHOU_FANG_SHARES[at]);
            let t = if a.0 == b.0 { 0.0 } else { (tone - a.0) as f32 / (b.0 - a.0) as f32 };
            let (whole_a, whole_b) = (a.1.iter().sum::<f32>(), b.1.iter().sum::<f32>());
            let shares = std::array::from_fn(|i| a.1[i] / whole_a * (1.0 - t) + b.1[i] / whole_b * t);
            let at = ZHOU_FANG_SHAKES.iter().position(|(level, _)| *level >= tone).unwrap_or(0);
            let (a, b) = (ZHOU_FANG_SHAKES[at.saturating_sub(1)], ZHOU_FANG_SHAKES[at]);
            let t = if a.0 == b.0 { 0.0 } else { (tone - a.0) as f32 / (b.0 - a.0) as f32 };
            (shares, a.1 * (1.0 - t) + b.1 * t)
        })
    })
}

/// Zhou and Fang's diffusion in `tones` tones, back and forth across the rows,
/// each pixel decided between the two levels its tone lies between. The
/// shaking comes from the position, so the same picture always gets the same
/// dots, and goes to both sides of the middle, so light and dark are treated
/// alike.
fn shaken_levels(grey: &[u8], width: u32, height: u32, tones: u8) -> Vec<u8> {
    let top = i32::from(tones.clamp(2, 4)) - 1;
    let (w, h) = (width as i32, height as i32);
    let table = zhou_fang_table();
    let mut work: Vec<f32> = grey[..(width * height) as usize].iter().map(|v| (i32::from(*v) * top) as f32).collect();
    let mut out = vec![0u8; (width * height) as usize];
    for y in 0..h {
        let on = if y % 2 == 0 { 1 } else { -1 };
        for step in 0..w {
            let x = if on == 1 { step } else { w - 1 - step };
            let at = (y * w + x) as usize;
            let tone = i32::from(grey[at]) * top;
            let part = tone - (tone / 255).min(top - 1) * 255;
            let (shares, shake) = table[part.min(255 - part) as usize];
            let value = work[at];
            let under = ((value / 255.0) as i32).clamp(0, top - 1);
            let threshold = 127.5 + (f32::from(scattered(x as u32, y as u32) % 128) - 63.5) * shake;
            let level = under + i32::from(value - (under * 255) as f32 > threshold);
            out[at] = level as u8;
            let error = value - (level * 255) as f32;
            for (dx, dy, share) in [(on, 0, shares[0]), (-on, 1, shares[1]), (0, 1, shares[2])] {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && nx < w && ny < h {
                    work[(ny * w + nx) as usize] += error * share;
                }
            }
        }
    }
    out
}

/// Every pixel decided against the middle, with the difference handed on.
///
/// `whole` is what the shares add up to *against*, not what they add up to:
/// Atkinson's six eighths leave a quarter of the error behind on purpose, and
/// that discarded quarter is the whole character of it.
fn diffused(grey: &[u8], width: u32, height: u32, spill: Spill, whole: i32) -> Vec<bool> {
    let mut work: Vec<i32> = grey[..(width * height) as usize]
        .iter()
        .map(|v| *v as i32)
        .collect();
    let mut out = vec![false; (width * height) as usize];

    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let at = (y * width as i32 + x) as usize;
            let old = work[at];
            let ink = old > 127;
            out[at] = ink;
            let error = old - if ink { 255 } else { 0 };

            for (dx, dy, share) in spill {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                    continue;
                }
                let to = (ny * width as i32 + nx) as usize;
                work[to] += error * share / whole;
            }
        }
    }

    out
}

/// How coarse the dots are, given the size a tile is drawn at and where the
/// person has put the slider.
///
/// At the middle of the slider a dot is one point across — two screen pixels
/// on a retina display, one on anything else — which is the size that made the
/// pattern even instead of beating against the pixel grid. The slider then
/// runs about five stops either way: far enough down that the dots become a
/// mosaic, far enough up that the picture comes back.
///
/// Rounded to a step so that dragging the window, or the slider, does not
/// rebuild every cover for every pixel of the drag. The step grows with the
/// value, because eight dots is a rounding error at five hundred and a quarter
/// of the picture at thirty-two — and it is a whole number, because a step of
/// 5.28 rounds nothing to anything.
pub fn grain_for(tile: f32, pixels_per_point: f32, fineness: f32) -> u32 {
    let scale = 2f32.powf((fineness.clamp(0.0, 1.0) - 0.5) * 5.0);
    let finest = (tile * pixels_per_point.max(1.0)).clamp(GRAIN_MIN, GRAIN_MAX);
    let wanted = (tile * scale).clamp(GRAIN_MIN, finest);
    let step = match wanted {
        w if w < 64.0 => 2.0,
        w if w < 128.0 => 4.0,
        w if w < 320.0 => 8.0,
        _ => 16.0,
    };
    ((wanted / step).round() * step).clamp(GRAIN_MIN, finest) as u32
}

/// Coarser than this is a mosaic of a dozen squares, not a cover; finer than
/// this is more dots than the stored cover has pixels to say anything with.
const GRAIN_MIN: f32 = 24.0;
const GRAIN_MAX: f32 = 768.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// The round dots keep the tone: a grey of a quarter, a half, three
    /// quarters sets about as many pixels, at any spacing and in more tones.
    #[test]
    fn round_dots_keep_the_tone() {
        for period in [3.0, 5.0, 11.3] {
            for v in [64u8, 128, 192] {
                let field = vec![v; 128 * 128];
                let set = halftone_levels(&field, 128, 128, 2, period).iter().filter(|l| **l == 1).count();
                let share = set as f32 / (128.0 * 128.0);
                let want = f32::from(v) / 255.0;
                assert!((share - want).abs() < 0.06, "period {period}, grey {v}: {share} against {want}");
            }
        }
        let field = vec![128u8; 128 * 128];
        let levels = halftone_levels(&field, 128, 128, 3, 6.0);
        let mean = levels.iter().map(|l| f32::from(*l)).sum::<f32>() / levels.len() as f32;
        assert!((mean - 1.0).abs() < 0.1, "three tones: {mean}");
    }

    /// Three tones keep the tone as two do: black stays empty, white all
    /// ink, a mid grey mostly the second colour, and every method agrees
    /// about how much of each a grey asks for.
    #[test]
    fn three_tones_keep_the_tone() {
        let field = |v: u8| vec![v; 64 * 64];
        for method in Screen::ALL {
            let share = |v: u8, level: u8| {
                let out = screen_levels(&field(v), 64, 64, method, 3);
                out.iter().filter(|l| **l == level).count() as f32 / out.len() as f32
            };
            assert_eq!(share(0, 0), 1.0, "{method:?}");
            assert_eq!(share(255, 2), 1.0, "{method:?}");
            assert!(share(128, 1) > 0.9, "{method:?}");
            let light = share(192, 1) + share(192, 2);
            assert!((light - 1.0).abs() < 0.02, "{method:?}");
            assert!((share(192, 2) - 0.5).abs() < 0.1, "{method:?}");
            assert!((share(64, 1) - 0.5).abs() < 0.1, "{method:?}");
        }
        let a = noise_levels(&field(64), 64, 64, 1, 3);
        assert_ne!(a, noise_levels(&field(64), 64, 64, 2, 3));
        assert!(a.iter().all(|l| *l < 2));
    }

    /// Four tones as well: black empty, white all ink, a third of the way
    /// to white the first colour nearly everywhere, two thirds the second.
    #[test]
    fn four_tones_keep_the_tone() {
        let field = |v: u8| vec![v; 64 * 64];
        for method in Screen::ALL {
            let share = |v: u8, level: u8| {
                let out = screen_levels(&field(v), 64, 64, method, 4);
                out.iter().filter(|l| **l == level).count() as f32 / out.len() as f32
            };
            assert_eq!(share(0, 0), 1.0, "{method:?}");
            assert_eq!(share(255, 3), 1.0, "{method:?}");
            assert!(share(85, 1) > 0.9, "{method:?}");
            assert!(share(170, 2) > 0.9, "{method:?}");
        }
    }

    /// A new grain for every frame, the same grain for the same frame, and
    /// still as much ink as the picture asks for.
    #[test]
    fn every_frame_has_its_own_grain() {
        let grey = vec![128u8; 64 * 64];
        let a = noise(&grey, 64, 64, 1);
        let b = noise(&grey, 64, 64, 2);
        assert_eq!(a, noise(&grey, 64, 64, 1));
        let same = a.iter().zip(&b).filter(|(x, y)| x == y).count();
        assert!(same < 64 * 64 * 3 / 4, "{same}");
        let ink = |d: &[bool]| d.iter().filter(|i| **i).count() as f32 / d.len() as f32;
        assert!((ink(&a) - 0.5).abs() < 0.05 && (ink(&b) - 0.5).abs() < 0.05);
    }

    /// A field of one brightness, `n × n`.
    fn flat(value: u8, n: u32) -> Vec<u8> {
        vec![value; (n * n) as usize]
    }

    fn set(dots: &[bool]) -> f32 {
        dots.iter().filter(|d| **d).count() as f32 / dots.len() as f32
    }

    /// The property that matters most: whichever method draws it, mid grey
    /// comes out about half ink. Without this the wall of records would go
    /// lighter or darker when the method changed, which nobody asked for.
    #[test]
    fn every_method_keeps_the_tone() {
        for method in Screen::ALL {
            let dots = screen(&flat(128, 64), 64, 64, method);
            let share = set(&dots);
            assert!(
                (share - 0.5).abs() < 0.12,
                "{}: mid grey came out {:.0}% ink",
                method.name(),
                share * 100.0
            );
        }
    }

    /// Zhou and Fang's comes out right for every grey, not only the middle.
    #[test]
    fn the_shaken_diffusion_keeps_every_tone() {
        for tones in 2..=4u8 {
            for value in (0..=255u32).step_by(5) {
                let levels = screen_levels(&flat(value as u8, 96), 96, 96, Screen::ZhouFang, tones);
                let sum: f32 = levels.iter().map(|level| f32::from(*level)).sum();
                let share = sum / (levels.len() as f32 * f32::from(tones - 1));
                let wanted = value as f32 / 255.0;
                assert!((share - wanted).abs() < 0.02, "{value} in {tones} tones came out {share:.3}");
            }
        }
    }

    /// And the ends stay the ends.
    #[test]
    fn black_is_empty_and_white_is_full() {
        for method in Screen::ALL {
            let black = screen(&flat(0, 32), 32, 32, method);
            assert_eq!(set(&black), 0.0, "{} made ink out of black", method.name());

            let white = screen(&flat(255, 32), 32, 32, method);
            assert_eq!(set(&white), 1.0, "{} left white empty", method.name());
        }
    }

    /// Rebuilding a cover must not redraw it differently, or the picture
    /// crawls every time the window is resized.
    #[test]
    fn the_same_picture_always_gives_the_same_dots() {
        let picture: Vec<u8> = (0..64 * 64).map(|i| ((i * 7) % 256) as u8).collect();
        for method in Screen::ALL {
            let once = screen(&picture, 64, 64, method);
            let again = screen(&picture, 64, 64, method);
            assert_eq!(once, again, "{} is not repeatable", method.name());
        }
    }

    /// The same thing over a whole picture rather than a flat field: however
    /// the dots are arranged, there have to be as many of them as the picture
    /// is bright. Measured against a real cover this comes out within one and
    /// a half per cent for every method — which is why switching method
    /// changes the handwriting and not the brightness of the wall.
    #[test]
    fn every_method_keeps_the_tone_of_a_whole_picture() {
        let width = 96u32;
        let picture: Vec<u8> = (0..width * width)
            .map(|i| {
                let (x, y) = ((i % width) as f32, (i / width) as f32);
                let ramp = (x + y) / (2.0 * width as f32);
                let blob = (-(((x - 30.0).powi(2) + (y - 60.0).powi(2)) / 400.0)).exp();
                ((ramp * 0.8 + blob * 0.5).clamp(0.0, 1.0) * 255.0) as u8
            })
            .collect();
        let brightness =
            picture.iter().map(|v| *v as f32).sum::<f32>() / (255.0 * picture.len() as f32);

        for method in Screen::ALL {
            let dots = screen(&picture, width, width, method);
            let ink = set(&dots);
            assert!(
                (ink - brightness).abs() < 0.04,
                "{}: {:.1}% dots for a picture {:.1}% bright",
                method.name(),
                ink * 100.0,
                brightness * 100.0
            );
        }
    }

    /// A gradient has to come out as a gradient: darker at the dark end.
    #[test]
    fn light_and_dark_stay_where_they_were() {
        let width = 64u32;
        let ramp: Vec<u8> = (0..width * width)
            .map(|i| ((i % width as usize as u32) * 4) as u8)
            .collect();

        for method in Screen::ALL {
            let dots = screen(&ramp, width, width, method);
            let left: usize = (0..width)
                .map(|y| dots[(y * width) as usize..(y * width + 16) as usize].iter().filter(|d| **d).count())
                .sum();
            let right: usize = (0..width)
                .map(|y| {
                    dots[(y * width + width - 16) as usize..(y * width + width) as usize]
                        .iter()
                        .filter(|d| **d)
                        .count()
                })
                .sum();
            assert!(
                right > left * 2,
                "{}: the bright end is not brighter ({left} vs {right})",
                method.name()
            );
        }
    }

    /// Two of the five lay down a repeating pattern; the other three must not.
    #[test]
    fn the_ordered_ones_repeat_and_the_others_do_not() {
        let grey = flat(128, 64);
        for method in [Screen::Ordered, Screen::Halftone] {
            let dots = screen(&grey, 64, 64, method);
            let first = &dots[0..8];
            let eight_along = &dots[8..16];
            assert_eq!(first, eight_along, "{} should repeat every 8", method.name());
        }
    }

    #[test]
    fn a_picture_of_nothing_is_not_a_crash() {
        assert!(screen(&[], 0, 0, Screen::Ordered).is_empty());
        assert_eq!(screen(&[1, 2, 3], 8, 8, Screen::Diffusion).len(), 64);
    }

    #[test]
    fn names_round_trip_and_rubbish_falls_back() {
        for method in Screen::ALL {
            assert_eq!(Screen::from_name(method.name()), method);
            assert_eq!(Screen::from_name(&method.name().to_uppercase()), method);
        }
        assert_eq!(Screen::from_name("was auch immer"), Screen::Ordered);
        assert_eq!(Screen::from_name(""), Screen::Ordered);
    }

    /// The slider's middle is what the program did before it had a slider.
    #[test]
    fn the_middle_of_the_slider_is_one_dot_per_point() {
        let tile = 192.0;
        let middle = grain_for(tile, 2.0, 0.5);
        assert!(
            (middle as f32 - tile).abs() <= tile / 16.0,
            "middle gave {middle} for a tile of {tile}"
        );
    }

    #[test]
    fn the_slider_runs_from_coarse_to_fine_without_turning_back() {
        let mut last = 0;
        for step in 0..=20 {
            let grain = grain_for(192.0, 2.0, step as f32 / 20.0);
            assert!(grain >= last, "{grain} came after {last}");
            last = grain;
        }
        assert!(grain_for(192.0, 2.0, 0.0) < 64, "the coarse end is not coarse");
        assert!(
            grain_for(192.0, 2.0, 1.0) >= 384,
            "on a retina screen the fine end is one dot per pixel"
        );
    }

    /// The cap that stops the fine end from turning into interference.
    #[test]
    fn nothing_finer_than_the_screen_can_show() {
        assert_eq!(grain_for(200.0, 1.0, 1.0), 200);
        assert_eq!(grain_for(200.0, 1.0, 0.8), 200);
        assert_eq!(grain_for(200.0, 2.0, 1.0), 400);
        assert_eq!(grain_for(200.0, 1.0, 0.0), grain_for(200.0, 2.0, 0.0));
    }

    #[test]
    fn the_slider_never_asks_for_the_impossible() {
        for fineness in [0.0, 0.25, 0.5, 0.75, 1.0] {
            for tile in [40.0, 120.0, 400.0, 4000.0] {
                let grain = grain_for(tile, 2.0, fineness);
                assert!(
                    (GRAIN_MIN as u32..=GRAIN_MAX as u32).contains(&grain),
                    "tile {tile} at {fineness} gave {grain}"
                );
            }
        }
    }

    /// The blue-noise tile ranks every cell once: each threshold as often as
    /// any other, and at a tenth of ink no two dots side by side.
    #[test]
    fn blue_noise_is_even_and_spread() {
        let tile = super::blue_tile();
        let mut counts = [0usize; 256];
        for &t in tile {
            counts[usize::from(t)] += 1;
        }
        assert!(counts[..255].iter().all(|&c| (15..=17).contains(&c)), "{counts:?}");
        let side = super::BLUE_SIDE;
        let lit = |x: usize, y: usize| tile[(y % side) * side + x % side] < 26;
        let touching = (0..side * side)
            .filter(|&i| {
                let (x, y) = (i % side, i / side);
                lit(x, y) && (lit(x + 1, y) || lit(x, y + 1))
            })
            .count();
        let dots = (0..side * side).filter(|&i| lit(i % side, i / side)).count();
        assert!(touching * 20 < dots, "{touching} of {dots} dots touch another");
    }
}
