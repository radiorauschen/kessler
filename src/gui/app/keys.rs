//! The keyboard, and the forms that take it over.

use crate::gui::*;

impl GuiApp {
    /// Keyboard handling.
    ///
    /// Every key goes through `consume_key`, which both reads it *and* takes
    /// it out of the event queue. That matters for the arrow keys: egui's own
    /// scroll areas and focus navigation act on them too, so merely reading
    /// them left the arrows doing something subtly different from j/k/h/l.
    /// Consuming makes the two sets identical.
    pub(in crate::gui) fn handle_keys(&mut self, ctx: &egui::Context) -> Result<()> {
        use egui::{Key, Modifiers};

        let taken = |ctx: &egui::Context, m: Modifiers, k: Key| -> usize {
            ctx.input_mut(|i| i.count_and_consume_key(m, k))
        };
        let pressed = |ctx: &egui::Context, m: Modifiers, k: Key| -> bool {
            ctx.input_mut(|i| i.consume_key(m, k))
        };

        const NONE: Modifiers = Modifiers::NONE;
        const SHIFT: Modifiers = Modifiers::SHIFT;

        if self.config.ui.keymap == "emacs" {
            emacs_keys(ctx);
        }

        if self.reeling() {
            if pressed(ctx, NONE, Key::Escape)
                || pressed(ctx, Modifiers::ALT | SHIFT, Key::G)
                || pressed(ctx, Modifiers::ALT | SHIFT, Key::M)
            {
                self.toggle_reel(app::Film::Gif);
            }
            return Ok(());
        }

        if self.row_menu.is_some() {
            let down = taken(ctx, NONE, Key::ArrowDown) + taken(ctx, NONE, Key::J);
            let up = taken(ctx, NONE, Key::ArrowUp) + taken(ctx, NONE, Key::K);
            self.row_menu_step += down as i32 - up as i32 + tabbed(ctx);
            let right = taken(ctx, NONE, Key::ArrowRight) + taken(ctx, NONE, Key::L);
            let left = taken(ctx, NONE, Key::ArrowLeft) + taken(ctx, NONE, Key::H);
            self.row_menu_side += right as i32 - left as i32;
            if pressed(ctx, NONE, Key::Enter) {
                self.row_menu_enter = true;
            }
            if pressed(ctx, NONE, Key::Escape) || pressed(ctx, NONE, Key::V) || pressed(ctx, NONE, Key::Menu) || pressed(ctx, SHIFT, Key::F10) {
                self.row_menu = None;
            }
            return Ok(());
        }
        self.row_menu_focus = None;
        self.row_menu_step = 0;
        self.row_menu_enter = false;
        self.row_menu_side = 0;

        if self.naming_device.is_some() && !(self.device_open && self.attached.is_some()) {
            self.naming_device = None;
        }
        if self.naming_device.is_some() && !self.menu_open {
            self.handle_naming_keys(ctx);
            return Ok(());
        }
        if self.naming_station.is_some() && !self.showing_radio() {
            self.naming_station = None;
        }
        if self.naming_station.is_some() && !self.menu_open {
            self.handle_station_naming_keys(ctx);
            return Ok(());
        }
        if self.menu_open {
            if self.lastfm_keys.is_some() {
                self.handle_lastfm_keys(ctx);
                return Ok(());
            }
            if self.path_form.is_some() {
                self.handle_path_keys(ctx);
                return Ok(());
            }
            if self.seed_entry.is_some() || self.seed_hex.is_some() {
                self.handle_seed_keys(ctx);
                return Ok(());
            }
            if pressed(ctx, NONE, Key::Escape) {
                if !crate::gui::menu::leave_page(self, ctx) {
                    self.menu_open = false;
                }
                return Ok(());
            }
            if pressed(ctx, NONE, Key::M) {
                self.menu_open = false;
                return Ok(());
            }
            use crate::gui::menu::{leave_page, step_tab, with_menu_keys, Press};
            if pressed(ctx, SHIFT, Key::H) || pressed(ctx, SHIFT, Key::ArrowLeft) || pressed(ctx, NONE, Key::OpenBracket) {
                step_tab(self, -1);
            }
            if pressed(ctx, SHIFT, Key::L) || pressed(ctx, SHIFT, Key::ArrowRight) || pressed(ctx, NONE, Key::CloseBracket) {
                step_tab(self, 1);
            }
            let digits = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
            for (n, key) in digits.into_iter().enumerate() {
                if pressed(ctx, NONE, key) {
                    if let Some(&t) = crate::gui::menu::tabs_shown().get(n) {
                        self.menu_tab = t;
                    }
                }
            }
            let down = (taken(ctx, NONE, Key::J) + taken(ctx, NONE, Key::ArrowDown)) as isize;
            let up = (taken(ctx, NONE, Key::K) + taken(ctx, NONE, Key::ArrowUp)) as isize;
            let (h, l) = (taken(ctx, NONE, Key::H) as isize, taken(ctx, NONE, Key::L) as isize);
            let (arrow_left, arrow_right) =
                (taken(ctx, NONE, Key::ArrowLeft) as isize, taken(ctx, NONE, Key::ArrowRight) as isize);
            let mut by = down - up + tabbed(ctx) as isize + 10 * taken(ctx, NONE, Key::PageDown) as isize - 10 * taken(ctx, NONE, Key::PageUp) as isize;
            if pressed(ctx, NONE, Key::Home) {
                by = isize::MIN / 2;
            }
            if pressed(ctx, NONE, Key::End) {
                by = isize::MAX / 2;
            }
            let act = pressed(ctx, NONE, Key::Enter) || pressed(ctx, NONE, Key::Space);
            if by == 0 && h == 0 && l == 0 && arrow_left == 0 && arrow_right == 0 && !act {
                return Ok(());
            }
            let mut tab_by = 0;
            let mut back = false;
            let paged = self.menu_page.is_some();
            with_menu_keys(ctx, |keys| {
                let last = keys.count.saturating_sub(1) as isize;
                let (left, right) = if keys.tabbed {
                    (h + arrow_left, l + arrow_right)
                } else {
                    tab_by = arrow_right - arrow_left;
                    (h, l)
                };
                if keys.tabbed && keys.on_tabs {
                    tab_by = down - up;
                    if right > 0 || act {
                        keys.on_tabs = false;
                        keys.cursor = Some(0);
                        keys.follow = true;
                    }
                } else if let Some(at) = keys.cursor {
                    if keys.on_slider && (left > 0 || right > 0) {
                        keys.press = if left > 0 { Press::Less } else { Press::More };
                    } else if paged && left > 0 {
                        back = true;
                    } else if keys.tabbed && left > 0 {
                        keys.on_tabs = true;
                        keys.cursor = None;
                    } else if by != 0 {
                        keys.cursor = Some((at as isize).saturating_add(by).clamp(0, last.max(0)) as usize);
                        keys.follow = true;
                    } else if right > 0 || act {
                        keys.press = Press::Act;
                    }
                } else if paged && left > 0 {
                    back = true;
                } else if keys.tabbed && left > 0 {
                    keys.on_tabs = true;
                } else if by != 0 {
                    let from = if by > 0 { -1 } else { last + 1 };
                    keys.cursor = Some(from.saturating_add(by).clamp(0, last.max(0)) as usize);
                    keys.follow = true;
                } else if left > 0 || right > 0 || act {
                    keys.cursor = Some(0);
                    keys.follow = true;
                }
            });
            if back {
                leave_page(self, ctx);
            }
            if tab_by != 0 {
                step_tab(self, tab_by);
            }
            ctx.request_repaint();
            return Ok(());
        }

        let typed_question = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Text(t) if t == "?"))
        });
        if self.keys_sheet_open {
            if pressed(ctx, NONE, Key::Escape) {
                if self.keys_query.is_empty() {
                    self.keys_sheet_open = false;
                } else {
                    self.keys_query.clear();
                }
                return Ok(());
            }
            if typed_question && self.keys_query.is_empty() {
                self.keys_sheet_open = false;
                return Ok(());
            }
            for _ in 0..ctx.input_mut(|i| i.count_and_consume_key(NONE, Key::Backspace)) {
                self.keys_query.pop();
            }
            let typed = crate::gui::typed(ctx, false);
            if !typed.is_empty() {
                self.keys_query.push_str(&typed);
                ctx.request_repaint();
            }
            const STEP: f32 = 3.0 * 21.0;
            let down = taken(ctx, NONE, Key::ArrowDown);
            let up = taken(ctx, NONE, Key::ArrowUp);
            if down != up {
                self.keys_sheet_scroll += (down as f32 - up as f32) * STEP;
                ctx.request_repaint();
            }
            return Ok(());
        }

        if self.data_sheet.is_some() {
            if pressed(ctx, NONE, Key::Escape) {
                if self.data_query.is_empty() {
                    self.data_sheet = None;
                    self.menu_open = true;
                } else {
                    self.data_query.clear();
                }
                return Ok(());
            }
            for _ in 0..ctx.input_mut(|i| i.count_and_consume_key(NONE, Key::Backspace)) {
                self.data_query.pop();
            }
            let typed = crate::gui::typed(ctx, false);
            if !typed.is_empty() {
                self.data_query.push_str(&typed);
                ctx.request_repaint();
            }
            const STEP: f32 = 3.0 * 21.0;
            let down = taken(ctx, NONE, Key::ArrowDown);
            let up = taken(ctx, NONE, Key::ArrowUp);
            if down != up {
                self.data_sheet_scroll += (down as f32 - up as f32) * STEP;
                ctx.request_repaint();
            }
            return Ok(());
        }

        if self.editor.is_some() {
            return self.handle_edit_keys(ctx);
        }
        if self.artist_form.is_some() {
            self.handle_artist_form_keys(ctx);
            return Ok(());
        }

        if self.prompt.is_some() {
            return self.handle_prompt_keys(ctx);
        }

        if self.details.is_some() && pressed(ctx, NONE, Key::Escape) {
            self.close_details();
            return Ok(());
        }

        if self.transferring() && !self.copying() && pressed(ctx, NONE, Key::Escape) {
            self.close_transfer();
            return Ok(());
        }

        if self.cover_pick.is_some() {
            if pressed(ctx, NONE, Key::Escape) {
                self.cover_pick = None;
                return Ok(());
            }
            let across = self.cover_pick.as_ref().map(|p| p.across).unwrap_or(3) as i32;
            let right = taken(ctx, NONE, Key::ArrowRight) + taken(ctx, NONE, Key::L);
            let left = taken(ctx, NONE, Key::ArrowLeft) + taken(ctx, NONE, Key::H);
            let down = taken(ctx, NONE, Key::ArrowDown) + taken(ctx, NONE, Key::J);
            let up = taken(ctx, NONE, Key::ArrowUp) + taken(ctx, NONE, Key::K);
            let step = right as i32 - left as i32 + (down as i32 - up as i32) * across;
            let take = pressed(ctx, NONE, Key::Enter);
            if let Some(picker) = self.cover_pick.as_mut() {
                if step != 0 {
                    picker.step(step);
                }
                if take {
                    picker.take_focused();
                }
            }
            return Ok(());
        }

        if self.filter.is_some() && self.filter_typing {
            return self.handle_filter_keys(ctx);
        }

        let typed_slash = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Text(t) if t == "/"))
        });
        if typed_slash || pressed(ctx, Modifiers::COMMAND, Key::F) {
            self.open_filter();
            return Ok(());
        }
        if typed_question {
            self.keys_sheet_open = true;
            self.keys_query.clear();
            return Ok(());
        }

        let snake = self.config.ui.field_spectrum
            && library::FieldPicture::from_name(&self.config.ui.field_picture) == library::FieldPicture::Snake;
        if snake && ctx.input(|i| i.key_down(Key::X)) {
            pressed(ctx, NONE, Key::X);
            for (key, way) in [(Key::ArrowUp, (0, -1)), (Key::ArrowDown, (0, 1)), (Key::ArrowLeft, (-1, 0)), (Key::ArrowRight, (1, 0))] {
                if pressed(ctx, NONE, key) {
                    self.field_art.steer(way);
                }
            }
            return Ok(());
        }
        self.field_art.let_go();

        if self.handle_side_choice_keys(ctx) {
            return Ok(());
        }

        let page = self.handle_page_keys(ctx)?;

        if page.is_none() {
            self.handle_nav_keys(ctx)?;
        }

        if self.showing_podcasts() && page.is_none_or(|page| page == super::EPISODE_PAGE) {
            self.handle_podcast_keys(ctx);
        }
        if self.showing_radio() {
            if page.is_none() {
                self.handle_radio_keys(ctx);
            }
            self.focus = Column::Artists;
        }
        let music = !self.showing_radio() && !self.showing_podcasts() && page.is_none();

        if pressed(ctx, NONE, Key::V) || pressed(ctx, NONE, Key::Menu) || pressed(ctx, SHIFT, Key::F10) {
            self.open_row_menu_by_key(ctx);
            return Ok(());
        }

        for _ in 0..taken(ctx, SHIFT, Key::S) {
            self.turn_order_here(page.is_some())?;
        }
        if pressed(ctx, SHIFT, Key::P) {
            self.go_to_playing();
            return Ok(());
        }

        if pressed(ctx, NONE, Key::Escape) {
            if !(self.showing_radio() && self.step_back_in_radio()) {
                self.let_go();
            }
        }
        let marked = !self.unmarked;

        let forward = taken(ctx, SHIFT, Key::ArrowRight) + taken(ctx, SHIFT, Key::L);
        let backward = taken(ctx, SHIFT, Key::ArrowLeft) + taken(ctx, SHIFT, Key::H);
        if forward > 0 || backward > 0 {
            let delta = (forward as f64 - backward as f64) * SEEK_STEP_SECS;
            if !self.player.seek_to(
                self.player.position().as_secs_f64() + delta,
            ) {
                self.set_status(tr!("dieses format lässt sich nicht spulen"));
            }
        }

        let minutes = ctx.input(|i| {
            i.events.iter().fold(0i32, |n, e| match e {
                egui::Event::Text(t) if t == "." => n + 1,
                egui::Event::Text(t) if t == "," => n - 1,
                _ => n,
            })
        });
        if minutes != 0 {
            let to = self.player.position().as_secs_f64() + minutes as f64 * SEEK_MINUTE_SECS;
            if !self.player.seek_to(to) {
                self.set_status(tr!("dieses format lässt sich nicht spulen"));
            }
        }

        let arrow_down = taken(ctx, SHIFT, Key::ArrowDown);
        let arrow_up = taken(ctx, SHIFT, Key::ArrowUp);
        let j = taken(ctx, SHIFT, Key::J);
        let k = taken(ctx, SHIFT, Key::K);
        let (wider, narrower) = (arrow_down + j, arrow_up + k);
        if music && self.focus == Column::Queue {
            if self.editing.is_some() {
                if marked && (wider > 0 || narrower > 0) {
                    self.carry_queued(wider as i32 - narrower as i32)?;
                }
            } else {
                if arrow_down > 0 || arrow_up > 0 {
                    let len = self.player.queued().len() as i32;
                    if len > 0 {
                        let mut picks = self.queue_picks();
                        if picks.is_empty() {
                            picks.push(self.queue_index);
                        }
                        let (lo, hi) = (picks[0] as i32, picks[picks.len() - 1] as i32);
                        let step = arrow_down as i32 - arrow_up as i32;
                        let moving_end = if self.queue_index as i32 == lo { hi } else { lo };
                        let to = (moving_end + step).clamp(0, len - 1) as usize;
                        self.pick_queued(to, true, false);
                        self.scroll_to = Some(Column::Queue);
                    }
                }
                if marked && (j > 0 || k > 0) {
                    self.carry_queued(j as i32 - k as i32)?;
                }
            }
        }
        if music && (wider > 0 || narrower > 0) && self.focus == Column::Tracks && !self.tracks.is_empty()
        {
            let step = wider as i32 - narrower as i32;
            let to = (self.track_index as i32 + step).clamp(0, self.tracks.len() as i32 - 1);
            self.extend_track_selection(to as usize);
            self.scroll_to = Some(Column::Tracks);
        }

        if pressed(ctx, Modifiers::ALT | SHIFT, Key::M) {
            self.toggle_reel(app::Film::Mp4);
        }
        if pressed(ctx, Modifiers::ALT | SHIFT, Key::G) {
            self.toggle_reel(app::Film::Gif);
        } else if pressed(ctx, SHIFT, Key::G) {
            self.g_pressed_at = None;
            self.move_selection(i32::MAX / 2)?;
        } else if pressed(ctx, NONE, Key::G) {
            let now = ctx.input(|i| i.time);
            match self.g_pressed_at.take() {
                Some(then) if now - then < GG_WINDOW_SECS => {
                    self.move_selection(i32::MIN / 2)?;
                }
                _ => self.g_pressed_at = Some(now),
            }
        }
        if pressed(ctx, NONE, Key::Home) {
            self.move_selection(i32::MIN / 2)?;
        }
        if pressed(ctx, NONE, Key::End) {
            self.move_selection(i32::MAX / 2)?;
        }
        let page = PAGE_ROWS * (taken(ctx, NONE, Key::PageDown) as i32 - taken(ctx, NONE, Key::PageUp) as i32);
        if page != 0 {
            self.move_selection(page)?;
        }
        let down = taken(ctx, NONE, Key::J) + taken(ctx, NONE, Key::ArrowDown);
        let up = taken(ctx, NONE, Key::K) + taken(ctx, NONE, Key::ArrowUp);
        let right = taken(ctx, NONE, Key::L) + taken(ctx, NONE, Key::ArrowRight);
        let left = taken(ctx, NONE, Key::H) + taken(ctx, NONE, Key::ArrowLeft);

        if down > 0 || up > 0 {
            if self.focus == Column::Queue {
                self.queue_picked.clear();
            }
            self.move_selection(down as i32 - up as i32)?;
        }
        if music && left > 0 {
            self.step_left()?;
        }
        if music && right > 0 {
            self.step_right()?;
        }
        let tabs = tabbed(ctx);
        if music && tabs != 0 {
            self.tab_on(tabs < 0)?;
        }

        if marked && pressed(ctx, NONE, Key::Enter) {
            if self.focus == Column::Queue {
                let at = self.queue_index;
                if self.editing.is_some() {
                    self.play_from_list(at)?;
                } else if at < self.player.queued().len() {
                    self.play_queued(at)?;
                }
            } else {
                self.play_selected()?;
            }
        }
        if pressed(ctx, NONE, Key::Space) {
            self.toggle_pause();
        }
        if pressed(ctx, NONE, Key::N) {
            self.skip(true)?;
        }
        if pressed(ctx, NONE, Key::P) {
            self.skip(false)?;
        }
        let now = ctx.input(|i| i.time);
        if pressed(ctx, NONE, Key::C) {
            self.c_pressed_at = Some(now);
            self.set_status(tr!("ausschalten: 1 musik · 2 radio · 3 podcasts"));
        }
        let digit = [Key::Num1, Key::Num2, Key::Num3].into_iter().position(|k| pressed(ctx, NONE, k)).map(|n| n as u8 + 1);
        if let Some(n) = digit {
            let held = ctx.input(|i| i.key_down(Key::C));
            let closing = self.c_pressed_at.take().is_some_and(|then| now - then < GG_WINDOW_SECS) || held;
            if closing && !self.view_on(n) {
                self.set_status(already_off(n));
            } else if closing {
                self.switch_view(n, false);
            } else {
                if !self.view_on(n) {
                    self.switch_view(n, true);
                }
                self.open_view(n);
            }
        }
        if pressed(ctx, NONE, Key::Num4) && self.attached.is_some() {
            self.read_from(false, true);
        }
        if pressed(ctx, NONE, Key::Num0) {
            crate::gui::library::ease_columns_from_now(ctx);
            self.config.ui.even_columns_again();
            self.save_config();
            self.set_status(tr!("alle spalten gleich breit"));
        }
        let bigger = taken(ctx, Modifiers::COMMAND, Key::Plus) + taken(ctx, Modifiers::COMMAND, Key::Equals);
        let smaller = taken(ctx, Modifiers::COMMAND, Key::Minus);
        if bigger != smaller {
            self.zoom_by(ctx, bigger as i32 - smaller as i32);
        }
        if pressed(ctx, Modifiers::COMMAND, Key::Num0) {
            self.zoom_by(ctx, 0);
        }
        for _ in 0..taken(ctx, NONE, Key::Plus) + taken(ctx, NONE, Key::Equals) {
            self.player.volume_up();
        }
        for _ in 0..taken(ctx, NONE, Key::Minus) {
            self.player.volume_down();
        }
        if pressed(ctx, NONE, Key::S) {
            self.player.toggle_shuffle();
        }
        if pressed(ctx, NONE, Key::R) {
            self.player.toggle_repeat();
        }

        if pressed(ctx, NONE, Key::M) {
            self.menu_open = true;
        }
        if self.showing_podcasts() && pressed(ctx, NONE, Key::W) {
            self.toggle_episode_queue();
        } else if !self.showing_radio() && !self.showing_ipod() && pressed(ctx, NONE, Key::W) {
            self.toggle_queue();
        }
        if pressed(ctx, Modifiers::ALT | SHIFT, Key::F) {
            self.next_scheme(ctx, true);
        } else if pressed(ctx, SHIFT, Key::F) {
            self.next_scheme(ctx, false);
        } else if pressed(ctx, NONE, Key::F)
            || pressed(ctx, NONE, Key::F11)
            || pressed(ctx, Modifiers::COMMAND | Modifiers::CTRL, Key::F)
        {
            self.toggle_fullscreen(ctx);
        }
        if pressed(ctx, SHIFT, Key::T) {
            self.toggle_light_dark(ctx);
        } else if pressed(ctx, NONE, Key::T) {
            self.toggle_log();
        }
        if self.showing_podcasts() && pressed(ctx, NONE, Key::I) {
            self.podcast_info();
        } else if pressed(ctx, NONE, Key::I) {
            self.toggle_artist();
        }
        if pressed(ctx, NONE, Key::O) {
            self.toggle_gaps();
        }
        if pressed(ctx, NONE, Key::B) {
            let now = ctx.input(|i| i.time);
            self.saver.show_now(now);
        }
        if pressed(ctx, NONE, Key::Y) {
            self.toggle_lyrics();
        }
        if pressed(ctx, NONE, Key::Z) {
            self.toggle_eq();
        }
        if self.showing_radio() {
            if pressed(ctx, NONE, Key::U) {
                self.toggle_radio_songs();
            }
        } else if self.showing_podcasts() {
        } else if pressed(ctx, SHIFT, Key::U) {
            self.go_to_lists()?;
        } else if pressed(ctx, NONE, Key::U) {
            self.toggle_lists()?;
        }
        if !music {
        } else if pressed(ctx, Modifiers::COMMAND, Key::A) {
            match self.focus {
                Column::Tracks | Column::Albums | Column::Genres => self.select_all_tracks(),
                Column::Queue if self.editing.is_none() => self.pick_all_queued(),
                _ => {}
            }
        } else if marked && pressed(ctx, SHIFT, Key::A) {
            self.enqueue_selection(true)?;
        } else if marked && pressed(ctx, NONE, Key::A) {
            self.enqueue_selection(false)?;
        }
        if music && self.focus == Column::Queue && self.editing.is_none() && pressed(ctx, SHIFT, Key::D) {
            let now = ctx.input(|i| i.time);
            match self.clear_asked_at {
                Some(then) if now - then < QUIT_WINDOW_SECS => {
                    self.clear_asked_at = None;
                    self.clear_queue();
                }
                _ => {
                    self.clear_asked_at = Some(now);
                    self.set_status(tr!("noch einmal shift + d zum leeren"));
                }
            }
        }
        if music
            && self.focus == Column::Lists
            && self.lists_index < self.lists.len()
            && (pressed(ctx, NONE, Key::Backspace)
                || pressed(ctx, NONE, Key::Delete)
                || pressed(ctx, NONE, Key::D))
        {
            self.ask_to_delete_list(self.lists_index);
        }
        if music
            && marked
            && self.focus == Column::Queue
            && (pressed(ctx, NONE, Key::Backspace)
                || pressed(ctx, Modifiers::COMMAND, Key::Backspace)
                || pressed(ctx, NONE, Key::Delete)
                || pressed(ctx, NONE, Key::D))
        {
            match self.editing {
                Some(_) => self.drop_from_list(self.queue_index)?,
                None => self.drop_queued(),
            }
        }
        if music && marked && (pressed(ctx, Modifiers::COMMAND, Key::I) || pressed(ctx, NONE, Key::E)) {
            self.open_tag_editor();
        }
        if pressed(ctx, NONE, Key::Q) {
            let now = ctx.input(|i| i.time);
            match self.quit_asked_at {
                Some(then) if now - then < QUIT_WINDOW_SECS => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {
                    self.quit_asked_at = Some(now);
                    self.set_status(tr!("noch einmal q zum beenden"));
                }
            }
        }

        Ok(())
    }

    /// Keys while a list is being named, renamed or thrown away.
    ///
    /// Enter answers, escape puts it away, and everything printable goes into
    /// the name. The arrows move the caret rather than the columns behind:
    /// while a panel is open the columns are not what the keyboard is for.
    pub(in crate::gui) fn handle_prompt_keys(&mut self, ctx: &egui::Context) -> Result<()> {
        use egui::{Key, Modifiers};

        const NONE: Modifiers = Modifiers::NONE;
        let taken =
            |m: Modifiers, k: Key| -> usize { ctx.input_mut(|i| i.count_and_consume_key(m, k)) };
        let pressed =
            |m: Modifiers, k: Key| -> bool { ctx.input_mut(|i| i.consume_key(m, k)) };

        if pressed(NONE, Key::Escape) {
            self.cancel_prompt();
            return Ok(());
        }
        if pressed(NONE, Key::Enter) {
            return self.answer_prompt();
        }

        let cleared = pressed(Modifiers::COMMAND, Key::Backspace);
        let mark = pressed(Modifiers::COMMAND, Key::A) || pressed(Modifiers::CTRL, Key::A);
        let (copy, cut) = copy_or_cut(ctx);
        let word_backs = taken(Modifiers::ALT, Key::Backspace);
        let word_aheads = taken(Modifiers::ALT, Key::Delete);
        let backspaces = taken(NONE, Key::Backspace);
        let deletes = taken(NONE, Key::Delete);
        let lefts = taken(NONE, Key::ArrowLeft);
        let rights = taken(NONE, Key::ArrowRight);
        let home = taken(NONE, Key::Home) + taken(NONE, Key::ArrowUp);
        let end = taken(NONE, Key::End) + taken(NONE, Key::ArrowDown);

        let typed: String = typed(ctx, false);

        let Some(prompt) = self.prompt.as_mut() else {
            return Ok(());
        };
        if !prompt.typing() {
            return Ok(());
        }
        if cleared {
            prompt.entry.clear();
        }
        if mark {
            prompt.entry.mark_all();
        }
        if (copy || cut) && prompt.entry.is_marked() {
            ctx.copy_text(prompt.entry.text().to_string());
            if cut {
                prompt.entry.clear();
            }
        }
        for _ in 0..word_backs {
            prompt.entry.backspace_word();
        }
        for _ in 0..word_aheads {
            prompt.entry.delete_word();
        }
        for _ in 0..backspaces {
            prompt.entry.backspace();
        }
        for _ in 0..deletes {
            prompt.entry.delete();
        }
        for _ in 0..lefts {
            prompt.entry.left();
        }
        for _ in 0..rights {
            prompt.entry.right();
        }
        if home > 0 {
            prompt.entry.home();
        }
        if end > 0 {
            prompt.entry.end();
        }
        if !typed.is_empty() {
            prompt.entry.insert(&typed);
        }
        Ok(())
    }

    /// Keys while the tag editor has the keyboard.
    ///
    /// It has all of them. Playback keeps running but cannot be driven from
    /// here — `s` is a letter in a title, and a form where some letters do
    /// something else is a form nobody trusts.
    pub(in crate::gui) fn handle_edit_keys(&mut self, ctx: &egui::Context) -> Result<()> {
        use egui::{Key, Modifiers};

        const NONE: Modifiers = Modifiers::NONE;

        let taken =
            |m: Modifiers, k: Key| -> usize { ctx.input_mut(|i| i.count_and_consume_key(m, k)) };
        let pressed =
            |m: Modifiers, k: Key| -> bool { ctx.input_mut(|i| i.consume_key(m, k)) };

        if pressed(NONE, Key::Escape) {
            self.cancel_tag_editor();
            return Ok(());
        }
        if pressed(NONE, Key::Enter) || pressed(Modifiers::COMMAND, Key::Enter) {
            return self.save_tags();
        }

        let cleared = pressed(Modifiers::COMMAND, Key::Backspace);
        let mark = pressed(Modifiers::COMMAND, Key::A) || pressed(Modifiers::CTRL, Key::A);
        let (copy, cut) = copy_or_cut(ctx);

        let Some(editor) = self.editor.as_mut() else {
            return Ok(());
        };

        if cleared {
            editor.clear();
        }
        if mark {
            editor.mark_all();
        }
        if copy || cut {
            if let Some(marked) = editor.marked() {
                ctx.copy_text(marked.to_string());
                if cut {
                    editor.clear();
                }
            }
        }

        let tabs = tabbed(ctx);
        for _ in 0..taken(NONE, Key::ArrowDown) + tabs.max(0) as usize {
            editor.step(1);
        }
        for _ in 0..taken(NONE, Key::ArrowUp) + (-tabs).max(0) as usize {
            editor.step(-1);
        }
        for _ in 0..taken(NONE, Key::ArrowLeft) {
            editor.left();
        }
        for _ in 0..taken(NONE, Key::ArrowRight) {
            editor.right();
        }
        if pressed(NONE, Key::Home) {
            editor.home();
        }
        if pressed(NONE, Key::End) {
            editor.end();
        }
        for _ in 0..taken(Modifiers::ALT, Key::Backspace) {
            editor.backspace_word();
        }
        for _ in 0..taken(Modifiers::ALT, Key::Delete) {
            editor.delete_word();
        }
        for _ in 0..taken(NONE, Key::Backspace) {
            editor.backspace();
        }
        for _ in 0..taken(NONE, Key::Delete) {
            editor.delete();
        }

        let typed = typed(ctx, false);
        if !typed.is_empty() {
            editor.typed(&typed);
        }
        Ok(())
    }

    /// Keys while the artist's form is open: the tag editor's, and
    /// shift-enter for a new line in the note.
    pub(in crate::gui) fn handle_artist_form_keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        const NONE: Modifiers = Modifiers::NONE;
        const SHIFT: Modifiers = Modifiers::SHIFT;
        let taken =
            |m: Modifiers, k: Key| -> usize { ctx.input_mut(|i| i.count_and_consume_key(m, k)) };
        let pressed =
            |m: Modifiers, k: Key| -> bool { ctx.input_mut(|i| i.consume_key(m, k)) };

        if pressed(NONE, Key::Escape) {
            self.artist_form = None;
            return;
        }
        let newline = pressed(SHIFT, Key::Enter);
        if !newline && (pressed(NONE, Key::Enter) || pressed(Modifiers::COMMAND, Key::Enter)) {
            self.save_artist_form();
            return;
        }
        let cleared = pressed(Modifiers::COMMAND, Key::Backspace);
        let mark = pressed(Modifiers::COMMAND, Key::A) || pressed(Modifiers::CTRL, Key::A);
        let (copy, cut) = copy_or_cut(ctx);
        let Some(form) = self.artist_form.as_mut() else {
            return;
        };
        if newline && form.focus == artist::NOTE {
            form.entry().insert("\n");
        }
        if cleared {
            form.entry().clear();
        }
        if mark {
            form.entry().mark_all();
        }
        if (copy || cut) && form.entry().is_marked() {
            ctx.copy_text(form.entry().text().to_string());
            if cut {
                form.entry().clear();
            }
        }
        let tabs = tabbed(ctx);
        for _ in 0..taken(NONE, Key::ArrowDown) + tabs.max(0) as usize {
            form.step(1);
        }
        for _ in 0..taken(NONE, Key::ArrowUp) + (-tabs).max(0) as usize {
            form.step(-1);
        }
        for _ in 0..taken(NONE, Key::ArrowLeft) {
            form.entry().left();
        }
        for _ in 0..taken(NONE, Key::ArrowRight) {
            form.entry().right();
        }
        if pressed(NONE, Key::Home) {
            form.entry().home();
        }
        if pressed(NONE, Key::End) {
            form.entry().end();
        }
        for _ in 0..taken(Modifiers::ALT, Key::Backspace) {
            form.entry().backspace_word();
        }
        for _ in 0..taken(Modifiers::ALT, Key::Delete) {
            form.entry().delete_word();
        }
        for _ in 0..taken(NONE, Key::Backspace) {
            form.entry().backspace();
        }
        for _ in 0..taken(NONE, Key::Delete) {
            form.entry().delete();
        }
        let typed = typed(ctx, form.focus == artist::NOTE);
        if !typed.is_empty() {
            form.entries[form.focus].insert(&typed);
        }
    }

    /// Keys while the filter line has the keyboard.
    ///
    /// Letters type. That means j/k/h/l cannot navigate here, so the arrows do
    /// it alone — which is why the arrows had to be made to behave identically
    /// to them in the first place.
    pub(in crate::gui) fn handle_filter_keys(&mut self, ctx: &egui::Context) -> Result<()> {
        use egui::{Key, Modifiers};

        const NONE: Modifiers = Modifiers::NONE;
        const SHIFT: Modifiers = Modifiers::SHIFT;

        let taken = |m: Modifiers, k: Key| -> usize {
            ctx.input_mut(|i| i.count_and_consume_key(m, k))
        };
        let pressed =
            |m: Modifiers, k: Key| -> bool { ctx.input_mut(|i| i.consume_key(m, k)) };

        if pressed(NONE, Key::Escape) {
            return self.close_filter();
        }

        if pressed(Modifiers::COMMAND, Key::A) || pressed(Modifiers::CTRL, Key::A) {
            self.filter_marked = self.filter.as_deref().is_some_and(|q| !q.is_empty());
            return Ok(());
        }

        let forward = taken(SHIFT, Key::ArrowRight);
        let backward = taken(SHIFT, Key::ArrowLeft);
        if forward > 0 || backward > 0 {
            let delta = (forward as f64 - backward as f64) * SEEK_STEP_SECS;
            let to = self.player.position().as_secs_f64() + delta;
            if !self.player.seek_to(to) {
                self.set_status(tr!("dieses format lässt sich nicht spulen"));
            }
        }

        let down = taken(NONE, Key::ArrowDown);
        let up = taken(NONE, Key::ArrowUp);
        if down > 0 || up > 0 {
            if self.showing_podcasts() {
                self.podcasts.focus = 0;
                self.podcast_step(down as i32 - up as i32);
            } else {
                self.move_selection(down as i32 - up as i32)?;
            }
        }

        let length = self.filter.as_deref().map_or(0, |q| q.chars().count());
        let at = self.filter_caret.unwrap_or(length).min(length);
        let chars: Vec<char> = self.filter.as_deref().unwrap_or("").chars().collect();
        let word_left = |from: usize| {
            let mut i = from;
            while i > 0 && chars[i - 1] == ' ' {
                i -= 1;
            }
            while i > 0 && chars[i - 1] != ' ' {
                i -= 1;
            }
            i
        };
        let word_right = |from: usize| {
            let mut i = from;
            while i < chars.len() && chars[i] == ' ' {
                i += 1;
            }
            while i < chars.len() && chars[i] != ' ' {
                i += 1;
            }
            i
        };
        let mut caret = at;
        if pressed(Modifiers::COMMAND, Key::ArrowLeft) || pressed(NONE, Key::Home) {
            caret = 0;
        }
        if pressed(Modifiers::COMMAND, Key::ArrowRight) || pressed(NONE, Key::End) {
            caret = length;
        }
        for _ in 0..taken(Modifiers::ALT, Key::ArrowLeft) {
            caret = word_left(caret);
        }
        for _ in 0..taken(Modifiers::ALT, Key::ArrowRight) {
            caret = word_right(caret);
        }
        let (left, right) = (taken(NONE, Key::ArrowLeft), taken(NONE, Key::ArrowRight));
        caret = (caret + right).saturating_sub(left).min(length);
        if caret != at {
            self.filter_marked = false;
            self.filter_caret = Some(caret);
        }

        if pressed(NONE, Key::Enter) || pressed(NONE, Key::Tab) {
            self.filter_typing = false;
            if self.focus != Column::Tracks && !self.tracks.is_empty() {
                self.focus_column(Column::Tracks)?;
            }
            return Ok(());
        }

        let mut query = self.filter.clone().unwrap_or_default();
        let before = query.clone();
        let mut close = false;

        let marked = self.filter_marked;
        let typed: String = typed(ctx, false);
        let words_out = taken(Modifiers::ALT, Key::Backspace);
        let words_ahead = taken(Modifiers::ALT, Key::Delete);
        let to_start = pressed(Modifiers::COMMAND, Key::Backspace);
        let rubbed_out = taken(NONE, Key::Backspace);
        let rubbed_ahead = taken(NONE, Key::Delete);
        let mut chars: Vec<char> = query.chars().collect();
        let mut caret = self.filter_caret.unwrap_or(chars.len()).min(chars.len());
        let rubbing = rubbed_out + rubbed_ahead + words_out + words_ahead > 0 || to_start;
        if marked && (rubbing || !typed.is_empty()) {
            chars.clear();
            caret = 0;
            self.filter_marked = false;
        } else {
            let before = |chars: &[char], at: usize| {
                let text: String = chars.iter().collect();
                let byte = text.char_indices().nth(at).map_or(text.len(), |(b, _)| b);
                text[..crate::gui::tagedit::word_before(&text, byte)].chars().count()
            };
            let after = |chars: &[char], at: usize| {
                let text: String = chars.iter().collect();
                let byte = text.char_indices().nth(at).map_or(text.len(), |(b, _)| b);
                text[..crate::gui::tagedit::word_after(&text, byte)].chars().count()
            };
            if to_start && caret > 0 {
                chars.drain(..caret);
                caret = 0;
            }
            for _ in 0..words_out {
                if caret == 0 && chars.is_empty() {
                    close = true;
                }
                let from = before(&chars, caret);
                chars.drain(from..caret);
                caret = from;
            }
            for _ in 0..words_ahead {
                let to = after(&chars, caret);
                chars.drain(caret..to);
            }
            for _ in 0..rubbed_out {
                if caret == 0 {
                    if chars.is_empty() {
                        close = true;
                    }
                } else {
                    chars.remove(caret - 1);
                    caret -= 1;
                }
            }
            for _ in 0..rubbed_ahead {
                if caret < chars.len() {
                    chars.remove(caret);
                }
            }
        }
        for c in typed.chars() {
            chars.insert(caret, c);
            caret += 1;
        }
        if !typed.is_empty() {
            self.filter_marked = false;
        }
        query = chars.iter().collect();
        self.filter_caret = (caret < chars.len()).then_some(caret);

        if close && query.is_empty() {
            return self.close_filter();
        }
        if query != before {
            self.filter = Some(query);
            self.after_filter_changed()?;
        }
        Ok(())
    }
}

