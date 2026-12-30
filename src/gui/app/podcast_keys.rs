//! The podcasts by the keyboard, as the music's columns are worked.
//!
//! Four columns take the keyboard: the podcasts (0), their episodes (1), the
//! episode's page (2), and the podcasts' queue or whatever is open in its
//! place (3). The keys of the pages among them are in
//! [`crate::gui::app::side_keys`]; the ones here are the lists'.
//!
//! - `↑` `↓` (`k` `j`): in the first column the next row is chosen at
//!   once, as an artist is; in the others the next episode is looked at.
//! - `←` `→` (`h` `l`): the column before or after.
//! - `enter`: from the first column into the episodes; on an episode,
//!   play it.
//! - `shift` + `↑` `↓`: more episodes picked, from the one looked at.
//! - `cmd` + `a`: every episode of the list picked. Picked, the right-click
//!   menu does to them all.
//! - `a`: into the queue, or out of it; `backspace` / `d`: archived, or
//!   back; on several picked, to all of them.
//! - `gg` / `G`: to the top or the foot of the column.
//!
//! In the queue, as in the music's: its played rows, the episode playing
//! and what comes after are one list to step through; `backspace` / `d`
//! take a row out, `shift` + `j` `k` carry a row of what is to come up or
//! down, `shift` + `d` twice empties it all, `enter` plays.

use crate::gui::*;
use crate::podcast::{Episode, Show};

/// A row of the podcasts' first column, as the keyboard steps through it.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::gui) enum ShowRow {
    All,
    /// „alle abos": the podcasts followed, in the column beside the filters'.
    Shows,
    Open,
    Fetched,
    Starred,
    Podcast(Show),
}

impl GuiApp {
    /// The first column's rows, as it draws them: „alle", „offen",
    /// „heruntergeladen", „gemerkt" while there is any, then the podcasts — or,
    /// under a search, what it found: „folgen" where any episode matches,
    /// the podcasts followed it found something in, then the directory's.
    fn podcast_rows(&self) -> Vec<ShowRow> {
        if let Some((followed, directory)) = self.podcasts_found() {
            let mut rows: Vec<ShowRow> = Vec::new();
            if self.found_episodes().is_some() {
                rows.push(ShowRow::All);
            }
            rows.extend(followed.into_iter().map(|f| ShowRow::Podcast(f.show)));
            rows.extend(directory.into_iter().map(ShowRow::Podcast));
            return rows;
        }
        if self.filters_at.is_some() {
            return match self.podcasts.chosen {
                Some(_) => self.shows_in_order().into_iter().map(ShowRow::Podcast).collect(),
                None => self.podcast_column_views(),
            };
        }
        let mut rows = self.podcast_views();
        rows.extend(self.shows_in_order().into_iter().map(ShowRow::Podcast));
        rows
    }

    /// The views in the filters' own column: those switched on, and „alle
    /// abos" after „neueste", the way to the podcasts followed.
    pub(in crate::gui) fn podcast_column_views(&self) -> Vec<ShowRow> {
        let mut views = self.podcast_views();
        let at = usize::from(views.first() == Some(&ShowRow::All));
        views.insert(at, ShowRow::Shows);
        views
    }

    /// Whether „alle abos" is the view: chosen, or a podcast chosen beside
    /// it — or nothing else chosen where „neueste" is switched off, which
    /// leaves the podcasts as what the view opens on.
    pub(in crate::gui) fn on_all_shows(&self) -> bool {
        let panel = &self.podcasts;
        let nothing_else = !panel.only_open && !panel.only_fetched && !panel.only_starred;
        panel.chosen.is_some() || (nothing_else && (panel.all_shows || !self.config.ui.podcast_newest))
    }

    /// Whether the podcasts followed stand in a column of their own: always,
    /// but beside the filters' own column, where „alle abos" opens them and
    /// every other filter opens its episodes in their place. Under a search
    /// what it found stands there.
    pub(in crate::gui) fn shows_shown(&self) -> bool {
        self.shows_shown_beside(self.filters_at.is_some())
    }

    /// [`Self::shows_shown`], with the filters' column there or not.
    pub(in crate::gui) fn shows_shown_beside(&self, filters_apart: bool) -> bool {
        !filters_apart || self.podcasts_found().is_some() || self.on_all_shows()
    }

