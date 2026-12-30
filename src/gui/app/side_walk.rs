//! The columns opened and closed in every order: each view, each width of the
//! window and each way to share the side, by every key and every choice from
//! „wechseln", with a transfer under way and without, asked after each step
//! whether what was asked for is what happened, and whether the keyboard is in
//! a column that is there. Run by hand, with a home of its own so no settings are touched —
//! see `notes/bauen.md`.

use std::collections::{BTreeMap, HashSet, VecDeque};

use eframe::egui::{self, Event, Key, Modifiers, RawInput};

use super::Beside;
use crate::gui::*;

/// Everything that says what is open.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct State {
    view: u8,
    /// How wide the window is, see [`WIDTHS`].
    width: u8,
    all_columns: bool,
    /// Information, lyrics, others, equalizer, log.
    sides: [bool; 5],
    left: [Option<[bool; 5]>; 4],
    songs: bool,
    info: bool,
    episode_queue: bool,
    queue: bool,
    lists: bool,
    device: bool,
    radio_info: bool,
    focus: u8,
    before_the_fourth: u8,
}

/// One column at a time; one at a time once there is a fourth; four beside
/// each other; five.
const WIDTHS: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Press(Key),
    Choose(Beside, Beside),
    ByLetter(Key),
    LookAndLeave,
    Go(View),
    Resize(u8),
    AllColumns,
    /// The iPod pulled out while it is shown.
    PullOut,
}

const VIEWS: [View; 4] = [View::Music, View::Radio, View::Podcasts, View::Ipod];
const FOCUS: [Column; 5] = [Column::Artists, Column::Albums, Column::Tracks, Column::Queue, Column::Lists];

fn row(s: Sides) -> [bool; 5] {
    [s.artist, s.lyrics, s.others, s.eq, s.log]
}

fn unrow(r: [bool; 5]) -> Sides {
    Sides { artist: r[0], lyrics: r[1], others: r[2], eq: r[3], log: r[4] }
}

struct Walk {
    ctx: egui::Context,
    app: GuiApp,
    now: f64,
    width: u8,
}

fn place(column: Column) -> u8 {
    FOCUS.iter().position(|c| *c == column).unwrap_or(0) as u8
}

impl Walk {
    fn state(&self) -> State {
        let app = &self.app;
        State {
            view: app.view_shown() as u8,
            width: self.width,
            all_columns: app.config.ui.all_columns,
            sides: row(app.sides_now()),
            left: std::array::from_fn(|i| app.sides_left[i].map(row)),
            songs: app.radio_songs_open,
            info: app.podcasts.info_open,
            episode_queue: app.config.ui.podcast_queue,
            queue: app.config.ui.show_queue,
            lists: app.config.ui.show_lists,
            device: app.device_open,
            radio_info: app.config.ui.radio_info,
            focus: place(app.focus),
            before_the_fourth: place(app.before_the_fourth),
        }
    }

    fn put(&mut self, s: &State) {
        let app = &mut self.app;
        app.side_choice = None;
        app.podcasts.open = s.view == View::Podcasts as u8;
        app.radio = (s.view == View::Radio as u8).then(|| Box::new(crate::radio::Radio::open()));
        app.source = if s.view == View::Ipod as u8 { Source::Device } else { Source::Library };
        self.width = s.width;
        app.side_fits = s.width == 3;
        app.config.ui.all_columns = s.all_columns;
        let sides = unrow(s.sides);
        app.artist_open = sides.artist;
        app.lyrics_open = sides.lyrics;
        app.gaps.open = sides.others;
        app.eq_open = sides.eq;
        app.log_open = sides.log;
        for (at, left) in s.left.iter().enumerate() {
            app.sides_left[at] = left.map(unrow);
        }
        app.radio_songs_open = s.songs;
        app.podcasts.info_open = s.info;
        app.config.ui.podcast_queue = s.episode_queue;
        app.config.ui.show_queue = s.queue;
        app.config.ui.show_lists = s.lists;
        app.device_open = s.device;
        app.config.ui.radio_info = s.radio_info;
        app.focus = FOCUS[s.focus as usize];
        app.side_in_hand = None;
        app.music_focus = None;
        app.before_the_fourth = FOCUS[s.before_the_fourth as usize];
        app.opened_beside = None;
        self.settle();
    }

