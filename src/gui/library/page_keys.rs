//! The keyboard on a page: the columns of the side — the log, the words of a
//! song, the information, the other artists, the equalizer, the iPod — and an
//! episode's own column. A list has rows and a cursor; a page is read, and has
//! only here and there something to press.
//!
//! So a step goes to the next thing on it that a click does something to, a
//! *stop*, while that is in sight or nearly, and scrolls on through the text
//! otherwise. Every such thing says where it stands as it is drawn
//! ([`stop`]), which is all it takes for a page to be worked by keys: what the
//! keys do is worked out from where the stops were a frame before.
//!
//! Kept in egui's memory, as the menu's cursor is: the words and rows that
//! have to know are drawn by helpers that are handed a `Ui` and nothing else.

use super::*;

/// How far a step scrolls where there is nothing to press near, in rows; and
/// how far out of sight a stop may be for the step to go to it at once.
const STEP_ROWS: f32 = 3.0;

/// How far apart two stops may stand, in rows, and still count as beside each
/// other. More than half a row: a tree of names sets some of them between
/// two others.
const SAME_LINE: f32 = 0.6;

/// What a page leaves of the one before, scrolled by a whole page.
const PAGE_KEEPS_ROWS: f32 = 2.0;

/// Something on a page a click does something to.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stop {
    rect: Rect,
    /// It goes with the scrolling; else it stands over or under the part that
    /// scrolls, always in sight.
    moves: bool,
}

/// What is seen of the part of a page that scrolls, and how much of it lies
/// over and under that.
#[derive(Debug, Clone, Copy, PartialEq)]
struct View {
    seen: Rect,
    above: f32,
    below: f32,
}

/// A page as it was last drawn.
#[derive(Debug, Clone, PartialEq)]
struct Page {
    key: &'static str,
    /// The keyboard is in it.
    hand: bool,
    rect: Rect,
    stops: Vec<Stop>,
    view: Option<View>,
    /// The part that scrolls is being drawn.
    scrolling: bool,
    pass: u64,
    /// How tall a row stands there.
    row: f32,
}

/// The pages drawn, where the keyboard stands on the one it is in, and what
/// was pressed there.
#[derive(Clone, Default)]
struct PageKeys {
    drawn: Vec<Page>,
    drawing: Option<Page>,
    /// The page `at` counts on.
    on: Option<&'static str>,
    /// The stop stood on, counted as they are drawn.
    at: Option<usize>,
    /// Stood on by a click: the next step goes on from there, but no plate
    /// stays under what the pointer pressed, and `enter` finds nothing.
    hushed: bool,
    /// `enter`, for the stop stood on.
    act: bool,
    /// Steps up, or down below nought, for a stop that holds a figure.
    nudge: i32,
    /// Bring the stop into sight.
    follow: bool,
    /// How far the page is to scroll, in points, down being more.
    scroll: f32,
}

/// Where a key wants to go on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::gui) enum Go {
    Down,
    Up,
    PageDown,
    PageUp,
    Top,
    Foot,
}

impl Page {
    fn in_sight(&self, stop: &Stop) -> bool {
        !stop.moves || self.view.is_none_or(|v| v.seen.y_range().contains(stop.rect.center().y))
    }

    /// The stop stood on, while it can be seen.
    fn standing(&self, at: Option<usize>) -> Option<Stop> {
        at.and_then(|at| self.stops.get(at)).filter(|s| self.in_sight(s)).copied()
    }

    /// The first stop in sight, where the keyboard stands on arriving.
    fn first(&self) -> Option<usize> {
        self.stops.iter().position(|s| self.in_sight(s))
    }

