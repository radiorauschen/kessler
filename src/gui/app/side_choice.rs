//! „wechseln" at the head of a column that takes turns with others: what can
//! stand in its place, listed where its contents were, to be clicked.

use crate::gui::*;
use egui::{Key, Modifiers};

/// What stands in the fourth column or the side: one of the library's, or the
/// songs kept from the radio, which have their place there too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::gui) enum Beside {
    Songs,
    Side(Fourth),
}

impl Beside {
    /// What its head says, and the foot of the narrow window.
    pub(in crate::gui) fn name(self) -> &'static str {
        match self {
            Beside::Songs => tr!("gemerkte lieder"),
            Beside::Side(Fourth::Queue) => tr!("warteschlange"),
            Beside::Side(Fourth::Lists) => tr!("listen"),
            Beside::Side(Fourth::Device) => "ipod",
            Beside::Side(Fourth::Log) => "log",
            Beside::Side(Fourth::Artist) => tr!("informationen"),
            Beside::Side(Fourth::Lyrics) => tr!("liedtext"),
            Beside::Side(Fourth::Others) => tr!("andere künstler:innen"),
            Beside::Side(Fourth::Equalizer) => "equalizer",
        }
    }

    /// The key that opens it. The iPod's column has none.
    pub(in crate::gui) fn key(self) -> &'static str {
        match self {
            Beside::Songs | Beside::Side(Fourth::Lists) => "u",
            Beside::Side(Fourth::Queue) => "w",
            Beside::Side(Fourth::Device) => "",
            Beside::Side(Fourth::Log) => "t",
            Beside::Side(Fourth::Artist) => "i",
            Beside::Side(Fourth::Lyrics) => "y",
            Beside::Side(Fourth::Others) => "o",
            Beside::Side(Fourth::Equalizer) => "z",
        }
    }
}

/// What a column lists in place of its contents, once „wechseln" was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::gui) struct SideChoice {
    /// The column whose place it is.
    pub(in crate::gui) of: Beside,
    view: View,
    /// What stood in the places then: the list goes when that changes.
    standing: [Option<Beside>; 2],
    /// The row the keyboard stands on; none until an arrow is pressed.
    pub(in crate::gui) at: Option<usize>,
    /// The column was opened only for its list: going back closes it.
    opened: bool,
}

/// What can take turns in a place. `all`: everything open has a column of its
/// own, so the side has nothing to take turns with. `split`: the queue and the
/// lists have their column, the side one beside it.
fn choices(view: View, split: bool, all: bool, of: Beside) -> Vec<Beside> {
    use Fourth::*;
    const LEFT: [Fourth; 2] = [Queue, Lists];
    const SIDE: [Fourth; 5] = [Artist, Lyrics, Others, Equalizer, Log];
    let sides = |of: &[Fourth]| of.iter().copied().map(Beside::Side).collect::<Vec<_>>();
    match (view, of) {
        (_, Beside::Side(Device)) => Vec::new(),
        (View::Podcasts, _) => sides(&[Queue, Artist, Equalizer, Log]),
        (View::Music, Beside::Side(Queue | Lists)) if split => sides(&LEFT),
        _ if all => Vec::new(),
        (View::Radio, _) => {
            let mut list = sides(&[Artist, Lyrics, Equalizer, Log]);
            list.insert(1, Beside::Songs);
            list
        }
        (View::Music, _) if !split => [sides(&LEFT), sides(&SIDE)].concat(),
        (View::Music | View::Ipod, _) => sides(&SIDE),
    }
}

/// The columns a view can have beside its own, for the rows that open them:
/// the lists and the queue, then the side. Without the radio's kept songs,
/// which are a filter there, and the iPod's column, which has no key.
fn to_open(view: View) -> Vec<Vec<Beside>> {
    let all = choices(view, false, false, Beside::Side(Fourth::Artist)).into_iter().filter(|of| *of != Beside::Songs);
    let (mut left, side): (Vec<_>, Vec<_>) = all.partition(|of| matches!(of, Beside::Side(Fourth::Queue | Fourth::Lists)));
    left.reverse();
    [left, side].into_iter().filter(|block| !block.is_empty()).collect()
}

impl GuiApp {
    /// [`to_open`], in this view.
    pub(in crate::gui) fn columns_to_open(&self) -> Vec<Vec<Beside>> {
        to_open(self.view_shown())
    }

    /// Whether `of` has its column in this view now.
    pub(in crate::gui) fn stands_beside(&self, of: Beside) -> bool {
        match of {
            Beside::Songs => self.radio_songs_open,
            Beside::Side(Fourth::Queue) if !self.showing_podcasts() => self.queue_open(),
            Beside::Side(Fourth::Lists) => self.lists_open(),
            Beside::Side(side) => self.in_sight(side),
        }
    }

    /// What can stand where `of` stands, itself among them.
    pub(in crate::gui) fn side_choices(&self, of: Beside) -> Vec<Beside> {
        choices(self.view_shown(), self.split(), self.all_sides(), of)
    }