    /// What a frame works out before it draws.
    fn settle(&mut self) {
        let app = &mut self.app;
        app.side_fits = self.width == 3;
        app.narrow = match self.width {
            0 => true,
            1 => app.fourth_open(),
            _ => false,
        };
        app.slide_to_opened();
    }

    fn keys(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.now += 3.0;
            let events = vec![Event::ModifiersChanged(modifiers), Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }];
            let input = RawInput { time: Some(self.now), focused: true, events, ..RawInput::default() };
            let app = &mut self.app;
            let mut out = self.ctx.run_ui(input, |ui| {
                app.handle_keys(ui.ctx()).expect("the keys");
                app.settle_side_choice();
            });
            out.textures_delta.clear();
            self.settle();
        }
    }

    fn take(&mut self, step: Step) {
        match step {
            Step::Press(key) => self.keys(key, Modifiers::NONE),
            Step::Choose(of, to) => {
                self.app.turn_side_choice(of);
                self.app.choose_beside(to);
            }
            Step::ByLetter(key) => {
                self.keys(Key::W, Modifiers::SHIFT);
                self.keys(key, Modifiers::NONE);
            }
            Step::LookAndLeave => {
                self.keys(Key::W, Modifiers::SHIFT);
                self.keys(Key::Escape, Modifiers::NONE);
            }
            Step::Go(View::Podcasts) => self.app.show_podcasts(),
            Step::Go(view) => self.app.read_from(view == View::Radio, view == View::Ipod),
            Step::Resize(width) => self.width = width,
            Step::PullOut => {
                let ipod = self.app.attached.take();
                self.app.close_device_panel();
                self.app.use_device(false).expect("the library");
                self.app.attached = ipod;
            }
            Step::AllColumns => self.app.config.ui.all_columns = !self.app.config.ui.all_columns,
        }
        self.settle();
    }

    /// Whether the keyboard is in a column the window shows.
    fn keyboard_is_somewhere(&self) -> bool {
        let app = &self.app;
        match (app.view_shown(), app.focus) {
            (View::Music | View::Ipod, Column::Lists) => app.lists_open() || (app.narrow && app.fourth_open()),
            (View::Music | View::Ipod, Column::Queue) => app.queue_open() || app.lists_open() || (app.narrow && app.fourth_open()),
            _ => true,
        }
    }

    /// What the window shows, as its drawing asks.
    fn seen(&self) -> Vec<Beside> {
        let app = &self.app;
        let open = || Fourth::SIDES.into_iter().filter(|s| app.side_is_open(*s)).map(Beside::Side);
        match app.view_shown() {
            View::Podcasts => app.beside_the_episode().into_iter().collect(),
            View::Radio if app.all_sides() => {
                let songs = app.radio_songs_open.then_some(Beside::Songs);
                open().filter(|s| *s != Beside::Side(Fourth::Device)).chain(songs).collect()
            }
            View::Radio => app.beside_the_programme().into_iter().collect(),
            _ if app.all_sides() => app.left_side().map(Beside::Side).into_iter().chain(open()).collect(),
            _ if app.split() => app.left_side().into_iter().chain(app.right_side()).map(Beside::Side).collect(),
            _ => app.fourth_open().then(|| Beside::Side(app.fourth())).into_iter().collect(),
        }
    }

    /// Whether the two stand in one place here, so that one takes the other's.
    fn share(&self, a: Beside, b: Beside) -> bool {
        let left = |of: Beside| matches!(of, Beside::Side(Fourth::Queue | Fourth::Lists));
        match self.app.view_shown() {
            View::Podcasts => true,
            _ if self.app.all_sides() => left(a) && left(b),
            View::Radio => true,
            _ if self.app.split() => left(a) == left(b),
            _ => true,
        }
    }
}

/// What a key opens in `view`, if it does there.
fn opened_by(view: View, key: Key) -> Option<Beside> {
    use Fourth::*;
    let side = match (view, key) {
        (View::Radio, Key::U) => return Some(Beside::Songs),
        (View::Music | View::Podcasts, Key::W) => Queue,
        (View::Music, Key::U) => Lists,
        (_, Key::I) => Artist,
        (_, Key::Z) => Equalizer,
        (_, Key::T) => Log,
        (View::Podcasts, _) => return None,
        (_, Key::Y) => Lyrics,
        (View::Music | View::Ipod, Key::O) => Others,
        _ => return None,
    };
    Some(Beside::Side(side))
}

