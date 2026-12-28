//! How the timeline is drawn: a thin rule, with a stroke where a chapter
//! begins, with the chapters as discs on it, or with their numbers beside it
//! and an arrow at the one playing — `[ui] timeline`. The last two are the
//! iPhone's; there the rule with the numbers is a thick bar, as it stands in a
//! large view, and here it is as thin as the others.
//!
//! Only the drawing, and where the marks stand; what a hand does to it is in
//! [`super::controls::progress_rule`]. The menu's page shows the same drawing
//! with an episode that is not there.

use super::*;

/// The looks to choose from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineLook {
    /// A stroke out of the rule where each chapter begins; its number while
    /// it is pointed at.
    Strokes,
    /// A dot on the rule for each chapter, the one playing a disc with its
    /// number, in a colour of its own; under the pointer all of them discs.
    Discs,
    /// The chapters' numbers beside the rule, and an arrow out of it at the
    /// one playing.
    Arrow,
}

impl TimelineLook {
    pub const ALL: [TimelineLook; 3] = [Self::Strokes, Self::Discs, Self::Arrow];

    /// Read the setting back; anything unknown is the strokes.
    pub fn of(ui: &crate::config::UiConfig) -> Self {
        Self::ALL.into_iter().find(|look| look.key() == ui.timeline.trim()).unwrap_or(Self::Strokes)
    }

    /// What the config file calls it, and the menu in German.
    pub fn key(self) -> &'static str {
        match self {
            Self::Strokes => "striche",
            Self::Discs => "kreise",
            Self::Arrow => "pfeil",
        }
    }
}

/// How wide a disc is with one figure in it, what parts it from the next, and
/// what a number of more figures has beside it.
const DISC: f32 = 14.0;
const DISC_GAP: f32 = 1.5;
const DISC_BESIDE: f32 = 3.5;

/// One not playing: a dot, still wider than the rule is thick.
const DOT: f32 = 6.0;

/// The size of the figures in a disc.
const DISC_FIGURES: f32 = 8.5;

/// How far beside a disc's middle a click still means it.
const DISC_REACH: f32 = DISC / 2.0 + 2.0;

/// How long a disc takes to grow or shrink, and how long the arrow takes to
/// come out of the rule — quicker while the rule is held.
const DISC_SECS: f32 = 0.4;
const ARROW_SECS: f32 = 0.35;
const ARROW_SECS_HELD: f32 = 0.15;

/// The air between the rule and what stands beside it: the numbers, the arrow,
/// and between the arrow and the number it pushes away.
const NUMBERS_OFF: f32 = 5.0;

/// How far a number may stand off its place, in figures.
const NUMBER_ASIDE: f32 = 2.75;

/// A chapter's mark: which one, and where it stands along the rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Mark {
    pub(super) chapter: usize,
    pub(super) x: f32,
}

/// The chapter at `share` of the way, if one has begun by then.
fn chapter_at(starts: &[f32], share: f32) -> Option<usize> {
    starts.iter().rposition(|start| *start <= share)
}

/// Every mark side by side: each at its place, moved only as far as those
/// beside it and the rule's ends ask, `wide` telling how wide one is and `gap`
/// what parts two. Where that would take one further than `most`, some are
/// left out, never the one playing.
fn spread(marks: Vec<Mark>, current: Option<usize>, wide: impl Fn(usize) -> f32, gap: f32, most: f32, width: f32) -> Vec<Mark> {
    let mut kept = marks;
    while let Some(last) = kept.len().checked_sub(1) {
        let half = |i: usize| wide(kept[i].chapter) / 2.0;
        let mut at: Vec<f32> = kept.iter().map(|mark| mark.x).collect();
        for i in 0..=last {
            let least = if i == 0 { half(0) } else { at[i - 1] + half(i - 1) + gap + half(i) };
            at[i] = at[i].max(least);
        }
        for i in (0..=last).rev() {
            let end = if i == last { width - half(last) } else { at[i + 1] - half(i + 1) - gap - half(i) };
            at[i] = at[i].min(end);
        }
        let off = |i: usize| (at[i] - kept[i].x).abs();
        let worst = (0..=last).filter(|i| last > 0 && off(*i) > most).max_by(|a, b| off(*a).total_cmp(&off(*b)));
        let Some(worst) = worst else {
            return kept.iter().zip(at).map(|(mark, x)| Mark { x, ..*mark }).collect();
        };
        let goes = if Some(kept[worst].chapter) != current {
            worst
        } else if (at[worst] > kept[worst].x && worst > 0) || worst == last {
            worst - 1
        } else {
            worst + 1
        };
        kept.remove(goes);
    }
    Vec::new()
}