    /// Whether `of`'s column lists what else could stand there. Not while
    /// something is carried, which may be on its way into the column.
    pub(in crate::gui) fn choosing(&self, of: Beside) -> bool {
        self.dragging.is_none() && self.side_choice.is_some_and(|c| c.of == of)
    }

    /// „wechseln" clicked at the head of `of`: its list, or its contents again.
    pub(in crate::gui) fn turn_side_choice(&mut self, of: Beside) {
        self.side_choice = match self.side_choice {
            Some(choice) if choice.of == of => None,
            _ => Some(SideChoice { of, view: self.view_shown(), standing: self.standing_beside(), at: None, opened: false }),
        };
    }

    /// `shift` + `w`: the list by the keyboard, standing on what is there now,
    /// or back out of it. Of two places the one the keyboard is in, else the
    /// side; with nothing open, a column is opened for it.
    fn side_choice_by_key(&mut self, ctx: &egui::Context) {
        if self.side_choice.is_some() {
            self.leave_side_choice();
            return;
        }
        let [left, right] = self.standing_beside();
        let in_left = self.focused(Column::Queue) || self.focused(Column::Lists);
        let standing = if in_left { left.or(right) } else { right.or(left) };
        let turning = |of: &Beside| self.side_choices(*of).len() > 1;
        let found = [standing, left, right].into_iter().flatten().find(turning);
        let opened = found.is_none();
        let of = match found {
            Some(of) => of,
            None if standing.is_some() => return,
            None => {
                let first = match self.view_shown() {
                    View::Music | View::Podcasts => Beside::Side(Fourth::Queue),
                    View::Radio | View::Ipod => Beside::Side(Fourth::Artist),
                };
                if !turning(&first) {
                    return;
                }
                self.toggle_beside(first);
                first
            }
        };
        let at = self.side_choices(of).iter().position(|c| *c == of);
        self.side_choice = Some(SideChoice { of, view: self.view_shown(), standing: self.standing_beside(), at, opened });
        if self.narrow {
            match self.view_shown() {
                View::Music | View::Ipod => self.focus = Column::Queue,
                View::Podcasts => self.podcasts.focus = 3,
                View::Radio => {
                    self.enter_the_side(false);
                }
            }
            library::strips_to_their_side(ctx);
        }
    }

    /// Back from the list without a choice: the column as it was, or away
    /// again where it was opened for the list.
    fn leave_side_choice(&mut self) {
        if let Some(choice) = self.side_choice.take().filter(|c| c.opened) {
            self.toggle_beside(choice.of);
        }
    }

    /// The list goes with the columns it was asked for among: one opened or
    /// closed by its key, the view changed.
    pub(in crate::gui) fn settle_side_choice(&mut self) {
        let Some(choice) = self.side_choice else { return };
        if choice.view != self.view_shown() || choice.standing != self.standing_beside() {
            self.side_choice = None;
        }
    }

    /// What of the side the radio's row shows. Not the iPod, which has the
    /// library's columns. The songs kept go before all of it.
    pub(in crate::gui) fn beside_the_programme(&self) -> Option<Beside> {
        if self.songs_over_the_side() {
            return Some(Beside::Songs);
        }
        self.right_side().filter(|side| *side != Fourth::Device).map(Beside::Side)
    }

    /// What stands in the podcasts' last column.
    pub(in crate::gui) fn beside_the_episode(&self) -> Option<Beside> {
        let side = if self.log_open {
            Fourth::Log
        } else if self.eq_open {
            Fourth::Equalizer
        } else if self.podcasts.info_open {
            Fourth::Artist
        } else if self.config.ui.podcast_queue {
            Fourth::Queue
        } else {
            return None;
        };
        Some(Beside::Side(side))
    }

    /// What stands in the places where columns take turns, in this view.
    fn standing_beside(&self) -> [Option<Beside>; 2] {
        match self.view_shown() {
            View::Podcasts => [self.beside_the_episode(), None],
            View::Radio => [self.beside_the_programme(), None],
            _ if self.split() => [self.left_side(), self.right_side()].map(|s| s.map(Beside::Side)),
            _ => [self.fourth_open().then(|| Beside::Side(self.fourth())), None],
        }
    }

    /// `of` opened in its place, or put away: what its key does here.
    pub(in crate::gui) fn toggle_beside(&mut self, of: Beside) {
        let podcasts = self.showing_podcasts();
        match of {
            Beside::Songs => self.toggle_radio_songs(),
            Beside::Side(Fourth::Queue) if podcasts => self.toggle_episode_queue(),
            Beside::Side(Fourth::Artist) if podcasts => self.podcast_info(),
            Beside::Side(Fourth::Queue) => self.toggle_queue(),
            Beside::Side(Fourth::Lists) => {
                if let Err(e) = self.toggle_lists() {
                    self.set_status(format!("{e}"));
                }
            }
            Beside::Side(Fourth::Log) => self.toggle_log(),
            Beside::Side(Fourth::Artist) => self.toggle_artist(),
            Beside::Side(Fourth::Lyrics) => self.toggle_lyrics(),
            Beside::Side(Fourth::Others) => self.toggle_gaps(),
            Beside::Side(Fourth::Equalizer) => self.toggle_eq(),
            Beside::Side(Fourth::Device) => {}
        }
    }