const KEYS: [Key; 7] = [Key::W, Key::U, Key::I, Key::Y, Key::O, Key::Z, Key::T];

/// Whether the columns are shared out as here, and what stood in them.
type Left = [Option<(u8, bool, Vec<Beside>)>; 4];

/// What is wrong, by its kind: the shortest way there, and how often.
type Wrong = BTreeMap<String, (String, usize)>;

/// Every state within reach of `start`, `limit` of them, and every step from
/// each.
fn walk_from(home: &std::path::Path, merged: bool, all_columns: bool, width: u8, start: View, sending: bool, limit: usize) -> (usize, usize, Wrong) {
    let mut config = crate::config::Config::default();
    let dir = home.join(format!("{merged}-{all_columns}-{width}-{start:?}-{sending}"));
    std::fs::create_dir_all(&dir).expect("a folder for the database");
    config.database_path = Some(dir.join("library.db"));
    config.ui.language = "de".into();
    config.ui.music = true;
    config.ui.radio = true;
    config.ui.podcasts = true;
    config.ui.albums_in_tracks = merged;
    config.ui.all_columns = all_columns;
    let ctx = egui::Context::default();
    let mut app = GuiApp::new(config, &ctx).expect("the program opens");
    app.attached = Some(attached::Attached {
        name: "ipod".into(),
        mount: "/nowhere".into(),
        tracks: Vec::new(),
        capacity: None,
        playlists: 0,
        model: String::new(),
        generation: crate::ipod::device_info::Generation::First,
        refusal: None,
    });
    let (_sender, steps) = mpsc::channel();
    app.transfer = sending.then(|| Transfer {
        what: String::new(),
        plan: Default::default(),
        free: None,
        can_convert: false,
        stage: Stage::Going { done: 0, total: 1, doing: String::new(), failed: 0, steps, stop: Default::default() },
        music_at_start: 0,
        space_read_at: None,
    });
    let device = Beside::Side(Fourth::Device);
    let mut walk = Walk { ctx, app, now: 100.0, width };
    walk.take(Step::Go(start));
    let mut wrong = Wrong::new();
    let mut taken = 0;
    let first = walk.state();
    let mut known = HashSet::from([first.clone()]);
    let mut todo: VecDeque<(State, Left, Vec<Step>)> = VecDeque::from([(first, Left::default(), Vec::new())]);
    while let Some((state, left, path)) = todo.pop_front() {
        walk.put(&state);
        let before = walk.seen();
        let view = walk.app.view_shown();
        let mut steps: Vec<Step> = KEYS.map(Step::Press).to_vec();
        for of in &before {
            steps.extend(walk.app.side_choices(*of).into_iter().map(|to| Step::Choose(*of, to)));
        }
        steps.extend(KEYS.map(Step::ByLetter));
        steps.push(Step::LookAndLeave);
        steps.extend((0..WIDTHS).filter(|w| *w != state.width).map(Step::Resize));
        steps.extend(VIEWS.into_iter().filter(|v| *v != view).map(Step::Go));
        if view == View::Ipod && !sending {
            steps.push(Step::PullOut);
        }
        if path.len() < 4 {
            steps.push(Step::AllColumns);
        }
        for step in steps {
            walk.put(&state);
            walk.take(step);
            taken += 1;
            let after = walk.seen();
            let mut trail = path.clone();
            trail.push(step);
            for said in faults(&walk, step, &state, view, &before, &after, &left) {
                let kind = format!("{view:?} merged={merged} all={} width={} sending={sending} · {step:?} · {said}", state.all_columns, state.width);
                wrong.entry(kind).or_insert_with(|| (format!("{trail:?}: {before:?} -> {after:?}"), 0)).1 += 1;
            }
            let next = walk.state();
            if known.len() < limit && known.insert(next.clone()) {
                let mut left = left.clone();
                if walk.app.view_shown() != view {
                    let own = before.iter().copied().filter(|b| *b != device).collect();
                    left[view as usize] = Some((state.width, state.all_columns, own));
                }
                todo.push_back((next, left, trail));
            }
        }
    }
    (known.len(), taken, wrong)
}