/// The chapter a hand at `x` means: the nearest, if near enough.
fn meant(marks: &[Mark], x: f32, reach: f32) -> Option<usize> {
    marks
        .iter()
        .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
        .filter(|mark| (mark.x - x).abs() <= reach)
        .map(|mark| mark.chapter)
}

/// How many figures a chapter's number has.
fn figures(chapter: usize) -> f32 {
    (chapter + 1).to_string().len() as f32
}

fn disc_wide(chapter: usize, figure: f32) -> f32 {
    (figures(chapter) * figure + 2.0 * DISC_BESIDE).max(DISC)
}

/// Which colour the disc of the chapter playing has: the heads', or the first
/// other that reads on the ground and is not taken for the accent the heard
/// ones and the rule have.
fn playing_disc(palette: &Palette) -> Color32 {
    [palette.heading(), palette.ink, palette.mid]
        .into_iter()
        .find(|colour| parted(*colour, palette.accent) > 0.35 && theme::contrast(*colour, palette.ground) >= 2.5)
        .unwrap_or(palette.mid)
}

/// How far two colours lie apart, as they are on the screen.
fn parted(a: Color32, b: Color32) -> f32 {
    [(a.r(), b.r()), (a.g(), b.g()), (a.b(), b.b())]
        .into_iter()
        .map(|(p, q)| ((f32::from(p) - f32::from(q)) / 255.0).powi(2))
        .sum::<f32>()
        .sqrt()
}

/// What the timeline shows, whoever asks: the header, or the menu's page.
pub(super) struct Shown<'a> {
    pub(super) look: TimelineLook,
    /// Whose it is, for what moves in it.
    pub(super) whose: &'static str,
    /// Where the chapters start, as shares of the way; fewer than two are
    /// none.
    pub(super) starts: &'a [f32],
    /// How far it is played, or held, and in which colour that is said.
    pub(super) progress: f32,
    pub(super) colour: Color32,
    /// How far it has been brought in.
    pub(super) loaded: f32,
    /// How far it is out of its rest, 0 to 1, and how large the knob is.
    pub(super) hot: f32,
    pub(super) knob: f32,
    pub(super) held: bool,
    /// The chapter pointed at.
    pub(super) lit: Option<usize>,
    /// Its name, while the pointer rests on the timeline, and where along it
    /// that is.
    pub(super) named: Option<(f32, String)>,
    /// Whether the numbers stand over the rule, or under it where there is no
    /// room above.
    pub(super) above: bool,
    /// Whether a number shown while it is pointed at stands on the volume's
    /// plate.
    pub(super) plated: bool,
}

/// One of the numbers beside the rule.
pub(super) struct Number {
    pub(super) chapter: usize,
    /// Its figures, as large as they are.
    pub(super) ink: Rect,
    /// How far the arrow is out for it, 0 to 1.
    out: f32,
}