    /// One step down or up from `at`: the stop to stand on then, or how far to
    /// scroll instead.
    fn step(&self, at: Option<usize>, down: bool) -> (Option<usize>, f32) {
        let row = self.row;
        let span = |r: Rect| if down { (r.top(), r.bottom()) } else { (-r.bottom(), -r.top()) };
        let middle = |r: Rect| (span(r).0 + span(r).1) / 2.0;
        let (near, far) = self.view.map_or((f32::MIN, f32::MAX), |v| span(v.seen));
        let room = self.view.map_or(0.0, |v| if down { v.below } else { v.above });
        let pace = room.min(row * STEP_ROWS);
        let scrolled = (at, if down { pace } else { -pace });
        let standing = self.standing(at);
        let from = standing.map_or(near, |s| middle(s.rect) + row * 0.3);
        let ahead = |s: &Stop| {
            let y = middle(s.rect);
            y > from && if s.moves { y > near } else { y < near || room <= 0.0 }
        };
        let Some(line) = self.stops.iter().filter(|s| ahead(s)).map(|s| middle(s.rect)).min_by(f32::total_cmp) else {
            return scrolled;
        };
        let across = |s: &Stop| match standing {
            Some(from) => {
                let gap = (from.rect.left() - s.rect.right()).max(s.rect.left() - from.rect.right());
                let within = from.rect.x_range().contains(s.rect.center().x) || s.rect.x_range().contains(from.rect.center().x);
                if within { 0.0 } else { gap.max(1.0) }
            }
            None => s.rect.left(),
        };
        let beside = self.stops.iter().enumerate().filter(|(_, s)| ahead(s) && middle(s.rect) <= line + row * SAME_LINE);
        let next = beside.min_by(|(_, a), (_, b)| across(a).total_cmp(&across(b)).then(middle(a.rect).total_cmp(&middle(b.rect))));
        match next {
            Some((_, s)) if s.moves && room > 0.0 && span(s.rect).1 > far + pace => scrolled,
            Some((next, _)) => (Some(next), 0.0),
            None => scrolled,
        }
    }

    /// The stop beside `at`, to its right or left. To the left also one a few
    /// rows off, where the line has none: what a brace gathers stands in the
    /// middle of it, and of two columns the left one can be the longer.
    fn beside(&self, at: Option<usize>, right: bool) -> Option<usize> {
        let row = self.row;
        let from = self.standing(at)?.rect;
        let away = |r: Rect| if right { r.left() - from.right() } else { from.left() - r.right() };
        let apart = |r: Rect| (r.center().y - from.center().y).abs();
        let there = || self.stops.iter().enumerate().filter(|(_, s)| away(s.rect) > -row * 0.25 && self.in_sight(s));
        let nearest = |a: &Stop, b: &Stop| away(a.rect).total_cmp(&away(b.rect)).then(apart(a.rect).total_cmp(&apart(b.rect)));
        let on_the_line = there().filter(|(_, s)| apart(s.rect) <= row * SAME_LINE).min_by(|(_, a), (_, b)| nearest(a, b));
        let near_it = || there().filter(|(_, s)| !right && apart(s.rect) <= row * STEP_ROWS).min_by(|(_, a), (_, b)| nearest(a, b));
        on_the_line.or_else(near_it).map(|(at, _)| at)
    }

    /// Where `go` leads from `at`: the stop then stood on, and how far the page
    /// scrolls for it.
    fn go(&self, at: Option<usize>, go: Go) -> (Option<usize>, f32) {
        let (above, below, tall) = self.view.map_or((0.0, 0.0, 0.0), |v| (v.above, v.below, v.seen.height()));
        let page = (tall - self.row * PAGE_KEEPS_ROWS).max(self.row);
        match go {
            Go::Down => self.step(at, true),
            Go::Up => self.step(at, false),
            Go::PageDown => (at, page.min(below)),
            Go::PageUp => (at, -page.min(above)),
            Go::Top => ((!self.stops.is_empty()).then_some(0), -above),
            Go::Foot => (self.stops.len().checked_sub(1), below),
        }
    }
}

fn with<R>(ctx: &egui::Context, change: impl FnOnce(&mut PageKeys) -> R) -> R {
    ctx.data_mut(|d| change(d.get_temp_mut_or_default(egui::Id::unique("page-keys"))))
}

/// Draw the page `key`, `width` wide from where the layout stands, its rows
/// `row` tall; `hand`, whether the keyboard is in it. The keyboard arriving stands on the first
/// thing in sight there is to press.
pub(super) fn in_page<R>(ui: &mut Ui, key: &'static str, hand: bool, width: f32, row: f32, draw: impl FnOnce(&mut Ui) -> R) -> R {
    let rect = Rect::from_min_size(ui.cursor().min, Vec2::new(width, ui.available_height()));
    let pass = ui.ctx().cumulative_pass_nr();
    with(ui.ctx(), |keys| keys.drawing = Some(Page { key, hand, rect, stops: Vec::new(), view: None, scrolling: false, pass, row }));
    let out = draw(ui);
    let arrived = with(ui.ctx(), |keys| {
        let page = keys.drawing.take()?;
        let arrived = hand && keys.on != Some(key);
        if hand {
            if arrived {
                keys.on = Some(key);
                keys.at = page.first();
                keys.hushed = false;
            }
            (keys.act, keys.nudge, keys.follow, keys.scroll) = (false, 0, false, 0.0);
        }
        keys.drawn.retain(|p| p.key != key && p.pass + 1 >= pass);
        keys.drawn.push(page);
        Some(arrived)
    });
    if arrived == Some(true) {
        ui.ctx().request_repaint();
    }
    out
}

