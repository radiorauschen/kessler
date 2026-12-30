//! A setting whose answers stand side by side, the one in use underlined.
//!
//! A row that steps on with every click says one answer and hides the rest:
//! what there is to choose is known only after going once round, and going
//! back is going round again. Here every answer is there to be read and one
//! click away. A plain on and off stays a row of its own: there is nothing in
//! it to be found out.

use std::ops::Range;

use eframe::egui::{self, Rect, Sense, Ui, Vec2};

use super::super::text;
use super::super::theme::{self, Palette, Role};
use super::{keyed, plate, row_height, with_menu_keys, Press, HOVER_BLEED};

/// The air between two answers: twice the plates' bleed and a little more, so
/// the plate under the pointer never touches the word beside it.
const APART: f32 = HOVER_BLEED * 2.0 + 3.0;

/// The least air between the label and the first answer beside it.
const LABEL_APART: f32 = 20.0;

/// How much of the row the answers need beside the label to be broken there,
/// in a column of their own; with less they go under the label instead, over
/// the row's whole width.
const COLUMN_LEAST: f32 = 0.6;

/// How the answers are set: on which lines, and whether the first of them is
/// under the label rather than beside it.
#[derive(Debug, PartialEq)]
struct Setting {
    under: bool,
    lines: Vec<Range<usize>>,
}

/// Answers `widths` wide beside a label `label` wide, in a row `room` wide.
fn set(widths: &[f32], label: f32, room: f32) -> Setting {
    let beside = room - if label > 0.0 { label + LABEL_APART } else { 0.0 };
    let all = widths.iter().sum::<f32>() + APART * widths.len().saturating_sub(1) as f32;
    if all <= beside {
        return Setting { under: false, lines: std::iter::once(0..widths.len()).collect() };
    }
    let widest = widths.iter().copied().fold(0.0, f32::max);
    if beside >= room * COLUMN_LEAST && widest <= beside {
        return Setting { under: false, lines: broken(widths, beside) };
    }
    Setting { under: true, lines: broken(widths, room) }
}

/// The answers broken onto as few lines as they fit on, and those as even as
/// they come: filled up one after the other, the last line was left with a
/// single word under a full one.
fn broken(widths: &[f32], room: f32) -> Vec<Range<usize>> {
    let filled = fill(widths, room);
    let count = filled.len();
    let mut best = filled;
    let mut narrow = room;
    while narrow > 8.0 {
        narrow -= 8.0;
        let tried = fill(widths, narrow);
        if tried.len() != count {
            break;
        }
        best = tried;
    }
    best
}

fn fill(widths: &[f32], room: f32) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let (mut from, mut taken) = (0, 0.0);
    for (at, width) in widths.iter().enumerate() {
        let more = if at == from { *width } else { taken + APART + width };
        if at > from && more > room {
            lines.push(from..at);
            from = at;
            taken = *width;
        } else {
            taken = more;
        }
    }
    if from < widths.len() {
        lines.push(from..widths.len());
    }
    lines
}

/// `label` and its answers, the one `at` in use: at the row's right edge, as
/// every answer in the menu, and on every line of them where they take more
/// than one. Returns another one chosen.
///
/// For the keyboard one row: `←` `→` go from answer to answer, `enter` to the
/// next and round. On the first, `←` leaves the row, as it leaves any other.
pub(super) fn choices(ui: &mut Ui, label: &str, words: &[&str], at: usize, palette: &Palette) -> Option<usize> {
    answers(ui, label, words, at, false, palette)
}

/// The answers to a heading of their own, from the left edge under it: with
/// no label at the left to stand across from, and more than one line of them,
/// flush right began every line somewhere else.
pub(super) fn choices_under_heading(ui: &mut Ui, words: &[&str], at: usize, palette: &Palette) -> Option<usize> {
    answers(ui, "", words, at, true, palette)
}