    /// Whether the episodes and the episode's page are away: beside the
    /// filters' own column with „alle abos" and no podcast chosen yet, the
    /// podcasts stand in their place, as the names stand in the records'
    /// beside „alle künstler:innen".
    pub(in crate::gui) fn episodes_away(&self) -> bool {
        self.filters_at.is_some() && self.podcasts.chosen.is_none() && self.podcasts_found().is_none() && self.on_all_shows()
    }

    /// „alle abos": the podcasts followed beside the filters, none chosen, and
    /// no episode.
    pub(in crate::gui) fn choose_all_shows(&mut self) {
        self.choose_podcast(None);
        self.podcasts.all_shows = true;
        self.let_the_episode_go();
    }

    /// Whether the episode's page keeps its column with no episode chosen:
    /// where the views stand over the podcasts, whose row then has the same
    /// three columns with every view. With the views in a column of their own
    /// the page comes with an episode and goes with it — asked of the setting,
    /// not of the room that column has just now.
    pub(in crate::gui) fn episode_page_stays(&self) -> bool {
        !self.config.ui.filters_apart
    }

    /// Whether the episode's page has its column.
    pub(in crate::gui) fn episode_page_shown(&self) -> bool {
        self.podcasts.episode.is_some() || self.episode_page_stays()
    }

    /// Whether there is anything on that page for the keyboard: an episode, or
    /// what can be done to those picked. The narrow window, one column at a
    /// time, goes to it only then too.
    pub(in crate::gui) fn episode_page_in_reach(&self) -> bool {
        self.podcasts.episode.is_some() || (self.episode_page_stays() && self.podcasts.picked.len() > 1)
    }

    /// No episode chosen any more: its page goes, what it held drawn until it
    /// is out of sight, or stands without one, and the keyboard goes back to
    /// the episodes.
    pub(in crate::gui) fn let_the_episode_go(&mut self) {
        if let Some(left) = self.podcasts.episode.take() {
            self.podcasts.page_left = Some(left);
        }
        if self.podcasts.focus == 2 {
            self.podcasts.focus = usize::from(!self.episodes_away());
        }
    }

    /// Another list beside the filters or the podcasts: the episode chosen
    /// stays where the list has it, as its row stays marked there.
    pub(in crate::gui) fn keep_the_episode_listed(&mut self) {
        let Some((episode, show)) = &self.podcasts.episode else { return };
        let of_it = self.podcasts.chosen.as_ref().is_some_and(|chosen| chosen.feed == show.feed);
        if !of_it && !self.podcasts.listed(self.config.ui.podcast_show_archived).iter().any(|(e, _)| e.id == episode.id) {
            self.let_the_episode_go();
        }
    }

    /// The views over the podcasts that are switched on.
    pub(in crate::gui) fn podcast_views(&self) -> Vec<ShowRow> {
        let ui = &self.config.ui;
        let views = [
            (ui.podcast_newest, ShowRow::All),
            (ui.podcast_open, ShowRow::Open),
            (ui.podcast_fetched, ShowRow::Fetched),
            (self.starred_row(), ShowRow::Starred),
        ];
        views.into_iter().filter_map(|(on, row)| on.then_some(row)).collect()
    }

    /// Which of them is chosen now; none while the newest are shown and their
    /// row is switched off.
    fn podcast_row_now(&self, rows: &[ShowRow]) -> Option<usize> {
        let panel = &self.podcasts;
        let now = if panel.only_open {
            Some(ShowRow::Open)
        } else if panel.only_fetched {
            Some(ShowRow::Fetched)
        } else if panel.only_starred {
            Some(ShowRow::Starred)
        } else if panel.chosen.is_none() && self.filters_at.is_some() && self.on_all_shows() {
            Some(ShowRow::Shows)
        } else {
            Some(panel.chosen.clone().map_or(ShowRow::All, ShowRow::Podcast))
        };
        now.and_then(|row| rows.iter().position(|r| *r == row))
    }

    pub(in crate::gui) fn choose_podcast_row(&mut self, row: ShowRow) {
        self.podcasts.doorstep.standing = false;
        match row {
            ShowRow::All => self.choose_podcast(None),
            ShowRow::Shows => self.choose_all_shows(),
            ShowRow::Open => self.choose_open(),
            ShowRow::Fetched => self.choose_fetched(),
            ShowRow::Starred => self.choose_starred(),
            ShowRow::Podcast(show) => self.choose_podcast(Some(show)),
        }
    }