/// What the foot says when `c` and a digit ask for a view that is off
/// already.
fn already_off(n: u8) -> &'static str {
    match n {
        1 => tr!("musik ist schon aus — 1 schaltet sie ein"),
        2 => tr!("radio ist schon aus — 2 schaltet es ein"),
        _ => tr!("podcasts sind schon aus — 3 schaltet sie ein"),
    }
}

/// What the foot says about a view switched off, and how it comes back.
fn off_note(n: u8) -> &'static str {
    match n {
        1 => tr!("musik ausgeschaltet — 1 schaltet sie wieder ein"),
        2 => tr!("radio ausgeschaltet — 2 schaltet es wieder ein"),
        _ => tr!("podcasts ausgeschaltet — 3 schaltet sie wieder ein"),
    }
}

impl GuiApp {
    /// Whether the view on digit `n` is switched on: 1 the music, 2 the
    /// radio, 3 the podcasts.
    fn view_on(&self, n: u8) -> bool {
        match n {
            1 => self.config.ui.music,
            2 => self.config.ui.radio,
            _ => self.config.ui.podcasts,
        }
    }

    /// The view on digit `n` switched on or off, as under menu → allgemein,
    /// and the foot saying so.
    fn switch_view(&mut self, n: u8, on: bool) {
        match n {
            1 => self.set_music(on),
            2 => self.set_radio(on),
            _ => self.set_podcasts(on),
        }
        let said = match (n, on) {
            (1, true) => tr!("musik eingeschaltet"),
            (2, true) => tr!("radio eingeschaltet"),
            (_, true) => tr!("podcasts eingeschaltet"),
            _ => off_note(n),
        };
        self.set_status(said);
    }