fn answers(ui: &mut Ui, label: &str, words: &[&str], at: usize, from_the_left: bool, palette: &Palette) -> Option<usize> {
    let count = words.len();
    let at = at.min(count.saturating_sub(1));
    let room = ui.available_width();
    let label_g = text::line(ui, label, Role::Content, palette.mid);
    let galleys: Vec<_> = words.iter().map(|word| text::line_within(ui, word, Role::Content, palette.mid, room)).collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x).collect();
    let setting = set(&widths, label_g.size().x, room);
    let rows = setting.lines.len() + usize::from(setting.under);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(room, row_height() * rows as f32), Sense::hover());

    let mut places = Vec::with_capacity(count);
    for (n, line) in setting.lines.iter().enumerate() {
        let top = rect.top() + row_height() * (n + usize::from(setting.under)) as f32;
        let wide = widths[line.clone()].iter().sum::<f32>() + APART * (line.len() - 1) as f32;
        let mut x = if from_the_left { rect.left() } else { rect.right() - wide };
        for i in line.clone() {
            places.push(Rect::from_min_size(egui::pos2(x, top), Vec2::new(widths[i], row_height())));
            x += widths[i] + APART;
        }
    }
    let answers: Vec<_> = places
        .iter()
        .enumerate()
        .map(|(i, place)| ui.interact(place.expand2(Vec2::new(APART / 2.0, 0.0)), response.id.with(i), Sense::click()))
        .collect();
    let mut chosen = answers.iter().position(|answer| answer.clicked());

    let (on, press) = keyed(ui, rect, chosen.is_some());
    if on {
        if at > 0 {
            with_menu_keys(ui.ctx(), |keys| keys.slider_seen = true);
        }
        match press {
            Press::Less => chosen = at.checked_sub(1),
            Press::More => chosen = (at + 1 < count).then_some(at + 1),
            Press::Act => chosen = Some((at + 1) % count.max(1)),
            Press::Nothing => {}
        }
        ui.painter().rect_filled(plate(rect), theme::ROW_RADIUS, palette.marked());
    }

    let written_on = text::row_line(ui, row_height(), Role::Content);
    let label_at = egui::pos2(rect.left(), text::on_line(&label_g, rect.top(), written_on));
    ui.painter().galley(label_at, label_g, palette.mid);
    let ink = text::ink_height(ui, Role::Content);
    for (i, ((place, answer), galley)) in places.iter().zip(&answers).zip(galleys).enumerate() {
        let hovered = answer.hovered();
        if hovered && i != at {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if !on {
                ui.painter().rect_filled(plate(*place), theme::ROW_RADIUS, palette.hover);
            }
        }
        let colour = if i == at || hovered { palette.ink } else { palette.mid };
        let y = text::on_line(&galley, place.top(), written_on);
        let baseline = y + text::baseline(&galley);
        ui.painter().galley_with_override_text_color(egui::pos2(place.left(), y), galley, colour);
        if i == at {
            super::super::library::paint_underline(ui, place.left(), widths[i], baseline, ink, colour);
        }
    }
    chosen.filter(|&i| i != at)
}

/// A setting with two answers that are not an on and an off; `second` says
/// which is in use. True when the other one was chosen.
pub(super) fn either(ui: &mut Ui, label: &str, words: [&str; 2], second: bool, palette: &Palette) -> bool {
    choices(ui, label, &words, usize::from(second), palette).is_some()
}

/// Where `now` stands among `all`, or `first` where a file says something
/// that is not among them.
pub(super) fn at_of<T: PartialEq>(all: &[T], now: T, first: usize) -> usize {
    all.iter().position(|one| *one == now).unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answers_stand_beside_the_label_while_they_fit() {
        let one = set(&[40.0, 50.0, 60.0], 80.0, 352.0);
        assert!(!one.under);
        assert_eq!((one.lines.len(), one.lines[0].clone()), (1, 0..3));
        assert!(!set(&[170.0, 160.0], 0.0, 352.0).under);
    }

    #[test]
    fn too_many_are_broken_beside_a_short_label_and_under_a_long_one() {
        let many = [70.0; 6];
        let short = set(&many, 60.0, 352.0);
        assert!(!short.under);
        assert_eq!(short.lines, vec![0..3, 3..6]);
        let long = set(&many, 220.0, 352.0);
        assert!(long.under);
        assert_eq!(long.lines, vec![0..3, 3..6]);
    }

    /// Every answer once and in order, no line wider than the room, and no
    /// lone word under a full line where the lines can be made more even.
    #[test]
    fn the_lines_are_even_and_lose_nothing() {
        let widths = [60.0, 60.0, 60.0, 60.0, 60.0];
        assert_eq!(fill(&widths, 300.0), vec![0..4, 4..5]);
        let lines = broken(&widths, 300.0);
        assert_eq!(lines, vec![0..3, 3..5]);
        let all: Vec<usize> = lines.into_iter().flatten().collect();
        assert_eq!(all, vec![0, 1, 2, 3, 4]);
        assert_eq!(fill(&[400.0, 20.0], 300.0), vec![0..1, 1..2]);
        assert!(broken(&[], 300.0).is_empty());
    }

    #[test]
    fn a_value_nobody_offers_is_the_first_choice() {
        assert_eq!(at_of(&["a", "b"], "b", 0), 1);
        assert_eq!(at_of(&["a", "b"], "c", 0), 0);
    }
}