    /// The rows of the column the keyboard is in, as episodes: the second
    /// column's list (as far as it is drawn), or the queue.
    fn podcast_list_here(&self) -> Vec<(Episode, Show)> {
        match self.podcasts.focus {
            3 => self.podcast_queue_rows(),
            _ => self.podcasts.episodes(self.config.ui.podcast_show_archived).0,
        }
    }

    /// The queue's rows as it draws them: what it has played, the episode
    /// playing, what comes after.
    pub(in crate::gui) fn podcast_queue_rows(&self) -> Vec<(Episode, Show)> {
        let kept = &self.podcasts.kept;
        let mut rows: Vec<(Episode, Show)> = kept.spent.iter().map(crate::podcast::Fetched::episode).collect();
        if self.playing_episode() {
            if let Some(now) = self.podcasts.playing_from.clone() {
                rows.push(now);
            }
        }
        rows.extend(kept.queue.iter().map(crate::podcast::Fetched::episode));
        rows
    }

    /// `backspace` in the queue: the row looked at out of it — a played one
    /// out of the played rows, one to come out of what comes; the one
    /// playing stays. The next row is looked at then, as the music's
    /// cursor stays where it was.
    pub(in crate::gui) fn take_out_of_episode_queue(&mut self, id: &str) {
        let before = self.podcast_queue_rows();
        let Some(at) = before.iter().position(|(e, _)| e.id == id) else { return };
        if self.podcasts.kept.spent.iter().any(|s| s.id == id) {
            self.forget_spent(id);
        } else if let Some(row) = self.podcasts.kept.queue.iter().find(|q| q.id == id) {
            let (episode, show) = row.episode();
            self.queue_episode(&episode, &show);
        } else {
            return;
        }
        let after = self.podcast_queue_rows();
        if let Some((episode, show)) = after.get(at.min(after.len().saturating_sub(1))).cloned() {
            self.podcast_cursor_to(episode, show);
        } else {
            self.podcasts.queue_cursor = None;
        }
    }

    /// The rows picked in the queue out of it, and nothing picked any more.
    pub(in crate::gui) fn take_picked_out_of_episode_queue(&mut self) {
        let picked = std::mem::take(&mut self.podcasts.picked);
        let ids: Vec<String> = picked.into_iter().map(|(e, _)| e.id).collect();
        self.take_all_out_of_episode_queue(&ids);
    }

    /// `backspace` on rows picked in the queue: each out of it, the played
    /// ones out of the played rows, those to come out of what comes; the one
    /// playing stays. The row after the first of them is looked at then.
    fn take_all_out_of_episode_queue(&mut self, ids: &[String]) {
        let before = self.podcast_queue_rows();
        let first = before.iter().position(|(e, _)| ids.contains(&e.id));
        let mut kept = crate::podcast::Kept::read();
        kept.spent.retain(|s| !ids.contains(&s.id));
        kept.queue.retain(|q| !ids.contains(&q.id));
        kept.write();
        self.podcasts.kept = kept;
        let after = self.podcast_queue_rows();
        match first.and_then(|at| after.get(at.min(after.len().saturating_sub(1))).cloned()) {
            Some((episode, show)) => self.podcast_cursor_to(episode, show),
            None => self.podcasts.queue_cursor = None,
        }
        self.set_notice(tr!("{} aus der warteschlange", before.len().saturating_sub(after.len())));
    }

    /// The row the keyboard stands on in the column it is in: in the queue
    /// the queue's own cursor, elsewhere the episode looked at.
    fn podcast_cursor_id(&self) -> Option<String> {
        if self.podcasts.focus == 3 {
            self.podcasts.queue_cursor.clone()
        } else {
            self.podcasts.episode.as_ref().map(|(e, _)| e.id.clone())
        }
    }

    /// Put the keyboard on `row` of the column it is in: in the queue only
    /// the queue's cursor moves — the episodes and the episode's page stay
    /// as they are, as the music's queue leaves the track list alone —
    /// elsewhere the episode is looked at.
    fn podcast_cursor_to(&mut self, episode: Episode, show: Show) {
        self.podcasts.follow.replace(Some(episode.id.clone()));
        if self.podcasts.focus == 3 {
            self.podcasts.queue_cursor = Some(episode.id);
        } else {
            self.choose_episode(episode, show);
        }
    }