impl Shown<'_> {
    fn starts(&self) -> &[f32] {
        if self.starts.len() < 2 { &[] } else { self.starts }
    }

    fn current(&self) -> Option<usize> {
        chapter_at(self.starts(), self.progress)
    }

    /// The rule in `strip`, as thick as it is now.
    pub(super) fn rule(&self, strip: Rect) -> Rect {
        let height = rule_swell(self.hot).0;
        Rect::from_min_size(egui::pos2(strip.left(), strip.center().y - height / 2.0), Vec2::new(strip.width(), height))
    }

    /// Where each chapter begins, along a rule of `width`.
    fn places(&self, width: f32) -> Vec<Mark> {
        self.starts().iter().enumerate().map(|(chapter, share)| Mark { chapter, x: width * share }).collect()
    }

    fn disc_marks(&self, ui: &Ui, width: f32) -> Vec<Mark> {
        let figure = text::figures_at(ui, "0", DISC_FIGURES, Color32::WHITE).size().x;
        spread(self.places(width), self.current(), |chapter| disc_wide(chapter, figure), DISC_GAP, DISC * 2.0, width)
    }

    /// The chapter a hand at `x` along `rule` is on: the disc under it, or
    /// else the one that place lies in.
    pub(super) fn chapter_under(&self, ui: &Ui, rule: Rect, x: f32) -> Option<usize> {
        self.disc_under(ui, rule, x).or_else(|| self.chapter_under_share((x - rule.left()) / rule.width().max(1.0)))
    }

    /// The chapter `share` of the way lies in, the first before it begins.
    pub(super) fn chapter_under_share(&self, share: f32) -> Option<usize> {
        chapter_at(self.starts(), share).or_else(|| (!self.starts().is_empty()).then_some(0))
    }

    /// The chapter whose disc a hand at `x` is on.
    pub(super) fn disc_under(&self, ui: &Ui, rule: Rect, x: f32) -> Option<usize> {
        (self.look == TimelineLook::Discs).then(|| meant(&self.disc_marks(ui, rule.width()), x - rule.left(), DISC_REACH)).flatten()
    }

    /// The numbers beside the rule, each by where its chapter begins; the one
    /// playing pushed away by its arrow. None in the other looks.
    pub(super) fn numbers(&self, ui: &Ui, rule: Rect) -> Vec<Number> {
        if self.look != TimelineLook::Arrow || self.starts().is_empty() {
            return Vec::new();
        }
        let zero = text::line(ui, "0", Role::FiguresLabel, Color32::WHITE);
        let (figure, tall) = (zero.size().x, text::ink_size(&zero).y);
        let push = arrow_tall(ui) + NUMBERS_OFF;
        let current = self.current();
        let marks = spread(self.places(rule.width()), current, |chapter| figures(chapter) * figure, figure / 2.0, figure * NUMBER_ASIDE, rule.width());
        let secs = if self.held { ARROW_SECS_HELD } else { ARROW_SECS };
        marks
            .into_iter()
            .map(|mark| {
                let id = egui::Id::unique(("timeline-arrow", self.whose, mark.chapter));
                let out = ui.ctx().animate_bool_with_time_and_easing(id, current == Some(mark.chapter), secs, ease_in_out);
                let away = NUMBERS_OFF + push * out;
                let middle = if self.above { rule.top() - away - tall / 2.0 } else { rule.bottom() + away + tall / 2.0 };
                let size = Vec2::new(figures(mark.chapter) * figure, tall);
                Number { chapter: mark.chapter, ink: Rect::from_center_size(egui::pos2(rule.left() + mark.x, middle), size), out }
            })
            .collect()
    }

    /// How far over the middle of the rule what it shows reaches, for a plate
    /// that has to stand clear of it.
    pub(super) fn reaches_up(&self, ui: &Ui) -> f32 {
        if self.above { self.reaches(ui) } else { 0.0 }
    }

    /// The same, on whichever side of the rule it reaches out.
    fn reaches(&self, ui: &Ui) -> f32 {
        if self.look != TimelineLook::Arrow || self.starts().is_empty() {
            return 0.0;
        }
        let tall = text::ink_size(&text::line(ui, "0", Role::FiguresLabel, Color32::WHITE)).y;
        rule_swell(1.0).0 / 2.0 + NUMBERS_OFF * 2.0 + arrow_tall(ui) + tall
    }

    /// Draws it in `strip`, on the strip's middle.
    pub(super) fn paint(&self, ui: &Ui, strip: Rect, palette: &Palette) {
        let rule = self.rule(strip);
        let to = |share: f32| Rect::from_min_size(rule.min, Vec2::new(rule.width() * share.clamp(0.0, 1.0), rule.height()));
        paint_rule(ui, rule, palette.rule);
        for (share, colour) in [(self.loaded, palette.accent_faint), (self.progress, self.colour)] {
            if share > 0.0 {
                paint_rule(ui, to(share), colour);
            }
        }
        if self.look == TimelineLook::Strokes {
            paint_strokes(ui, rule, self.starts(), palette);
        }
        if let Some(chapter) = self.lit.filter(|chapter| *chapter < self.starts().len()) {
            let part = self.stretch(ui, rule, chapter);
            ui.painter().rect_filled(part, 0.0, palette.ink.gamma_multiply(LIT));
        }
        let at = egui::pos2(rule.left() + rule.width() * self.progress, rule.center().y);
        let knob = |colour: Color32| {
            if self.knob > rule.height() / 2.0 {
                knob_at(ui, at, self.knob, rule.height(), colour);
            }
        };
        let shown = match self.look {
            TimelineLook::Strokes => {
                knob(self.colour);
                Vec::new()
            }
            TimelineLook::Discs => {
                let marks = self.disc_marks(ui, rule.width());
                let playing = playing_disc(palette);
                if let Some(mark) = marks.iter().find(|mark| Some(mark.chapter) == self.current()) {
                    let from = rule.left() + mark.x;
                    if at.x > from {
                        ui.painter().rect_filled(Rect::from_min_max(egui::pos2(from, rule.top()), egui::pos2(at.x, rule.bottom())), 0, playing);
                    }
                }
                knob(if marks.is_empty() { self.colour } else { playing });
                self.paint_discs(ui, rule, &marks, playing, palette);
                marks.iter().map(|mark| mark.chapter).collect()
            }
            TimelineLook::Arrow => {
                knob(self.colour);
                let numbers = self.numbers(ui, rule);
                self.paint_numbers(ui, rule, &numbers, palette);
                numbers.iter().map(|number| number.chapter).collect()
            }
        };
        let Some(chapter) = self.lit.filter(|chapter| *chapter < self.starts().len()) else { return };
        let number = (!shown.contains(&chapter)).then(|| (chapter + 1).to_string());
        let (x, said) = match (&self.named, number) {
            (Some((x, name)), Some(number)) => (*x, format!("{number}{}{}", text::dot(), shortened(name))),
            (Some((x, name)), None) => (*x, shortened(name)),
            (None, Some(number)) => (rule.left() + rule.width() * self.starts()[chapter], number),
            (None, None) => return,
        };
        self.say_beside(ui, rule, x, &said, palette);
    }

    /// The part of the rule `chapter` takes: clear of the strokes at its ends,
    /// and from its disc to the next one, wherever the two were moved to.
    fn stretch(&self, ui: &Ui, rule: Rect, chapter: usize) -> Rect {
        let discs = if self.look == TimelineLook::Discs { self.disc_marks(ui, rule.width()) } else { Vec::new() };
        let clear = if self.look == TimelineLook::Strokes { STROKE_WIDTH / 2.0 } else { 0.0 };
        let begins = |chapter: usize| {
            let moved = discs.iter().find(|mark| mark.chapter == chapter).map(|mark| mark.x);
            rule.left() + moved.unwrap_or(rule.width() * self.starts()[chapter])
        };
        let from = if chapter > 0 { begins(chapter) + clear } else { rule.left() };
        let to = if chapter + 1 < self.starts().len() { begins(chapter + 1) - clear } else { rule.right() };
        Rect::from_min_max(egui::pos2(from, rule.top()), egui::pos2(to.max(from), rule.bottom()))
    }

    /// A chapter's number or name by the rule at `x`. `plated` — the compact
    /// header — on the same plate the volume's figure wears while it is pulled,
    /// above the rule where the window has room, else under it; in the super
    /// compact one, small, in the scheme's sharpest tone on the ground. Clear of
    /// the numbers that stand on that side of the rule already.
    fn say_beside(&self, ui: &Ui, rule: Rect, x: f32, said: &str, palette: &Palette) {
        let reach = self.reaches(ui);
        let (over, under) = if self.above { (reach, 0.0) } else { (0.0, reach) };
        let middle = rule.center().y;
        if self.plated {
            let above = badge_fits_above(ui, middle - over, said);
            badge_centred(ui, egui::pos2(x, if above { middle - over } else { middle + under }), said, above, palette);
            return;
        }
        /// The air between the rule and the words, and around them.
        const AWAY: f32 = 5.0;
        const PAD: Vec2 = Vec2::new(4.0, 2.0);
        let tone = sharpest(palette);
        let role = if self.named.is_some() { Role::Label } else { Role::FiguresLabel };
        let g = text::line(ui, said, role, tone);
        let size = text::ink_size(&g) + PAD * 2.0;
        let window = ui.ctx().content_rect();
        let (top, bottom) = (rule.top().min(middle - over) - AWAY, rule.bottom().max(middle + under) + AWAY);
        let top = if top - size.y >= window.top() { top - size.y } else { bottom };
        let left = (x - size.x / 2.0).clamp(rule.left(), (rule.right() - size.x).max(rule.left()));
        let plate = Rect::from_min_size(egui::pos2(left, top), size);
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("chapter-number")));
        painter.rect_filled(plate, MARKER_RADIUS, palette.ground);
        painter.galley(text::ink_centred(&g, plate), g, tone);
    }

    /// The chapters on the rule: heard as the rule heard, to come as the rule
    /// to come, the one playing in a colour of its own. Under the pointer all
    /// of them grow to discs with their numbers, to be aimed at, and the one
    /// pointed at in the list of chapters does.
    fn paint_discs(&self, ui: &Ui, rule: Rect, marks: &[Mark], playing_colour: Color32, palette: &Palette) {
        let current = self.current();
        let figure = text::figures_at(ui, "0", DISC_FIGURES, Color32::WHITE).size().x;
        for mark in marks {
            let id = egui::Id::unique(("timeline-disc", self.whose, mark.chapter));
            let playing = ui.ctx().animate_bool_with_time_and_easing(id, current == Some(mark.chapter), DISC_SECS, ease_in_out);
            let pointed = if self.lit == Some(mark.chapter) { 1.0 } else { self.hot };
            let grown = playing.max(pointed);
            let heard = current.is_some_and(|current| mark.chapter < current);
            let rest = if heard { palette.accent } else { palette.rule };
            let rest = if self.lit == Some(mark.chapter) { lerp_colour(rest, palette.ink, LIT) } else { rest };
            let size = Vec2::new(DOT + (disc_wide(mark.chapter, figure) - DOT) * grown, DOT + (DISC - DOT) * grown);
            let disc = Rect::from_center_size(egui::pos2(rule.left() + mark.x, rule.center().y), size);
            rounded_box(ui.painter(), disc, size.y / 2.0, lerp_colour(rest, playing_colour, playing));
            let there = ((grown - 0.5) * 2.0).clamp(0.0, 1.0);
            if there > 0.0 {
                let quiet = quiet_on(rest, if heard { palette.ground } else { palette.ink });
                let tone = lerp_colour(quiet, palette.ground, playing).gamma_multiply(there);
                let g = text::figures_at(ui, &(mark.chapter + 1).to_string(), DISC_FIGURES, tone);
                ui.painter().galley(text::ink_centred(&g, disc), g, tone);
            }
        }
    }

    /// The numbers in the ink, and out of the rule the arrow at the one playing:
    /// that alone tells which it is.
    fn paint_numbers(&self, ui: &Ui, rule: Rect, numbers: &[Number], palette: &Palette) {
        let window = ui.ctx().content_rect();
        let outside = if self.above {
            Rect::from_min_max(window.min, egui::pos2(window.right(), rule.top()))
        } else {
            Rect::from_min_max(egui::pos2(window.left(), rule.bottom()), window.max)
        };
        let painter = ui.painter().with_clip_rect(outside.intersect(ui.clip_rect()));
        for number in numbers {
            if self.lit == Some(number.chapter) {
                ui.painter().rect_filled(number.ink.expand(NUMBER_PLATE), theme::ROW_RADIUS, palette.hover);
            }
            if number.out > 0.0 {
                let arrow = text::line(ui, if self.above { "↑" } else { "↓" }, Role::Content, palette.accent);
                let tall = text::ink_size(&arrow).y;
                let out = NUMBERS_OFF - (NUMBERS_OFF + tall) * (1.0 - number.out);
                let middle = if self.above { rule.top() - out - tall / 2.0 } else { rule.bottom() + out + tall / 2.0 };
                let around = Rect::from_center_size(egui::pos2(number.ink.center().x, middle), Vec2::ZERO);
                painter.galley(text::ink_centred(&arrow, around), arrow, palette.accent);
            }
            let g = text::line(ui, &(number.chapter + 1).to_string(), Role::FiguresLabel, palette.ink);
            ui.painter().galley(text::ink_centred(&g, number.ink), g, palette.ink);
        }
    }
}