    /// The view on digit `n` opened, as the switch at the top opens it.
    fn open_view(&mut self, n: u8) {
        match n {
            1 => self.read_from(false, false),
            2 => self.read_from(true, false),
            _ if !self.showing_podcasts() => self.show_podcasts(),
            _ => {}
        }
    }

    /// The right-click menu for the row the keyboard stands on, opened
    /// beside that row, its first entry stood on.
    fn open_row_menu_by_key(&mut self, ctx: &egui::Context) {
        use crate::gui::library::cursor_row;
        use crate::gui::{About, RowMenu};
        let asked: Option<(About, &'static str)> = if self.nav_row().is_some() || self.page_in_hand().is_some_and(|page| page != super::EPISODE_PAGE) {
            None
        } else if self.showing_podcasts() {
            let (list, _) = self.podcasts.episodes(self.config.ui.podcast_show_archived);
            let looked = self.podcasts.episode.as_ref().map(|(e, _)| e.id.clone());
            let at = looked.and_then(|id| list.iter().position(|(e, _)| e.id == id));
            let queued = self.podcasts.queue_cursor.as_ref().and_then(|id| self.podcast_queue_rows().iter().position(|(e, _)| e.id == *id));
            let beside = self.podcast_beside();
            let podcast = beside.as_ref().or(self.podcasts.chosen.as_ref()).and_then(|c| self.podcasts_listed().iter().position(|s| s.feed == c.feed));
            match (self.podcasts.focus, at, podcast) {
                (1 | 2, Some(at), _) => Some((About::Episode(at), "episode")),
                (3, ..) => queued.map(|at| (About::QueuedEpisode(at), "podcast-queue")),
                (0, _, Some(at)) => Some((About::Podcast(at), "podcast")),
                _ => None,
            }
        } else if self.showing_radio() {
            let cursor = self.radio.as_ref().filter(|_| self.radio_door().is_none()).map(|r| r.cursor);
            match (self.radio_heard_keys, cursor) {
                (None, Some(at)) if !self.songs_in_place() && at < self.radio_listed().len() => Some((About::Station(at), "station")),
                _ => None,
            }
        } else {
            let name = match crate::gui::ArtistRow::at(self.artist_index) {
                crate::gui::ArtistRow::Named(at) if at < self.artists.len() => Some(at),
                _ => self.name_beside(),
            };
            match self.focus {
                Column::Artists if name.is_some() => name.map(|at| (About::Artist(at), "artists")),
                Column::Albums if self.album_index >= 1 && self.album_index - 1 < self.albums.len() => Some((About::Album(self.album_index - 1), "albums")),
                Column::Tracks if !self.tracks.is_empty() => {
                    self.unmarked = false;
                    Some((About::Tracks, "tracks"))
                }
                Column::Queue if self.editing.is_some() && self.queue_index < self.editing_tracks.len() => {
                    Some((About::Listed(self.queue_index), "queue"))
                }
                Column::Queue if self.editing.is_none() && self.queue_index < self.player.queued().len() => {
                    Some((About::Queued(self.queue_index), "queue"))
                }
                Column::Lists if self.lists_index < self.lists.len() => Some((About::List(self.lists_index), "lists")),
                _ => None,
            }
        };
        let Some((about, key)) = asked else {
            self.set_status(tr!("hier gibt es kein menü"));
            return;
        };
        let at = match cursor_row(ctx, key) {
            Some(row) => egui::pos2(row.left() + (row.width() * 0.25).min(80.0), row.bottom()),
            None => ctx.content_rect().center(),
        };
        self.row_menu = Some(RowMenu { at, about });
        self.row_menu_focus = None;
        self.row_menu_step = 1;
        self.row_menu_enter = false;
    }
}