    /// The row the keyboard stands on, as an episode, in the column it is
    /// in.
    fn podcast_cursor_row(&self) -> Option<(Episode, Show)> {
        let id = self.podcast_cursor_id()?;
        if self.podcasts.focus == 3 {
            self.podcast_queue_rows().into_iter().find(|(e, _)| e.id == id)
        } else {
            self.podcasts.episode.clone()
        }
    }

    /// Where the row the keyboard stands on is in that list.
    fn podcast_looked_at(&self, list: &[(Episode, Show)]) -> Option<usize> {
        let id = self.podcast_cursor_id()?;
        list.iter().position(|(e, _)| e.id == id)
    }

    /// One step, or many, through the column the keyboard is in.
    pub(in crate::gui) fn podcast_step(&mut self, by: i32) {
        if let Some(beside) = self.podcast_beside() {
            let shows = self.shows_in_order();
            let at = shows.iter().position(|show| show.feed == beside.feed).unwrap_or(0);
            if let Some(show) = shows.into_iter().nth(super::doorstep::stepped(at, by, self.podcasts.kept.show.len())) {
                self.podcasts.follow.replace(Some(show.feed.clone()));
                self.choose_podcast(Some(show));
            }
            return;
        }
        if self.podcasts.focus == 0 {
            let rows = self.podcast_rows();
            if rows.is_empty() {
                return;
            }
            let now = self.podcast_row_now(&rows);
            let last = rows.len() as i64 - 1;
            let to = match now {
                Some(now) => (now as i64 + i64::from(by)).clamp(0, last) as usize,
                None => (i64::from(by) - 1).clamp(0, last) as usize,
            };
            if Some(to) != now {
                if let ShowRow::Podcast(show) = &rows[to] {
                    self.podcasts.follow.replace(Some(show.feed.clone()));
                }
                self.choose_podcast_row(rows[to].clone());
            }
            return;
        }
        let list = self.podcast_list_here();
        if list.is_empty() {
            return;
        }
        let to = match self.podcast_looked_at(&list) {
            Some(at) => (at as i64 + i64::from(by)).clamp(0, list.len() as i64 - 1) as usize,
            None if by < 0 => list.len() - 1,
            None => 0,
        };
        self.podcasts.picked.clear();
        let (episode, show) = list[to].clone();
        self.podcast_cursor_to(episode, show);
        self.podcast_reach(to, list.len());
    }

    /// Near the end of the second column's page, the next page, as the
    /// pointer gets it by scrolling there.
    fn podcast_reach(&mut self, at: usize, len: usize) {
        if self.podcasts.focus == 1 && at + 3 >= len {
            let (_, total) = self.podcasts.episodes(self.config.ui.podcast_show_archived);
            if len < total {
                self.podcasts.more += crate::gui::app::podcasts::EPISODES_PAGE;
            }
        }
    }

    /// `shift` + `↑` `↓`: the run picked grows or shrinks at its far end,
    /// the one looked at staying where the run began.
    fn podcast_pick_by(&mut self, by: i32) {
        if self.podcasts.focus != 1 && self.podcasts.focus != 3 {
            return;
        }
        let list = self.podcast_list_here();
        let Some(from) = self.podcast_looked_at(&list) else {
            self.podcast_step(by);
            return;
        };
        let ends: Vec<usize> = self.podcasts.picked.iter().filter_map(|(e, _)| list.iter().position(|(l, _)| l.id == e.id)).collect();
        let moving = match (ends.iter().min(), ends.iter().max()) {
            (Some(&lo), Some(&hi)) => {
                if lo == from {
                    hi
                } else {
                    lo
                }
            }
            _ => from,
        };
        let to = (moving as i64 + i64::from(by)).clamp(0, list.len() as i64 - 1) as usize;
        let (a, b) = (from.min(to), from.max(to));
        self.podcasts.follow.replace(Some(list[to].0.id.clone()));
        self.podcasts.picked = list[a..=b].to_vec();
        self.podcast_reach(to, list.len());
    }