    /// The podcasts' queue, or away with it. With something else in its place
    /// it comes back, rather than being put away unseen.
    pub(in crate::gui) fn toggle_episode_queue(&mut self) {
        let shown = self.in_sight(Fourth::Queue);
        self.podcasts.info_open = false;
        self.put_sides(Sides::default());
        self.config.ui.podcast_queue = !shown;
        self.save_config();
    }

    /// `to` chosen from the list; what stands there already only gets its
    /// contents back.
    pub(in crate::gui) fn choose_beside(&mut self, to: Beside) {
        self.side_choice = None;
        if self.standing_beside().contains(&Some(to)) {
            return;
        }
        self.toggle_beside(to);
    }

    /// The keys while a list stands in a column: up and down it, `enter`
    /// takes a row, a row's own letter opens it, escape goes back. `shift` +
    /// `w` brings the list. Whether they were for it. What deletes
    /// or acts on a row is kept from the rows out of sight behind it.
    pub(in crate::gui) fn handle_side_choice_keys(&mut self, ctx: &egui::Context) -> bool {
        if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::W)) {
            self.side_choice_by_key(ctx);
            return true;
        }
        let Some(choice) = self.side_choice.filter(|c| self.choosing(c.of)) else { return false };
        const NONE: Modifiers = Modifiers::NONE;
        let taken = |k: Key| ctx.input_mut(|i| i.count_and_consume_key(NONE, k)) as i64;
        if taken(Key::Escape) > 0 {
            self.leave_side_choice();
            return true;
        }
        let list = self.side_choices(choice.of);
        if ctx.input(|i| i.modifiers.is_none()) {
            let named = |to: &&Beside| Key::from_name(&to.key().to_uppercase()).is_some_and(|k| taken(k) > 0);
            if let Some(to) = list.iter().find(named) {
                self.choose_beside(*to);
                return true;
            }
        }
        let from = choice.at.or_else(|| list.iter().position(|c| *c == choice.of)).unwrap_or(0);
        let by = taken(Key::ArrowDown) + taken(Key::J) - taken(Key::ArrowUp) - taken(Key::K);
        if by != 0 {
            let at = (from as i64 + by).clamp(0, list.len() as i64 - 1) as usize;
            self.side_choice = Some(SideChoice { at: Some(at), ..choice });
            return true;
        }
        if taken(Key::Enter) > 0 {
            if let Some(to) = choice.at.and_then(|at| list.get(at)) {
                self.choose_beside(*to);
            }
            return true;
        }
        let mut held_back = taken(Key::D) + taken(Key::Backspace) + taken(Key::Delete);
        held_back += ctx.input_mut(|i| i.count_and_consume_key(Modifiers::SHIFT, Key::D)) as i64;
        held_back > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_place_lists_what_takes_turns_there() {
        let side = Beside::Side;
        let names = |view, split, all, of| choices(view, split, all, of).into_iter().map(Beside::key).collect::<String>();
        assert_eq!(names(View::Music, false, false, side(Fourth::Queue)), "wuiyozt");
        assert_eq!(names(View::Music, false, false, side(Fourth::Log)), "wuiyozt");
        assert_eq!(names(View::Music, true, false, side(Fourth::Queue)), "wu");
        assert_eq!(names(View::Music, true, false, side(Fourth::Log)), "iyozt");
        assert_eq!(names(View::Music, true, true, side(Fourth::Lists)), "wu");
        assert_eq!(names(View::Music, true, true, side(Fourth::Log)), "");
        assert_eq!(names(View::Radio, false, false, Beside::Songs), "iuyzt");
        assert_eq!(names(View::Radio, true, true, Beside::Songs), "");
        assert_eq!(names(View::Podcasts, true, true, side(Fourth::Queue)), "wizt");
        assert_eq!(names(View::Ipod, false, false, side(Fourth::Lyrics)), "iyozt");
        assert_eq!(names(View::Ipod, false, false, side(Fourth::Device)), "");
    }

    #[test]
    fn each_view_offers_the_columns_it_can_have() {
        let keys = |view| to_open(view).into_iter().map(|block| block.into_iter().map(Beside::key).collect::<String>()).collect::<Vec<_>>();
        assert_eq!(keys(View::Music), ["uw", "iyozt"]);
        assert_eq!(keys(View::Radio), ["iyzt"]);
        assert_eq!(keys(View::Podcasts), ["w", "izt"]);
        assert_eq!(keys(View::Ipod), ["iyozt"]);
    }

    #[test]
    fn a_column_always_stands_in_its_own_list() {
        for view in [View::Music, View::Radio, View::Podcasts, View::Ipod] {
            for split in [false, true] {
                for of in [Fourth::Artist, Fourth::Equalizer, Fourth::Log].map(Beside::Side) {
                    assert!(choices(view, split, false, of).contains(&of), "{of:?}");
                }
            }
        }
    }
}