/// How many rows a page is, for `bild ab` and `bild auf` (and Emacs's
/// ctrl + v, alt + v).
pub(super) const PAGE_ROWS: i32 = 10;

/// Emacs's keys as the keys this window answers: ctrl + n p f b the arrows,
/// ctrl + v and alt + v a page down and up, alt + < and > pos1 and ende,
/// ctrl + s the slash that opens the search, ctrl + g escape. Rewritten in
/// the frame's events, before anything reads them. Ctrl is the control key on
/// a Mac too, as Emacs has it there, not the command key.
fn emacs_keys(ctx: &egui::Context) {
    use egui::{Event, Key, Modifiers};
    ctx.input_mut(|i| {
        for event in i.events.iter_mut() {
            let Event::Key { key, modifiers, pressed, repeat, physical_key } = event.clone() else { continue };
            let ctrl = modifiers.ctrl && !modifiers.alt && !modifiers.shift && !modifiers.mac_cmd;
            let alt = modifiers.alt && !modifiers.ctrl && !modifiers.mac_cmd;
            let to = match (key, ctrl, alt) {
                (Key::N, true, _) => Some(Key::ArrowDown),
                (Key::P, true, _) => Some(Key::ArrowUp),
                (Key::F, true, _) => Some(Key::ArrowRight),
                (Key::B, true, _) => Some(Key::ArrowLeft),
                (Key::V, true, _) => Some(Key::PageDown),
                (Key::V, _, true) if !modifiers.shift => Some(Key::PageUp),
                (Key::Comma, _, true) if modifiers.shift => Some(Key::Home),
                (Key::Period, _, true) if modifiers.shift => Some(Key::End),
                (Key::G, true, _) => Some(Key::Escape),
                (Key::S, true, _) => {
                    if pressed {
                        *event = Event::Text("/".into());
                    }
                    None
                }
                _ => None,
            };
            if let Some(to) = to {
                *event = Event::Key { key: to, modifiers: Modifiers::NONE, pressed, repeat, physical_key };
            }
        }
    });
}