    /// The columns the keyboard goes along, by their places: the podcasts, the
    /// episodes while they are there, the episode's page while something is on
    /// it, and what stands beside them — the queue, the log — while something
    /// does that answers it.
    fn podcast_places(&self) -> Vec<usize> {
        let beside = self.beside_the_episode().is_some_and(|of| match of {
            super::Beside::Side(side) => self.answers_the_keys(side.key()),
            super::Beside::Songs => false,
        });
        let there = [true, !self.episodes_away(), self.episode_page_in_reach(), beside];
        there.into_iter().enumerate().filter_map(|(place, there)| there.then_some(place)).collect()
    }

    /// So many columns on; `round`, from the last to the first again.
    pub(in crate::gui) fn podcast_focus_by(&mut self, by: i32, round: bool) {
        if by != 0 && self.stand_beside_the_view(by > 0) {
            return;
        }
        if by > 0 && self.episodes_away() {
            if let Some(show) = self.podcast_beside() {
                self.podcasts.follow.replace(Some(show.feed.clone()));
                self.choose_podcast(Some(show));
                return;
            }
        }
        let (places, was) = (self.podcast_places(), self.podcasts.focus);
        let columns = places.len() as i32;
        let to = places.iter().rposition(|place| *place <= was).unwrap_or(0) as i32 + by;
        let to = places[if round { to.rem_euclid(columns) } else { to.clamp(0, columns - 1) } as usize];
        if ((was == 0 && by < 0) || (round && by > 0 && to < was)) && self.enter_the_navigation() {
            return;
        }
        self.podcast_focus_to(to);
        if by < 0 && was > 0 {
            self.stand_beside_the_view(true);
        }
    }

    /// The keyboard to the last column.
    pub(in crate::gui) fn podcast_focus_to_the_last(&mut self) {
        self.podcast_focus_to(self.podcast_places().last().copied().unwrap_or(0));
    }

    /// The keyboard to the column `to`.
    fn podcast_focus_to(&mut self, to: usize) {
        let was = self.podcasts.focus;
        self.podcasts.doorstep.standing = false;
        self.nav_hand = None;
        if to != was && !matches!((was, to), (1, 2) | (2, 1)) {
            self.podcasts.picked.clear();
        }
        self.podcasts.focus = to;
        if to == 1 || (to == 3 && self.page_in_hand().is_none()) {
            let list = self.podcast_list_here();
            if self.podcast_looked_at(&list).is_none() {
                let first = if self.podcasts.focus == 3 {
                    let spent = self.podcasts.kept.spent.len();
                    list.get(spent).or(list.last()).cloned()
                } else {
                    list.first().cloned()
                };
                if let Some((episode, show)) = first {
                    self.podcasts.picked.clear();
                    self.podcast_cursor_to(episode, show);
                }
            }
        }
    }

