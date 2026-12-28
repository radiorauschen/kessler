//! The head of a column that takes turns with others, and what stands in its
//! place while another is chosen: see [`crate::gui::app::Beside`].

use super::*;
use crate::gui::app::Beside;

/// The head of a column that takes turns: under the pointer „schliessen" for
/// its name, and at the far end „wechseln" — before `at_end`, where the column
/// has a word of its own there. `taken`: how far from the left something else
/// stands on the head. Too narrow for all of it, „wechseln" is left out; the
/// keys are still there.
#[allow(clippy::too_many_arguments)]
pub(super) fn side_heading(
    app: &mut GuiApp,
    ui: &mut Ui,
    of: Beside,
    label: &str,
    trailing: &str,
    at_end: Option<&str>,
    taken: f32,
    m: Metrics,
    palette: &Palette,
) -> Head {
    let word = tr!("wechseln");
    let close = tr!("schliessen");
    let wide = |ui: &Ui, word: &str| text::line(ui, word, Role::Label, palette.faint).size().x;
    let word_width = wide(ui, word);
    let end_width = at_end.map_or(0.0, |end| wide(ui, end) + HEADING_GAP);
    let inside = ui.available_width() - m.marker_pad_x * 2.0;
    let fits = wide(ui, close).max(taken) + HEADING_GAP + word_width + end_width <= inside;
    let offered = (fits && app.side_choices(of).len() > 1).then_some(word);
    let mut head = heading_with(ui, label, trailing, None, Some(close), at_end.or(offered), m, palette);
    let turned = match (offered, at_end) {
        (None, _) => false,
        (Some(_), None) => head.beside.take().is_some_and(|word| word.clicked()),
        (Some(word), Some(_)) => {
            let row = head.row.rect;
            ui.rect_contains_pointer(row) && {
                let right = content_rect(row, m).right() - end_width;
                let cell = Rect::from_min_max(
                    egui::pos2(right - word_width - HEADING_GAP / 2.0, row.top()),
                    egui::pos2(right + HEADING_GAP / 2.0, row.bottom()),
                );
                let begun = head_begin(ui);
                let hit = ui.interact(cell, egui::Id::unique(("head-turn", label)), Sense::click());
                head_widget(ui, &hit);
                far_word(ui, word, right, row.top(), Some(&hit), false, m, palette);
                head_end(ui, begun, row);
                hit.clicked()
            }
        }
    };
    if turned {
        app.turn_side_choice(of);
    }
    head
}

/// What can stand where `of` stands, in place of its contents: what is there
/// now with the arrow, and at each row's end the key that opens it. A click
/// anywhere else puts the list away.
pub(super) fn side_choice_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, of: Beside) -> Rect {
    let whole = Rect::from_min_size(ui.cursor().min, Vec2::new(width, ui.available_height()));
    let at = app.side_choice.and_then(|c| c.at);
    let mut chosen = None;
    ui.allocate_ui(whole.size(), |ui| {
        ui.set_width(width);
        ui.vertical(|ui| {
            if side_heading(app, ui, of, of.name(), "", None, 0.0, m, palette).clicked() {
                app.side_choice = None;
                app.toggle_beside(of);
            }
            ui.add_space(HEAD_AIR);
            for (row, to) in app.side_choices(of).into_iter().enumerate() {
                let here = at == Some(row);
                let state = RowState { selected: here, focused: here, arrow: to == of, ..RowState::default() };
                let id = egui::Id::unique(("side-choice", to.name()));
                if name_row(ui, id, width, to.name(), to.key(), Role::Label, state, m, palette).clicked() {
                    chosen = Some(to);
                }
            }
        });
    });
    if let Some(to) = chosen {
        app.choose_beside(to);
    } else if ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| !whole.contains(p))) {
        app.side_choice = None;
    }
    whole
}