/// How far `tab` goes: on with each press, back with shift held. The two are
/// asked for in that order everywhere, since a plain check takes the key with
/// shift held as well.
pub(super) fn tabbed(ctx: &egui::Context) -> i32 {
    use egui::{Key, Modifiers};
    ctx.input_mut(|i| {
        let back = i.count_and_consume_key(Modifiers::SHIFT, Key::Tab) as i32;
        i.count_and_consume_key(Modifiers::NONE, Key::Tab) as i32 - back
    })
}

/// The column `tab` goes to: the names, the genres while they are open
/// (`genres`), the records where they have a column of their own (`albums`),
/// the tracks, the one beside them where it is open (`fourth`), and round
/// again. `back` the other way.
pub(super) fn column_by_tab(from: Column, genres: bool, albums: bool, fourth: bool, back: bool) -> Column {
    let stops: Vec<Column> = [
        (Column::Artists, true),
        (Column::Genres, genres),
        (Column::Albums, albums),
        (Column::Tracks, true),
        (Column::Queue, fourth),
    ]
    .into_iter()
    .filter_map(|(column, there)| there.then_some(column))
    .collect();
    let from = if from == Column::Lists { Column::Queue } else { from };
    let at = stops.iter().position(|c| *c == from).unwrap_or(0);
    stops[(at + if back { stops.len() - 1 } else { 1 }) % stops.len()]
}