/// What the keyboard does at a stop.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Stood {
    /// It stands on it.
    pub(super) on: bool,
    /// And `enter` was pressed.
    pub(super) act: bool,
    /// Steps up, or down below nought, asked for with `shift`.
    pub(super) nudge: i32,
}

/// Called by everything on a page that a click does something to, as it is
/// drawn and before its words are: `rect`, all of it that answers, and `plate`,
/// where its plate goes. Painted there while the keyboard stands on it.
pub(super) fn stood(ui: &Ui, rect: Rect, plate: Rect, palette: &Palette) -> Stood {
    stood_wearing(ui, rect, plate, true, palette)
}

/// [`stood`], the plate only where it `wears` one: the word in use among
/// several side by side says by its line that the keyboard is there.
fn stood_wearing(ui: &Ui, rect: Rect, plate: Rect, wears: bool, palette: &Palette) -> Stood {
    let (stood, follow, shown) = with(ui.ctx(), |keys| {
        let Some(page) = keys.drawing.as_mut() else { return (Stood::default(), false, None) };
        let at = page.stops.len();
        let moves = page.scrolling;
        page.stops.push(Stop { rect, moves });
        if !page.hand || keys.on != Some(page.key) {
            return (Stood::default(), false, None);
        }
        let id = egui::Id::unique(("page-stop", page.key, at));
        let on = keys.at == Some(at) && !keys.hushed;
        if !on {
            return (Stood::default(), false, Some((id, false)));
        }
        let stood = Stood { on, act: std::mem::take(&mut keys.act), nudge: std::mem::take(&mut keys.nudge) };
        (stood, std::mem::take(&mut keys.follow) && moves, Some((id, true)))
    });
    if follow {
        ui.scroll_to_rect(rect.expand2(Vec2::new(0.0, rect.height() * 2.0)), None);
    }
    if let Some((id, on)) = shown {
        let shown = ui.ctx().animate_bool_with_time(id, on && wears, HOVER_FADE);
        if shown > 0.0 {
            ui.painter().rect_filled(plate, theme::ROW_RADIUS, marker_colour(palette).gamma_multiply(shown));
        }
    }
    stood
}

/// [`stood`], for what answers a click: `enter` is one. Whether the keyboard
/// stands on it.
pub(super) fn stop(ui: &Ui, plate: Rect, response: &mut Response, palette: &Palette) -> bool {
    stop_among(ui, plate, response, false, palette)
}

/// [`stop`], for a word among several side by side: the one `in_use` wears no
/// plate, under the keyboard as under the pointer.
pub(super) fn stop_among(ui: &Ui, plate: Rect, response: &mut Response, in_use: bool, palette: &Palette) -> bool {
    let stood = stood_wearing(ui, plate, plate, !in_use, palette);
    if stood.act {
        response.flags.set(egui::response::Flags::FAKE_PRIMARY_CLICKED, true);
    }
    stood.on
}

/// The part of the page that scrolls begins, `ui` inside it: what is drawn now
/// moves, and is scrolled as far as a key asked.
pub(super) fn scrolling_begins(ui: &Ui) {
    let by = with(ui.ctx(), |keys| {
        let page = keys.drawing.as_mut()?;
        page.scrolling = true;
        page.hand.then(|| std::mem::take(&mut keys.scroll))
    });
    if let Some(by) = by.filter(|by| *by != 0.0) {
        ui.scroll_with_delta(Vec2::new(0.0, -by));
    }
}

/// And it ends: what was seen of it, and how much of it lies over and under
/// that.
pub(super) fn scrolling_ends(ui: &Ui, seen: Rect, above: f32, below: f32) {
    with(ui.ctx(), |keys| {
        if let Some(page) = keys.drawing.as_mut() {
            page.scrolling = false;
            page.view = Some(View { seen, above, below });
        }
    });
}