/// How far a number's plate reaches past its figures, and how far beside them
/// a click still means it.
pub(super) const NUMBER_PLATE: f32 = 4.0;

/// How tall the arrow is.
fn arrow_tall(ui: &Ui) -> f32 {
    text::ink_size(&text::line(ui, "↑", Role::Content, Color32::WHITE)).y
}

/// How wide a chapter's stroke on the rule is, and how far it stands out of
/// the rule above and below.
const STROKE_WIDTH: f32 = 2.0;
const STROKE_OUT: f32 = 2.5;

/// Where each chapter begins, a stroke in the scheme's sharpest tone standing
/// a little out of the rule: heard and not heard as with music, no shade for
/// every other chapter. None at the ends, which are the rule's own.
fn paint_strokes(ui: &Ui, rule: Rect, starts: &[f32], palette: &Palette) {
    const FROM_THE_ENDS: f32 = 1.5;
    for &start in starts.iter().skip(1) {
        let from = rule.left() + rule.width() * start;
        if from > rule.left() + FROM_THE_ENDS && from < rule.right() - FROM_THE_ENDS {
            let mark = Rect::from_center_size(egui::pos2(from, rule.center().y), Vec2::new(STROKE_WIDTH, rule.height() + STROKE_OUT * 2.0));
            ui.painter().rect_filled(mark, 0.0, sharpest(palette));
        }
    }
}