#[cfg(test)]
mod tab_tests {
    use super::*;
    use eframe::egui::{Event, Key, Modifiers};

    #[test]
    fn tab_goes_on_and_with_shift_back() {
        let tab = |modifiers| Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers };
        let steps = |events: Vec<Event>| {
            let ctx = egui::Context::default();
            let mut steps = 0;
            ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| steps = tabbed(ui.ctx())).textures_delta.clear();
            steps
        };
        assert_eq!(steps(vec![]), 0);
        assert_eq!(steps(vec![tab(Modifiers::NONE)]), 1);
        assert_eq!(steps(vec![tab(Modifiers::SHIFT)]), -1);
        assert_eq!(steps(vec![tab(Modifiers::NONE), tab(Modifiers::NONE), tab(Modifiers::SHIFT)]), 1);
    }

    #[test]
    fn shift_tab_undoes_tab() {
        for which in 0..8 {
            let (genres, albums, fourth) = (which & 1 != 0, which & 2 != 0, which & 4 != 0);
            let mut at = Column::Artists;
            let mut round = vec![at];
            loop {
                let next = column_by_tab(at, genres, albums, fourth, false);
                assert_eq!(column_by_tab(next, genres, albums, fourth, true), at);
                if next == Column::Artists {
                    break;
                }
                round.push(next);
                at = next;
            }
            assert_eq!(round.contains(&Column::Genres), genres);
            assert_eq!(round.contains(&Column::Albums), albums);
            assert_eq!(round.contains(&Column::Queue), fourth);
            assert_eq!(round.len(), 2 + usize::from(genres) + usize::from(albums) + usize::from(fourth));
        }
        assert_eq!(column_by_tab(Column::Lists, true, true, true, true), Column::Tracks);
    }
}