/// Whether the page being drawn has the keyboard.
pub(super) fn page_has_hand(ui: &Ui) -> bool {
    with(ui.ctx(), |keys| keys.drawing.as_ref().is_some_and(|p| p.hand))
}

/// A key's way through the page the keyboard is in.
pub(in crate::gui) fn go_on_page(ctx: &egui::Context, key: &'static str, go: Go) {
    with(ctx, |keys| {
        let at = keys.at.filter(|_| keys.on == Some(key));
        let Some(page) = keys.drawn.iter().find(|p| p.key == key) else { return };
        let (at, scroll) = page.go(at, go);
        keys.at = at;
        keys.on = Some(key);
        keys.hushed = false;
        keys.scroll = scroll;
        keys.follow = scroll == 0.0;
    });
}

/// `→` or `←` on it: to what stands beside; whether anything does.
pub(in crate::gui) fn go_beside_on_page(ctx: &egui::Context, key: &'static str, right: bool) -> bool {
    with(ctx, |keys| {
        let at = keys.at.filter(|_| keys.on == Some(key));
        let next = keys.drawn.iter().find(|p| p.key == key).and_then(|p| p.beside(at, right));
        if next.is_some() {
            (keys.at, keys.hushed, keys.follow) = (next, false, true);
        }
        next.is_some()
    })
}

/// `enter` on it; whether it stands on anything to press.
pub(in crate::gui) fn act_on_page(ctx: &egui::Context, key: &'static str) -> bool {
    with(ctx, |keys| {
        let at = keys.at.filter(|_| keys.on == Some(key) && !keys.hushed);
        let there = keys.drawn.iter().find(|p| p.key == key).is_some_and(|p| p.standing(at).is_some());
        keys.act = there;
        there
    })
}

/// `shift` + `↑` or `↓` on it, `by` steps up.
pub(in crate::gui) fn nudge_on_page(ctx: &egui::Context, by: i32) {
    with(ctx, |keys| keys.nudge = by);
}

/// The keyboard is in no page: the next one it comes to is arrived at anew.
pub(in crate::gui) fn leave_page(ctx: &egui::Context) {
    with(ctx, |keys| keys.on = None);
}

/// The pages with nothing for the keyboard on them: nothing to press, and all
/// of it in sight.
pub(in crate::gui) fn pages_at_rest(ctx: &egui::Context) -> Vec<&'static str> {
    with(ctx, |keys| keys.drawn.iter().filter(|p| p.stops.is_empty() && p.view.is_none_or(|v| v.above + v.below < 1.0)).map(|p| p.key).collect())
}

/// What a press of the pointer means for the keyboard, going by the pages last
/// drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::gui) enum Pressed {
    /// On this page.
    On(&'static str),
    /// Beside the pages, in another column.
    Beside,
}