    /// The keys of the podcasts' view; what it does not take goes on to the
    /// keys every view has (playing, the volume, the menu …).
    pub(in crate::gui) fn handle_podcast_keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        const NONE: Modifiers = Modifiers::NONE;
        const SHIFT: Modifiers = Modifiers::SHIFT;
        let taken = |m: Modifiers, k: Key| ctx.input_mut(|i| i.count_and_consume_key(m, k));
        let pressed = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));

        if self.podcasts.focus > 2 && self.beside_the_episode().is_none() {
            self.podcasts.focus = if self.narrow { self.podcasts.before_the_fourth } else { 1 };
        }
        if self.podcasts.focus == 2 && !self.episode_page_in_reach() {
            self.podcasts.focus = usize::from(!self.episodes_away());
        }

        if !self.podcasts.picked.is_empty() && pressed(NONE, Key::Escape) {
            self.podcasts.picked.clear();
            return;
        }
        if self.podcasts.focus == 1 && self.podcasts.episode.is_some() && pressed(NONE, Key::Escape) {
            self.let_the_episode_go();
            return;
        }

        if self.podcasts.focus == 3 {
            let looked_id = self.podcasts.queue_cursor.clone();
            let later = taken(SHIFT, Key::J) as i32 - taken(SHIFT, Key::K) as i32;
            let wider = taken(SHIFT, Key::ArrowDown) as i32 - taken(SHIFT, Key::ArrowUp) as i32;
            if later != 0 {
                if self.podcasts.picked.len() > 1 {
                    let ids: Vec<String> = self.podcasts.picked.iter().map(|(e, _)| e.id.clone()).collect();
                    self.carry_queued_episodes(&ids, later);
                } else if let Some(id) = &looked_id {
                    self.carry_queued_episode(id, later);
                    self.podcasts.follow.replace(Some(id.clone()));
                }
            }
            if wider != 0 {
                self.podcast_pick_by(wider);
            }
            if pressed(SHIFT, Key::D) {
                let now = ctx.input(|i| i.time);
                match self.clear_asked_at {
                    Some(then) if now - then < QUIT_WINDOW_SECS => {
                        self.clear_asked_at = None;
                        self.clear_episode_queue();
                    }
                    _ => {
                        self.clear_asked_at = Some(now);
                        self.set_status(tr!("noch einmal shift + d zum leeren"));
                    }
                }
            }
            if pressed(NONE, Key::Backspace) || pressed(NONE, Key::Delete) || pressed(NONE, Key::D) || pressed(Modifiers::COMMAND, Key::Backspace) {
                if self.podcasts.picked.len() > 1 {
                    self.take_picked_out_of_episode_queue();
                } else if let Some(id) = looked_id {
                    self.take_out_of_episode_queue(&id);
                }
            }
        }

        let wider = taken(SHIFT, Key::ArrowDown) + taken(SHIFT, Key::J);
        let narrower = taken(SHIFT, Key::ArrowUp) + taken(SHIFT, Key::K);
        if wider != narrower {
            self.podcast_pick_by(wider as i32 - narrower as i32);
        }
        if pressed(SHIFT, Key::G) {
            self.g_pressed_at = None;
            self.podcast_step(i32::MAX / 2);
        } else if pressed(NONE, Key::G) {
            let now = ctx.input(|i| i.time);
            match self.g_pressed_at.take() {
                Some(then) if now - then < GG_WINDOW_SECS => self.podcast_step(i32::MIN / 2),
                _ => self.g_pressed_at = Some(now),
            }
        }
        let down = taken(NONE, Key::ArrowDown) + taken(NONE, Key::J);
        let up = taken(NONE, Key::ArrowUp) + taken(NONE, Key::K);
        if down != up {
            self.podcast_step(down as i32 - up as i32);
        }
        let right = taken(NONE, Key::ArrowRight) + taken(NONE, Key::L);
        let left = taken(NONE, Key::ArrowLeft) + taken(NONE, Key::H);
        if right != left {
            let by = right as i32 - left as i32;
            self.podcast_focus_by(by, false);
        }
        let tabs = super::keys::tabbed(ctx);
        if tabs != 0 {
            self.podcast_focus_by(tabs, true);
        }

        if self.podcasts.focus == 3 && pressed(Modifiers::COMMAND, Key::A) {
            self.podcasts.picked = self.podcast_queue_rows();
        }
        if pressed(Modifiers::COMMAND, Key::A) {
            if self.podcasts.focus == 0 {
                self.podcasts.focus = 1;
            }
            let list = self.podcasts.listed(self.config.ui.podcast_show_archived);
            self.podcasts.picked = list.into_iter().map(|(e, s)| (e.into_owned(), s.into_owned())).collect();
            if self.podcasts.episode.is_none() {
                if let Some((episode, show)) = self.podcasts.picked.first().cloned() {
                    self.choose_episode(episode, show);
                }
            }
        }

        let looked = self.podcast_cursor_row();
        let several = self.podcasts.picked.len() > 1;
        if pressed(NONE, Key::Enter) {
            match (self.podcasts.focus, looked.clone()) {
                (0, _) => {
                    if let Some(show) = self.podcast_beside() {
                        self.choose_podcast(Some(show));
                    }
                    self.podcast_focus_to(1);
                }
                (3, Some((episode, _))) if self.playing_this_episode(&episode.id) => {}
                (3, Some((episode, show))) => self.play_queued_episode(episode, show),
                (_, Some((episode, show))) => self.fetch_and_play(episode, show, None),
                _ => {}
            }
        }
        if self.podcasts.focus == 0 {
            return;
        }
        if pressed(NONE, Key::A) || pressed(SHIFT, Key::A) {
            if several {
                self.queue_picked();
            } else if let Some((episode, show)) = &looked {
                self.queue_episode(episode, show);
            }
        }
        if pressed(NONE, Key::Backspace) || pressed(NONE, Key::Delete) || pressed(NONE, Key::D) || pressed(Modifiers::COMMAND, Key::Backspace) {
            if several {
                self.archive_picked();
            } else if let Some((episode, _)) = &looked {
                self.archive_episode(episode);
            }
        }
    }
}