#[cfg(test)]
mod emacs_tests {
    use eframe::egui::{self, Event, Key, Modifiers};

    /// Emacs's chords come out as the keys the window answers, and the
    /// rest as they were.
    #[test]
    fn emacs_chords_become_the_windows_keys() {
        let key = |key: Key, modifiers: Modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let ctrl = Modifiers { ctrl: true, ..Default::default() };
        let alt_shift = Modifiers { alt: true, shift: true, ..Default::default() };
        let raw = egui::RawInput {
            events: vec![key(Key::N, ctrl), key(Key::V, ctrl), key(Key::Comma, alt_shift), key(Key::G, ctrl), key(Key::S, ctrl), key(Key::J, Modifiers::NONE)],
            ..Default::default()
        };
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        let mut seen = Vec::new();
        let _ = ctx.run_ui(raw, |ui| {
            super::emacs_keys(ui.ctx());
            seen = ui.input(|i| i.events.clone());
        });
        let keys: Vec<String> = seen
            .iter()
            .map(|e| match e {
                Event::Key { key, modifiers, .. } => format!("{key:?}{}", if modifiers.any() { "+" } else { "" }),
                Event::Text(t) => format!("text {t}"),
                _ => String::new(),
            })
            .collect();
        assert_eq!(keys, ["ArrowDown", "PageDown", "Home", "Escape", "text /", "J"]);
    }
}