/// How much of the ink the chapter pointed at has over it.
const LIT: f32 = 0.25;

/// How far a number stands out from the disc it is in: enough to be read, no
/// more, as a row of them says little beside the one playing.
const FIGURES_STAND_OUT: f32 = 3.5;

/// The disc's own colour `on`, taken towards `far` until it reads on the disc.
fn quiet_on(on: Color32, far: Color32) -> Color32 {
    (1..20).map(|step| lerp_colour(on, far, step as f32 / 20.0)).find(|tone| theme::contrast(*tone, on) >= FIGURES_STAND_OUT).unwrap_or(far)
}

/// The most letters of a chapter's name beside the rule.
const NAME_LETTERS: usize = 32;

/// `name`, cut to what a glance takes in.
fn shortened(name: &str) -> String {
    let name = name.trim();
    if name.chars().count() <= NAME_LETTERS {
        return name.to_string();
    }
    let cut: String = name.chars().take(NAME_LETTERS - 1).collect();
    format!("{}…", cut.trim_end())
}

/// The tone of the scheme that stands out most from its ground — the ink, the
/// accent or the second tone, whichever it is in this scheme — for the
/// chapters' strokes.
fn sharpest(palette: &Palette) -> Color32 {
    [palette.ink, palette.accent, palette.mid]
        .into_iter()
        .max_by(|a, b| theme::contrast(*a, palette.ground).total_cmp(&theme::contrast(*b, palette.ground)))
        .unwrap_or(palette.ink)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::theme::Theme;

    fn marks(xs: &[f32]) -> Vec<Mark> {
        xs.iter().enumerate().map(|(chapter, x)| Mark { chapter, x: *x }).collect()
    }

    fn numbers(xs: &[f32], current: Option<usize>, figure: f32, width: f32) -> Vec<Mark> {
        spread(marks(xs), current, |chapter| figures(chapter) * figure, figure / 2.0, figure * NUMBER_ASIDE, width)
    }

    /// Chapters close together stand side by side, the others over their
    /// place, all of them within the rule.
    #[test]
    fn close_ones_stand_side_by_side() {
        let spread = numbers(&[0.0, 5.0, 14.0, 90.0, 335.0], Some(2), 8.0, 335.0);
        assert_eq!(spread.iter().map(|mark| mark.chapter).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
        assert_eq!(spread.iter().map(|mark| mark.x).collect::<Vec<_>>(), [4.0, 16.0, 28.0, 90.0, 331.0]);
    }

    /// In discs they keep a disc's width and a gap between them.
    #[test]
    fn discs_stand_side_by_side() {
        let spread = spread(marks(&[0.0, 5.0, 14.0, 90.0, 335.0]), Some(3), |chapter| disc_wide(chapter, 5.0), DISC_GAP, DISC * 2.0, 335.0);
        assert_eq!(spread.iter().map(|mark| mark.x).collect::<Vec<_>>(), [7.0, 22.5, 38.0, 90.0, 328.0]);
    }

    /// Too many for that, some go, but never the one playing, and those left
    /// neither touch nor stand far off.
    #[test]
    fn too_many_leave_some_out() {
        let places: Vec<f32> = (0..60).map(|i| i as f32 * 2.0).collect();
        for current in [0, 29, 59] {
            let spread = numbers(&places, Some(current), 8.0, 335.0);
            assert!(spread.iter().any(|mark| mark.chapter == current), "{current}");
            assert!(spread.len() < 60);
            for mark in &spread {
                assert!((mark.x - places[mark.chapter]).abs() <= 22.01, "{mark:?}");
            }
            for pair in spread.windows(2) {
                assert!(pair[1].x - pair[0].x >= 11.99, "{pair:?}");
            }
        }
    }

    /// None, one, or all of them on one place of a rule without any width:
    /// nothing loops, nothing panics, and the one playing is there.
    #[test]
    fn a_rule_without_room_keeps_the_one_playing() {
        assert!(numbers(&[], None, 8.0, 100.0).is_empty());
        assert_eq!(numbers(&[0.0], None, 8.0, 100.0).len(), 1);
        for current in 0..9 {
            assert!(numbers(&[0.0; 9], Some(current), 8.0, 0.0).iter().any(|mark| mark.chapter == current));
        }
    }

    /// A click means the nearest, but none far off.
    #[test]
    fn a_click_means_the_nearest() {
        let marks = marks(&[0.0, 20.0, 200.0]);
        assert_eq!(meant(&marks, 12.0, 22.0), Some(1));
        assert_eq!(meant(&marks, 215.0, 22.0), Some(2));
        assert_eq!(meant(&marks, 100.0, 22.0), None);
    }

    /// The numbers read on their discs in every scheme, pointed at or not.
    #[test]
    fn the_figures_read_on_their_discs() {
        for theme in Theme::all() {
            let palette = theme.palette();
            for (disc, far) in [(palette.rule, palette.ink), (palette.accent, palette.ground)] {
                for on in [disc, lerp_colour(disc, palette.ink, LIT)] {
                    let most = theme::contrast(far, on);
                    let there = theme::contrast(quiet_on(on, far), on);
                    assert!(there >= FIGURES_STAND_OUT.min(most) - 0.01, "{}: {there:.1}:1", theme.name());
                    assert!(most > 2.0, "{}: {most:.1}:1 at most", theme.name());
                }
            }
        }
    }

    #[test]
    fn a_long_name_is_cut() {
        assert_eq!(shortened(" intro "), "intro");
        let long = shortened("die lange reise durch das netzpolitische geschehen des jahres");
        assert_eq!(long, "die lange reise durch das netzp…");
        assert_eq!(long.chars().count(), NAME_LETTERS);
    }

    /// The chapter playing is told from those heard in every scheme.
    #[test]
    fn the_playing_disc_has_a_colour_of_its_own() {
        for theme in Theme::all() {
            let palette = theme.palette();
            let (name, disc) = (theme.name(), playing_disc(&palette));
            assert!(parted(disc, palette.accent) > 0.35, "{name}: {:.2} from the accent", parted(disc, palette.accent));
            assert!(theme::contrast(disc, palette.ground) > 2.5, "{name}: {:.1}:1", theme::contrast(disc, palette.ground));
        }
    }

    #[test]
    fn an_unknown_look_is_the_strokes() {
        let mut ui = crate::config::UiConfig::default();
        assert_eq!(TimelineLook::of(&ui), TimelineLook::Strokes);
        for look in TimelineLook::ALL {
            ui.timeline = look.key().to_string();
            assert_eq!(TimelineLook::of(&ui), look);
        }
        ui.timeline = "etwas anderes".to_string();
        assert_eq!(TimelineLook::of(&ui), TimelineLook::Strokes);
    }
}