/// What is not as it should be after `step`.
fn faults(walk: &Walk, step: Step, state: &State, view: View, before: &[Beside], after: &[Beside], left: &Left) -> Vec<String> {
    let device = Beside::Side(Fourth::Device);
    let mut said: Vec<String> = Vec::new();
    if !walk.keyboard_is_somewhere() {
        said.push(format!("the keyboard is in a column that is not there: {:?}", walk.app.focus));
    }
    let kept = |to: Beside| walk.app.transfer.is_some() && view != View::Podcasts && matches!(to, Beside::Side(Fourth::Queue | Fourth::Lists)) && walk.share(to, device);
    let beside = |list: &[Beside], to: Beside| -> Vec<Beside> { list.iter().copied().filter(|b| *b != to && *b != device && !walk.share(*b, to)).collect() };
    let mut asked = |to: Option<Beside>, chosen: bool| match to {
        None if after != before => said.push("a key that means nothing here changed something".into()),
        None => {}
        Some(to) if kept(to) => {}
        Some(to) => {
            let was = before.contains(&to);
            let is = after.contains(&to);
            if chosen && !is {
                said.push("chosen, and not there".into());
            }
            if !chosen && was == is {
                said.push(if was { "its key does not close it" } else { "its key does not open it" }.into());
            }
            if beside(before, to) != beside(after, to) {
                said.push("what stands beside it changed too".into());
            }
            if after.iter().any(|b| *b != to && !before.contains(b) && *b != device) {
                said.push("something nobody asked for came out".into());
            }
            let there = matches!(walk.app.focus, Column::Queue | Column::Lists);
            if walk.app.narrow && matches!(view, View::Music | View::Ipod) && !was && is && !there {
                said.push("opened out of sight in a narrow window".into());
            }
        }
    };
    match step {
        Step::Press(Key::U) | Step::ByLetter(Key::U) if view == View::Ipod => {}
        Step::Press(key) => asked(opened_by(view, key), false),
        Step::Choose(_, to) => asked(Some(to), true),
        Step::LookAndLeave if after != before => said.push("looked at the list and left, and it is not as it was".into()),
        Step::Go(_) | Step::PullOut => {
            let to = if let Step::Go(to) = step { to } else { View::Music };
            if walk.app.view_shown() != to {
                said.push("not the view asked for".into());
            }
            if let Some((width, all, was)) = &left[to as usize] {
                let now: Vec<Beside> = after.iter().copied().filter(|b| *b != device).collect();
                if to != View::Ipod && *width == state.width && *all == state.all_columns && *was != now {
                    said.push(format!("back in the view, not as it was left: {was:?}, now {now:?}"));
                }
            }
        }
        _ => {}
    }
    said
}

#[test]
#[ignore = "by hand, with a home of its own"]
fn every_order_of_opening_and_closing() {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    assert!(home.ends_with("kessler-walk"), "a home of its own first, named kessler-walk: it writes the settings");
    let limit: usize = std::env::var("KESSLER_WALK").ok().and_then(|n| n.parse().ok()).unwrap_or(400);
    let mut from = Vec::new();
    for (merged, all_columns) in [(false, false), (true, false), (false, true), (true, true)] {
        for start in VIEWS {
            for (width, sending) in [(3, false), (2, false), (0, false), (3, true), (2, true)] {
                from.push((merged, all_columns, width, start, sending));
            }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found = std::sync::Mutex::new((0, 0, Wrong::new()));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
            scope.spawn(|| {
                while let Some((merged, all, width, start, sending)) = from.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let (states, steps, wrong) = walk_from(&home, *merged, *all, *width, *start, *sending, limit);
                    let mut found = found.lock().expect("no other walk failed");
                    found.0 += states;
                    found.1 += steps;
                    found.2.extend(wrong);
                }
            });
        }
    });
    let (states, steps, wrong) = found.into_inner().expect("no walk failed");
    println!("{states} states, {steps} steps");
    for (kind, (path, times)) in &wrong {
        println!("{kind}  ×{times}\n    {path}");
    }
    assert!(wrong.is_empty(), "{} things wrong", wrong.len());
}