/// Where the pointer was pressed this frame, if on a page or in a column
/// beside one. On a page the next step goes on from what was pressed.
pub(in crate::gui) fn page_pressed(ctx: &egui::Context) -> Option<Pressed> {
    let at = ctx.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten())?;
    let now = ctx.cumulative_pass_nr();
    with(ctx, |keys| {
        let pages = || keys.drawn.iter().filter(|p| p.pass + 1 >= now);
        let on = pages().find(|p| p.rect.with_max_x(p.rect.right() + EXTENT_REACH).contains(at));
        let Some(page) = on else {
            return pages().any(|p| p.rect.y_range().contains(at.y)).then_some(Pressed::Beside);
        };
        let (key, stop) = (page.key, page.stops.iter().position(|s| s.rect.contains(at)));
        (keys.on, keys.at, keys.hushed) = (Some(key), stop, true);
        Some(Pressed::On(key))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: f32 = 24.0;

    fn stop(x: f32, y: f32, moves: bool) -> Stop {
        Stop { rect: Rect::from_min_size(egui::pos2(x, y), Vec2::new(60.0, ROW)), moves }
    }

    /// A page seen from 100 to 400.
    fn page(stops: Vec<Stop>, above: f32, below: f32) -> Page {
        let seen = Rect::from_min_max(egui::pos2(0.0, 100.0), egui::pos2(300.0, 400.0));
        Page { key: "page", hand: true, rect: seen, stops, view: Some(View { seen, above, below }), scrolling: false, pass: 0, row: ROW }
    }

    #[test]
    fn a_step_goes_to_the_next_thing_to_press_and_scrolls_where_there_is_none() {
        let p = page(vec![stop(0.0, 150.0, true), stop(0.0, 174.0, true), stop(0.0, 420.0, true), stop(0.0, 900.0, true)], 0.0, 800.0);
        assert_eq!(p.first(), Some(0));
        assert_eq!(p.step(None, true), (Some(0), 0.0));
        assert_eq!(p.step(Some(0), true), (Some(1), 0.0));
        assert_eq!(p.step(Some(1), true), (Some(2), 0.0));
        let p = page(vec![stop(0.0, 150.0, true), stop(0.0, 900.0, true)], 0.0, 800.0);
        assert_eq!(p.step(Some(0), true), (Some(0), 3.0 * ROW));
        let p = page(vec![stop(0.0, 150.0, true)], 50.0, 0.0);
        assert_eq!(p.step(Some(0), true), (Some(0), 0.0));
        assert_eq!(p.step(Some(0), false), (Some(0), -50.0));
    }

    #[test]
    fn from_out_of_sight_a_step_begins_at_the_edge_it_comes_from() {
        let p = page(vec![stop(0.0, -300.0, true), stop(0.0, 150.0, true), stop(0.0, 360.0, true)], 500.0, 500.0);
        assert_eq!(p.standing(Some(0)), None);
        assert_eq!(p.step(Some(0), true), (Some(1), 0.0));
        assert_eq!(p.step(Some(0), false), (Some(2), 0.0));
    }

    #[test]
    fn what_stands_over_the_scrolling_part_comes_when_that_is_at_its_top() {
        let stops = vec![stop(0.0, 60.0, false), stop(0.0, 150.0, true)];
        assert_eq!(page(stops.clone(), 0.0, 90.0).step(Some(1), false), (Some(0), 0.0));
        assert_eq!(page(stops.clone(), 40.0, 90.0).step(Some(1), false), (Some(1), -40.0));
        assert_eq!(page(stops.clone(), 0.0, 90.0).step(Some(0), true), (Some(1), 0.0));
        assert_eq!(page(stops, 0.0, 90.0).first(), Some(0));
    }

    #[test]
    fn beside_each_other_the_arrows_go_across_and_a_step_keeps_its_place() {
        let mut p = page((0..6).map(|i| stop((i % 3) as f32 * 60.0, 150.0 + (i / 3) as f32 * ROW, false)).collect(), 0.0, 0.0);
        p.view = None;
        assert_eq!(p.beside(Some(0), true), Some(1));
        assert_eq!(p.beside(Some(1), false), Some(0));
        assert_eq!(p.beside(Some(2), true), None);
        assert_eq!(p.beside(None, true), None);
        assert_eq!(p.step(Some(2), true), (Some(5), 0.0));
        assert_eq!(p.step(Some(4), false), (Some(1), 0.0));
        assert_eq!(p.go(Some(4), Go::Top), (Some(0), 0.0));
        assert_eq!(p.go(Some(0), Go::Foot), (Some(5), 0.0));
    }

    /// Of a tree every name can be come to: one set between two others is
    /// beside both.
    #[test]
    fn a_name_between_two_rows_is_reached_across() {
        let p = page(vec![stop(0.0, 162.0, true), stop(100.0, 150.0, true), stop(100.0, 174.0, true)], 0.0, 0.0);
        assert_eq!(p.step(Some(1), true), (Some(2), 0.0));
        assert_eq!(p.beside(Some(2), false), Some(0));
        assert_eq!(p.beside(Some(0), true), Some(1));
        let p = page(vec![stop(0.0, 186.0, true), stop(100.0, 150.0, true), stop(100.0, 222.0, true)], 0.0, 0.0);
        assert_eq!(p.beside(Some(2), false), Some(0));
        assert_eq!(p.beside(Some(0), true), None);
    }

    #[test]
    fn a_whole_page_keeps_two_rows_of_the_last_and_stops_at_the_ends() {
        let p = page(vec![], 90.0, 1000.0);
        assert_eq!(p.go(None, Go::PageDown), (None, 300.0 - 2.0 * ROW));
        assert_eq!(p.go(None, Go::PageUp), (None, -90.0));
        assert_eq!(p.go(None, Go::Foot), (None, 1000.0));
        assert_eq!(p.go(None, Go::Top), (None, -90.0));
    }
}
