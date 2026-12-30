//! The podcasts' columns — see [`crate::podcast`] and `app::podcasts`. The
//! podcasts followed, or what the search field found; the episodes of the one
//! chosen, or the newest of all of them; the episode looked at, with its
//! chapters; and the queue, where there is room for it.

use super::*;
use crate::gui::app::{Beside, ShowRow};
use crate::podcast::{Chapter, Episode, Show};

/// Where the chapter pointed at is kept, the timeline's and the list's, so each
/// can show the other's.
pub(super) const ON_THE_RULE: &str = "chapter-on-the-rule";
pub(super) const IN_THE_LIST: &str = "chapter-in-the-list";

/// Which chapter of the episode playing the hand is on, at `key`; `None`
/// where it is on none.
pub(super) fn point_at_chapter(ctx: &egui::Context, key: &str, chapter: Option<usize>) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| match chapter {
        Some(i) => {
            d.insert_temp(egui::Id::unique(key), (i, frame));
        }
        None => {
            d.remove_temp::<(usize, u64)>(egui::Id::unique(key));
        }
    });
}

/// The chapter pointed at, at `key` — as of this frame or the last, as the
/// two are drawn one after the other; one not told again since is let go.
pub(super) fn pointed_chapter(ctx: &egui::Context, key: &str) -> Option<usize> {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<(usize, u64)>(egui::Id::unique(key)))
        .filter(|(_, at)| frame.saturating_sub(*at) <= 1)
        .map(|(i, _)| i)
}

/// How near its end the episodes' list has to be scrolled for more of it,
/// in points — as the library's „zuletzt".
const MORE_WITHIN: f32 = 600.0;

/// How far from square an episode's picture may be and still be set as one.
const SQUARE_WITHIN: f32 = 0.05;
/// How large a square picture stands at most on an episode's or a station's
/// page, under its title: as wide as the column up to this.
pub(super) const PAGE_PICTURE_MOST: f32 = 176.0;

/// How tall a picture from an episode's notes is at most, by the column's width:
/// a picture far taller than wide stands narrower rather than running on.
const PICTURE_MOST_TALL: f32 = super::artist_col::INFO_PICTURE_MOST_TALL;

/// What a click in the view asks for, done once it is drawn.
enum Asked {
    Choose(Option<Show>),
    Follow(Show),
    Look(Episode, Show),
    Play(Episode, Show),
    Chapter(Episode, Show, f64),
    /// The list's end in view: more of it.
    More,
    /// „ältere folgen laden": the podcast's older episodes, read again.
    Older(Show),
    /// „heruntergeladen", the episodes fetched.
    Fetched,
    /// An episode's file let go of.
    Forget(Episode),
    /// „herunterladen": episodes fetched without playing, and kept.
    FetchToKeep(Vec<(Episode, Show)>),
    /// An episode archived, or taken out of the archive.
    Archive(Episode),
    /// An episode into the podcasts' queue, or out of it.
    Queue(Episode, Show),
    /// One queued played now.
    PlayQueued(Episode, Show),
    /// The podcasts' queue emptied.
    ClearQueue,
    /// A played row of the queue taken out.
    Unspend(String),
    /// A row of the queue clicked.
    LookQueued(Episode, Show),
    /// The archived shown greyed, or left out.
    ShowArchived,
    /// New episodes looked for now.
    CheckNow,
    /// The podcasts' order one step on.
    TurnOrder,
    /// „gemerkt" chosen.
    Starred,
    /// An episode kept on purpose, or not; heard, or not.
    Star(Episode, Show),
    /// „offen" chosen.
    Open,
    /// An episode passed on.
    Share(Episode, Show),
    Heard(Episode, bool),
    /// The sleep timer one step on.
    Sleep,
    /// The episode playing held, or on again.
    TogglePause,
    /// The menu a right click on an episode opens, where it was clicked.
    Menu(usize, egui::Pos2),
    /// The same on a podcast, by its place among those listed.
    PodcastMenu(usize, egui::Pos2),
    /// The same on a row of the queue, by its episode's id.
    QueueMenu(String, egui::Pos2),
    /// Episodes picked up from the list, or a row of the queue.
    Lift(Vec<(Episode, Show)>),
    LiftQueued(usize),
    /// What is carried put down in the queue, at this place.
    Drop(usize),
    /// One more picked, or one picked less (the command key held).
    PickAlso(Episode, Show),
    /// All from the one looked at to this one (shift held).
    PickThrough(Vec<(Episode, Show)>),
    /// What to do to the episodes picked.
    ArchivePicked,
    QueuePicked,
    ForgetPicked,
    Unpick,
}

/// Whether the podcasts' row asks for its fourth column, room or none.
pub(super) fn podcast_queue_wished(app: &GuiApp) -> bool {
    let carrying = matches!(app.dragging, Some(crate::gui::Dragged::Episodes(_)));
    app.config.ui.podcast_queue || app.log_open || app.eq_open || app.podcasts.info_open || carrying
}

/// How far the podcasts' columns have come in, each from 0 to 1: the podcasts
/// where the filters have a column of their own, the episodes, the episode's
/// page.
///
/// The episodes are away with „alle abos" and none chosen: a podcast chosen
/// there brings them in as the side comes, „alle abos" chosen again takes
/// them away the same way. The podcasts' column goes the same way when
/// another filter is chosen after a podcast. The page comes with an episode
/// chosen and goes with the last, or always stands where the filters are over
/// the podcasts. A filter that only puts something else beside the filters —
/// „alle abos" after „neueste" — a search, the filters gone into their own
/// column or out of it, or the podcasts just come back changes it at once.
fn podcast_slides(app: &GuiApp, ctx: &egui::Context) -> [f32; 3] {
    #[derive(Clone, Copy, PartialEq)]
    struct Stood {
        searched: bool,
        apart: bool,
        page_stays: bool,
        shows: bool,
        episodes: bool,
    }
    #[derive(Clone, Copy)]
    struct Snap {
        /// All of the row, and only the first two columns.
        all: bool,
        lists: bool,
    }
    let (shows, episodes) = (app.shows_shown(), !app.episodes_away());
    let now = Stood { searched: app.podcasts.search.is_some(), apart: app.filters_at.is_some(), page_stays: app.episode_page_stays(), shows, episodes };
    let count = |s: Stood| u8::from(s.shows) + u8::from(s.episodes);
    let pass = ctx.cumulative_pass_nr();
    let id = egui::Id::unique("podcast-episodes-stood");
    let before: Option<(Stood, u64, Snap)> = ctx.data(|d| d.get_temp(id));
    let changed = |was: Stood| {
        let all = was.searched != now.searched || was.apart != now.apart || was.page_stays != now.page_stays;
        Snap { all, lists: all || (was != now && count(was) == count(now)) }
    };
    let snap = match before {
        Some((was, at, snap)) if at == pass => {
            let since = changed(was);
            Snap { all: snap.all || since.all, lists: snap.lists || since.lists }
        }
        Some((was, at, _)) if at + 1 >= pass => changed(was),
        _ => Snap { all: true, lists: true },
    };
    ctx.data_mut(|d| d.insert_temp(id, (now, pass, snap)));
    [
        slide(ctx, egui::Id::unique("podcast-shows-open"), shows, snap.lists),
        slide(ctx, egui::Id::unique("podcast-episodes-here"), episodes, snap.lists),
        slide(ctx, egui::Id::unique("podcast-page-open"), app.episode_page_shown(), snap.all),
    ]
}

/// Whether the podcasts' queue had room the last time their row was drawn.
fn queue_fits_id() -> egui::Id {
    egui::Id::unique("podcast-queue-fits")
}

/// How many columns of the podcasts' row stand right of the filters, as far as
/// each has slid in. The same slides as [`podcast_row`] asks for.
pub(super) fn podcast_columns_after(app: &GuiApp, ctx: &egui::Context) -> f32 {
    let fits = ctx.data(|d| d.get_temp::<bool>(queue_fits_id())).unwrap_or(true);
    let queue = slide(ctx, egui::Id::unique("podcast-queue-open"), podcast_queue_wished(app) && fits, false);
    podcast_slides(app, ctx).iter().sum::<f32>() + queue
}

/// One column of the row, by its place among all four — the podcasts 0, the
/// episodes 1, the episode 2, the queue 3 —, as the keyboard and the widths
/// dragged count them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Standing {
    place: usize,
    /// How far it has slid in.
    slid: f32,
}

/// How wide the columns at `places` are in `full` with all of them in: as
/// dragged (`shares`, by place), else as wide as each other. The last takes
/// what the others leave, and none goes under the least.
fn podcast_widths(places: &[usize], shares: &[f32], full: f32, gap: f32) -> Vec<f32> {
    let min = crate::gui::theme::MIN_NAME_COLUMN;
    let count = places.len();
    let even = crate::gui::theme::even_columns(count, full, gap);
    let mut widths = vec![even; count];
    let Some(last) = count.checked_sub(1) else { return widths };
    for (width, place) in widths.iter_mut().zip(places).take(last) {
        if let Some(share) = shares.get(*place).copied().filter(|s| *s > 0.0) {
            *width = (share * full).max(min);
        }
    }
    let room = (full - gap * last as f32 - min).max(0.0);
    let others: f32 = widths[..last].iter().sum();
    if others > room && others > 0.0 {
        widths[..last].iter_mut().for_each(|width| *width = (*width * room / others).max(min.min(room / last as f32)));
    }
    let others: f32 = widths[..last].iter().sum();
    widths[last] = (full - gap * last as f32 - others).max(min);
    widths
}

/// The room each column of `row` has now, and the width it is drawn at: the
/// same where it has slid in all the way, less room while it is on its way.
fn podcast_room(row: &[Standing], shares: &[f32], full: f32, gap: f32) -> Vec<(f32, f32)> {
    let places: Vec<usize> = row.iter().map(|c| c.place).collect();
    let whole = podcast_widths(&places, shares, full, gap);
    let on_its_way = |c: &Standing| c.slid < 1.0;
    let Some(last) = row.iter().rposition(|c| !on_its_way(c)).filter(|_| row.iter().any(on_its_way)) else {
        return whole.into_iter().map(|w| (w, w)).collect();
    };
    let slid: f32 = row.iter().map(|c| c.slid).sum();
    let left = full - gap * (slid - 1.0);
    if !places.iter().any(|place| shares.get(*place).is_some_and(|s| *s > 0.0)) {
        let each = left / slid;
        return row.iter().zip(whole).map(|(c, w)| if on_its_way(c) { (each * c.slid, w) } else { (each, each) }).collect();
    }
    let staying: Vec<usize> = row.iter().filter(|c| !on_its_way(c)).map(|c| c.place).collect();
    let without = podcast_widths(&staying, shares, full, gap);
    let moving = row.len() - staying.len();
    let t = row.iter().filter(|c| on_its_way(c)).map(|c| c.slid).sum::<f32>() / moving as f32;
    let mut rooms: Vec<(f32, f32)> = row
        .iter()
        .zip(whole)
        .map(|(c, w)| {
            if on_its_way(c) {
                return (w * c.slid, w);
            }
            let from = staying.iter().position(|place| *place == c.place).map_or(w, |at| without[at]);
            let now = from + (w - from) * t;
            (now, now)
        })
        .collect();
    let others: f32 = rooms.iter().enumerate().filter(|(i, _)| *i != last).map(|(_, r)| r.0).sum();
    let rest = (left - others).max(0.0);
    rooms[last] = (rest, rest);
    rooms
}

/// The podcasts' row, side by side across `full_width`. `base`, how tall the
/// columns are above the foot; `reach`, how far down column `n` of `width`,
/// starting where the layout stands, may go — into the foot where nothing is
/// written under it.
#[allow(clippy::too_many_arguments)]
pub(super) fn podcast_row(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, full_width: f32, narrow: bool, base: f32, reach: &dyn Fn(&Ui, usize, f32) -> f32) {
    let gap = m.column_gap;
    let min = crate::gui::theme::MIN_NAME_COLUMN;
    let carrying = matches!(app.dragging, Some(crate::gui::Dragged::Episodes(_)));
    let [shows, episodes, page] = podcast_slides(app, ui.ctx());
    let with_queue = podcast_queue_wished(app) && crate::gui::theme::even_columns(4 - usize::from(!app.shows_shown()), full_width, gap) > min;
    ui.data_mut(|d| d.insert_temp(queue_fits_id(), with_queue || !podcast_queue_wished(app)));
    let queue = slide(ui.ctx(), egui::Id::unique("podcast-queue-open"), with_queue, false);
    let mut asked: Option<Asked> = None;
    if app.podcasts.focus < 3 {
        app.podcasts.before_the_fourth = app.podcasts.focus;
    }
    if page <= 0.0 || app.episode_page_shown() {
        app.podcasts.page_left = None;
    }
    if narrow {
        podcast_strip(app, ui, m, palette, full_width, base, &mut asked);
    } else {
        let row: Vec<Standing> =
            [shows, episodes, page, queue].into_iter().enumerate().filter(|(_, slid)| *slid > 0.0).map(|(place, slid)| Standing { place, slid }).collect();
        let still = row.iter().all(|c| c.slid >= 1.0);
        let mut rooms = podcast_room(&row, &app.config.ui.podcast_shares, full_width, gap);
        if still {
            let places: Vec<usize> = row.iter().map(|c| c.place).collect();
            let eased = super::eased_widths(ui.ctx(), &format!("podcasts-{places:?}"), rooms.iter().map(|r| r.0).collect());
            rooms = eased.into_iter().map(|w| (w, w)).collect();
        }
        let first = row.iter().position(|c| c.slid >= 1.0).unwrap_or(0);
        let mut taken: Vec<(usize, Rect)> = Vec::new();
        ui.horizontal_top(|ui| {
            for (at, (column, (room, width))) in row.iter().zip(rooms.iter().copied()).enumerate() {
                if at > 0 {
                    let of = if at <= first { row[at - 1] } else { *column };
                    ui.add_space(gap * of.slid);
                }
                let height = reach(ui, column.place, room);
                let (slot, _) = ui.allocate_exact_size(Vec2::new(room, height), Sense::hover());
                let whole = Rect::from_min_size(slot.min, Vec2::new(width, height));
                let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(whole).layout(egui::Layout::top_down(egui::Align::Min)));
                if column.slid < 1.0 {
                    inside.set_clip_rect(slot.intersect(ui.clip_rect()));
                }
                inside.set_width(width);
                inside.set_height(height);
                match column.place {
                    0 => shows_column(app, &mut inside, m, palette, width, &mut asked),
                    1 => episodes_column(app, &mut inside, m, palette, width, &mut asked),
                    2 => episode_page_or_last(app, &mut inside, m, palette, width, &mut asked),
                    _ => beside_the_page(app, &mut inside, m, palette, width, carrying, &mut asked),
                }
                if column.slid < 1.0 {
                    paint_side_fade(ui, slot, 1.0 - column.slid, palette);
                }
                taken.push((column.place, slot));
            }
        });
        let again = second_click(app, ui, &mut asked);

        let pressed = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten());
        if let Some(at) = pressed.filter(|at| !again.is_some_and(|spot| spot.contains(*at))) {
            if let Some((place, _)) = taken.iter().find(|(place, r)| r.contains(at) && (*place != 2 || app.episode_page_in_reach())) {
                app.podcasts.focus = *place;
            }
        }
        let mut settled = false;
        let handles = if still && !app.episodes_away() { taken.len().saturating_sub(1) } else { 0 };
        for index in 0..handles {
            let ((place, left), (_, right)) = (taken[index], taken[index + 1]);
            let Some(handle) = divider(ui, 300 + index, left, right, palette) else { continue };
            match handle {
                Handle::Reset => {
                    app.config.ui.podcast_shares.clear();
                    settled = true;
                }
                Handle::Width(width, done) => {
                    settled |= done;
                    let shares = &mut app.config.ui.podcast_shares;
                    if shares.len() < place + 1 {
                        shares.resize(place + 1, 0.0);
                    }
                    for (column, (room, _)) in row.iter().zip(&rooms).take(index) {
                        shares[column.place] = room / full_width;
                    }
                    let after = (row.len() - 1 - index) as f32;
                    let before: f32 = rooms[..index].iter().map(|r| r.0).sum();
                    let room = full_width - before - gap * (row.len() - 1) as f32 - min * after;
                    shares[place] = width.clamp(min, room.max(min)) / full_width;
                }
            }
        }
        if settled {
            app.save_config();
        }
    }
    if narrow {
        let to = match &asked {
            Some(Asked::Choose(_) | Asked::Fetched | Asked::Starred | Asked::Open) => Some(1),
            Some(Asked::Look(..) | Asked::LookQueued(..)) => Some(2),
            _ => None,
        };
        if let Some(to) = to {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique(STRIP_AT), to));
            app.podcasts.focus = to;
        }
    }
    let then = match &asked {
        Some(Asked::Look(episode, show)) if !app.episode_page_shown() => Some(Some((false, episode.clone(), show.clone()))),
        Some(Asked::LookQueued(episode, show)) if !app.episode_page_shown() => Some(Some((true, episode.clone(), show.clone()))),
        Some(Asked::Choose(Some(_))) if app.episodes_away() => Some(None),
        _ => None,
    };
    if let Some((then, at)) = then.filter(|_| !narrow).zip(ui.input(|i| i.pointer.interact_pos())) {
        app.podcasts.opening_click = Some(OpeningClick { at, time: ui.input(|i| i.time), then });
    }
    match asked {
        Some(Asked::Choose(show)) => app.choose_podcast(show),
        Some(Asked::Follow(show)) => app.follow_podcast(&show),
        Some(Asked::Look(episode, show)) => {
            app.podcasts.picked.clear();
            app.choose_episode(episode, show);
        }
        Some(Asked::LookQueued(episode, show)) => {
            app.podcasts.picked.clear();
            app.podcasts.queue_cursor = Some(episode.id.clone());
            app.choose_episode(episode, show);
        }
        Some(Asked::Play(episode, show)) => {
            app.choose_episode(episode.clone(), show.clone());
            app.fetch_and_play(episode, show, None);
        }
        Some(Asked::Chapter(episode, show, start)) => app.play_chapter(episode, show, start),
        Some(Asked::Fetched) => app.choose_fetched(),
        Some(Asked::Forget(episode)) => app.delete_episode_file(&episode),
        Some(Asked::FetchToKeep(episodes)) => app.fetch_to_keep(episodes),
        Some(Asked::Archive(episode)) => app.archive_episode(&episode),
        Some(Asked::Queue(episode, show)) => app.queue_episode(&episode, &show),
        Some(Asked::PlayQueued(episode, show)) => app.play_queued_episode(episode, show),
        Some(Asked::ClearQueue) => app.clear_episode_queue(),
        Some(Asked::Unspend(id)) => app.forget_spent(&id),
        Some(Asked::PickAlso(episode, show)) => {
            let panel = &mut app.podcasts;
            if panel.picked.is_empty() {
                if let Some(looked) = panel.episode.clone() {
                    panel.picked.push(looked);
                }
            }
            if let Some(at) = panel.picked.iter().position(|(e, _)| e.id == episode.id) {
                panel.picked.remove(at);
            } else {
                panel.picked.push((episode, show));
            }
        }
        Some(Asked::PickThrough(run)) => app.podcasts.picked = run,
        Some(Asked::ArchivePicked) => app.archive_picked(),
        Some(Asked::QueuePicked) => app.queue_picked(),
        Some(Asked::ForgetPicked) => app.forget_picked(),
        Some(Asked::Unpick) => app.podcasts.picked.clear(),
        Some(Asked::CheckNow) => app.check_for_episodes(),
        Some(Asked::TurnOrder) => app.turn_podcast_order(),
        Some(Asked::Starred) => app.choose_starred(),
        Some(Asked::Star(episode, show)) => app.star_episode(&episode, &show),
        Some(Asked::Open) => app.choose_open(),
        Some(Asked::Share(episode, show)) => app.share_episode(ui.ctx(), &episode, &show),
        Some(Asked::Heard(episode, heard)) => app.mark_heard(&episode, heard),
        Some(Asked::Sleep) => app.step_sleep(),
        Some(Asked::TogglePause) => app.toggle_pause(),
        Some(Asked::Lift(episodes)) => app.dragging = Some(crate::gui::Dragged::Episodes(episodes)),
        Some(Asked::LiftQueued(at)) => app.dragging = Some(crate::gui::Dragged::QueuedEpisode(at)),
        Some(Asked::Drop(at)) => app.drop_episodes(at),
        Some(Asked::Menu(at, pos)) => {
            if app.podcasts.focus == 3 {
                app.podcasts.picked.clear();
                app.podcasts.focus = 1;
            }
            app.row_menu = Some(crate::gui::RowMenu { at: pos, about: crate::gui::About::Episode(at) });
        }
        Some(Asked::QueueMenu(id, pos)) => {
            let panel = &mut app.podcasts;
            if panel.focus != 3 || !panel.picked.iter().any(|(e, _)| e.id == id) {
                panel.picked.clear();
            }
            panel.focus = 3;
            panel.queue_cursor = Some(id.clone());
            if let Some(at) = app.podcast_queue_rows().iter().position(|(e, _)| e.id == id) {
                app.row_menu = Some(crate::gui::RowMenu { at: pos, about: crate::gui::About::QueuedEpisode(at) });
            }
        }
        Some(Asked::PodcastMenu(at, pos)) => app.row_menu = Some(crate::gui::RowMenu { at: pos, about: crate::gui::About::Podcast(at) }),
        Some(Asked::ShowArchived) => {
            app.config.ui.podcast_show_archived = !app.config.ui.podcast_show_archived;
            app.save_config();
        }
        Some(Asked::More) => app.podcasts.more += crate::gui::app::podcasts::EPISODES_PAGE,
        Some(Asked::Older(show)) => app.load_older(&show),
        None => {}
    }
}

/// The click that brought a column in.
#[derive(Clone)]
pub(in crate::gui) struct OpeningClick {
    at: egui::Pos2,
    time: f64,
    /// The episode it was on, and whether in the queue: a second click plays
    /// it.
    then: Option<(bool, Episode, Show)>,
}

/// The second click of a double one, after the first brought a column in and
/// the rows moved from under the pointer: taken over whatever stands there
/// now. The spot kept for it, while it may still come.
fn second_click(app: &mut GuiApp, ui: &Ui, asked: &mut Option<Asked>) -> Option<Rect> {
    /// How far the pointer may drift between the two, each way.
    const DRIFT: f32 = 12.0;
    let click = app.podcasts.opening_click.clone()?;
    let within = ui.ctx().options(|o| o.input_options.max_double_click_delay);
    if ui.input(|i| i.time) - click.time > within {
        app.podcasts.opening_click = None;
        return None;
    }
    let spot = Rect::from_center_size(click.at, Vec2::splat(DRIFT * 2.0));
    if ui.interact(spot, egui::Id::unique("podcast-second-click"), Sense::click()).clicked() {
        app.podcasts.opening_click = None;
        *asked = click.then.map(|(queued, episode, show)| if queued { Asked::PlayQueued(episode, show) } else { Asked::Play(episode, show) });
    }
    Some(spot)
}

/// The line under a podcast's makers: who is behind it, where that is
/// someone else, and how often it comes — in the facts' colour.
fn facts_of(feed: &crate::podcast::Feed) -> String {
    let rhythm = crate::podcast::feed::rhythm(&feed.episodes, chrono::Local::now().date_naive());
    feed.publisher().into_iter().chain(rhythm).collect::<Vec<_>>().join(crate::gui::text::dot())
}

/// A podcast's page: its picture, its name, who makes it, how often it comes,
/// its site and what it is about — in the third column for the podcast chosen,
/// under „informationen" for the one playing.
fn show_page(app: &GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, show: &Show, feed: &crate::podcast::Feed) {
    let side = (width - m.marker_pad_x * 2.0).clamp(40.0, 176.0);
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, side), Sense::hover());
    let picture = Rect::from_min_size(egui::pos2(content_rect(area, m).left(), area.top()), Vec2::splat(side));
    picture_at(app, ui, picture, palette, &crate::podcast::artwork_path(show), &show.title);
    ui.add_space(super::tracks::ALBUM_HEAD_UNDER);
    let makers = feed.makers();
    let rhythm = facts_of(feed);
    title_lines(ui, width, &show.title, &makers, &rhythm, m, palette);
    if !feed.link.is_empty() {
        ui.add_space(BLOCK_AIR);
        let shown = feed.link.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").trim_end_matches('/');
        if link_action(ui, width, shown, m, palette) {
            crate::lastfm::open_in_browser(&feed.link);
        }
    }
    if !feed.about.is_empty() {
        ui.add_space(BLOCK_AIR * 2.0);
        if let Some(crate::podcast::marks::Mark::Link(url)) = marked_prose(ui, width, &feed.about, false, m, palette) {
            crate::lastfm::open_in_browser(&url);
        }
    }
    links_block(ui, width, &feed.about_links, m, palette);
}

/// The links in a description, under it, each a click away in the browser: by
/// their own words, or by their address made short.
fn links_block(ui: &mut Ui, width: f32, links: &[(String, String)], m: Metrics, palette: &Palette) {
    if links.is_empty() {
        return;
    }
    ui.add_space(BLOCK_AIR);
    for (words, url) in links {
        let shown = if words == url {
            url.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").trim_end_matches('/').to_string()
        } else {
            words.clone()
        };
        if link_action(ui, width, &shown, m, palette) {
            crate::lastfm::open_in_browser(url);
        }
    }
}

/// How much of what a podcast is about its head shows until „mehr".
const HEAD_ABOUT_CHARS: usize = 180;

/// A podcast's head over its episodes: its picture, and beside it its name, who
/// makes it, how often it comes and its site; under them the start of what it
/// is about, all of it after „mehr".
fn show_head(app: &GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, show: &Show, feed: &crate::podcast::Feed) {
    let side = (m.row + text::SMALL_LINE * 2.0) * 1.6;
    let top = ui.cursor().min;
    let content = content_rect(Rect::from_min_size(top, Vec2::new(width, side)), m);
    let picture = Rect::from_min_size(content.min, Vec2::splat(side));
    picture_at(app, ui, picture, palette, &crate::podcast::artwork_path(show), &show.title);
    let left = picture.right() + ALBUM_HEAD_GAP;
    let beside = (content.right() - left).max(40.0);
    let column = Rect::from_min_size(egui::pos2(left - m.marker_pad_x, top.y), Vec2::new(beside + m.marker_pad_x * 2.0, side));
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(column).layout(egui::Layout::top_down(egui::Align::Min)));
    let w = column.width();
    let makers = feed.makers();
    let rhythm = facts_of(feed);
    title_lines(&mut inner, w, &show.title, &makers, &rhythm, m, palette);
    if !feed.link.is_empty() {
        let shown = feed.link.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").trim_end_matches('/');
        if link_action(&mut inner, w, shown, m, palette) {
            crate::lastfm::open_in_browser(&feed.link);
        }
    }
    for (_, url) in &feed.funding {
        let host = url.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.");
        let host = host.split('/').next().unwrap_or(host);
        if link_action(&mut inner, w, &tr!("unterstützen · {}", host), m, palette) {
            crate::lastfm::open_in_browser(url);
        }
    }
    let used = inner.min_rect().bottom().max(picture.bottom());
    ui.allocate_exact_size(Vec2::new(width, (used - top.y).max(side)), Sense::hover());
    if !feed.about.is_empty() {
        ui.add_space(BLOCK_AIR);
        let open_id = egui::Id::unique(("podcast-head-about", show.feed.as_str()));
        let open: bool = ui.data(|d| d.get_temp(open_id)).unwrap_or(false);
        let long = feed.about.chars().count() > HEAD_ABOUT_CHARS;
        let shown = if long { super::slide(ui.ctx(), open_id.with("slide"), open, false) } else { 1.0 };
        let heights_id = open_id.with("heights");
        let (short_height, full_height): (f32, f32) = ui.data(|d| d.get_temp(heights_id)).unwrap_or((0.0, 0.0));
        let top = ui.cursor().min;
        if shown <= 0.0 {
            let cut: String = feed.about.chars().take(HEAD_ABOUT_CHARS).collect();
            let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head).trim_end().to_string();
            if let Some(crate::podcast::marks::Mark::Link(url)) = marked_prose(ui, width, &format!("{cut} …"), false, m, palette) {
                crate::lastfm::open_in_browser(&url);
            }
            let short = ui.cursor().min.y - top.y;
            ui.data_mut(|d| d.insert_temp(heights_id, (short, full_height)));
        } else {
            let tall = if shown >= 1.0 {
                f32::INFINITY
            } else if full_height <= 0.0 {
                short_height
            } else {
                short_height + (full_height - short_height).max(0.0) * shown
            };
            let room = Rect::from_min_size(top, Vec2::new(width, 100_000.0));
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::top_down(egui::Align::Min)));
            if tall.is_finite() {
                inner.set_clip_rect(Rect::from_min_size(top, Vec2::new(width, tall)).intersect(ui.clip_rect()));
            }
            if let Some(crate::podcast::marks::Mark::Link(url)) = marked_prose(&mut inner, width, &feed.about, false, m, palette) {
                crate::lastfm::open_in_browser(&url);
            }
            links_block(&mut inner, width, &feed.about_links, m, palette);
            let full = inner.min_rect().height();
            ui.data_mut(|d| d.insert_temp(heights_id, (short_height, full)));
            ui.allocate_exact_size(Vec2::new(width, if tall.is_finite() { tall } else { full }), Sense::hover());
        }
        if long && device_action(ui, width, if open { tr!("weniger") } else { tr!("mehr") }, m, palette) {
            ui.data_mut(|d| d.insert_temp(open_id, !open));
        }
    }
    ui.add_space(BLOCK_AIR * 2.0);
}

/// „informationen", `i`, in the queue's place: the page of the podcast playing,
/// the episode playing over it; while none plays, the podcast chosen's.
/// Whether „schliessen" in its head was clicked.
fn podcast_info_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) -> bool {
    let close = side_heading(app, ui, Beside::Side(crate::gui::Fourth::Artist), tr!("informationen"), "", None, 0.0, m, palette).clicked();
    ui.add_space(HEAD_AIR);
    podcast_info_body(app, &app.podcasts, ui, m, palette, width);
    close
}

fn podcast_info_body(app: &GuiApp, panel: &crate::gui::app::podcasts::PodcastPanel, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    let playing = panel.playing_from.clone().filter(|(e, _)| app.playing_this_episode(&e.id));
    let show = playing.as_ref().map(|(_, s)| s.clone()).or_else(|| panel.chosen.clone());
    let Some(show) = show else {
        prose(ui, width, tr!("es läuft gerade keine folge — hier steht dann, was über ihren podcast bekannt ist"), Role::Label, palette.faint, m);
        return;
    };
    scrolled(ui, "podcast-info", palette, |ui| {
        if let Some((episode, _)) = &playing {
            say(ui, width, tr!("läuft"), Role::Label, palette.heading(), m);
            paragraph(ui, width, &episode.title, Role::Content, palette.ink, m);
            ui.add_space(BLOCK_AIR * 2.0);
        }
        match panel.feeds.get(&show.feed) {
            Some(feed) => show_page(app, ui, m, palette, width, &show, feed),
            None => say(ui, width, &format!("{} …", tr!("lade informationen")), Role::Label, palette.faint, m),
        }
    });
}

/// Where the narrow window's strip stands, kept between frames.
pub(super) const STRIP_AT: &str = "podcast-strip-at";

/// The podcasts in a window too narrow for their columns side by side: one
/// column at a time, slid along, the neighbours named with an arrow at the foot
/// — as the library's and the radio's. The podcasts, the episodes, the episode,
/// and the queue or the log where it is open; `h` and `l` step too.
fn podcast_strip(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, room: f32, height: f32, asked: &mut Option<Asked>) {
    let gap = crate::gui::theme::SLIDE_GAP;
    let mut names: Vec<&'static str> = vec![tr!("abos"), tr!("folgen")];
    let mut places = vec![0, 1];
    let page = app.episode_page_in_reach();
    if page {
        names.push(tr!("folge"));
        places.push(2);
    }
    let side = app.beside_the_episode().map(Beside::name);
    if let Some(side) = side {
        names.push(side);
        places.push(3);
    }
    let count = names.len();
    let at_id = egui::Id::unique(STRIP_AT);
    let side_id = egui::Id::unique("podcast-strip-side");
    let was_side: Option<&'static str> = ui.data(|d| d.get_temp::<Option<&'static str>>(side_id)).flatten();
    let mut shown: usize = ui.data(|d| d.get_temp(at_id)).unwrap_or(0);
    let hand_id = egui::Id::unique("podcast-strip-hand");
    let was_hand: Option<usize> = ui.data(|d| d.get_temp(hand_id));
    if (app.log_open || app.eq_open || app.podcasts.info_open) && was_side != side {
        shown = 3;
        app.podcasts.focus = shown;
    } else if was_hand.is_some_and(|was| was != app.podcasts.focus) {
        shown = app.podcasts.focus;
    }
    let index = places.iter().rposition(|place| *place <= shown).unwrap_or(0);
    ui.data_mut(|d| {
        d.insert_temp(at_id, places[index]);
        d.insert_temp(side_id, side);
        d.insert_temp(hand_id, app.podcasts.focus);
    });
    let offset = ui.ctx().animate_value_with_time(
        egui::Id::unique("podcast-slide"),
        crate::gui::theme::slide_offset(index, count, room, gap),
        0.22,
    );
    let steps_height = m.row * 1.5;
    let strip_height = (height - steps_height).max(m.row);
    let (area, _) = ui.allocate_exact_size(Vec2::new(room, strip_height), Sense::hover());
    let strip = Rect::from_min_size(egui::pos2(area.left() - offset, area.top()), Vec2::new(crate::gui::theme::strip_width(count, room, gap), strip_height));
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(strip));
    inside.set_clip_rect(area.intersect(ui.clip_rect()));
    inside.horizontal_top(|ui| {
        let column = |ui: &mut Ui, body: &mut dyn FnMut(&mut Ui)| {
            ui.allocate_ui_with_layout(Vec2::new(room, strip_height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(room);
                ui.set_height(strip_height);
                body(ui);
            });
        };
        column(ui, &mut |ui| shows_column(app, ui, m, palette, room, asked));
        ui.add_space(gap);
        column(ui, &mut |ui| episodes_column(app, ui, m, palette, room, asked));
        if page {
            ui.add_space(gap);
            column(ui, &mut |ui| episode_page(app, ui, m, palette, room, asked));
        }
        if side.is_some() {
            ui.add_space(gap);
            column(ui, &mut |ui| {
                beside_the_page(app, ui, m, palette, room, false, asked);
            });
        }
    });
    let line = Rect::from_min_size(area.left_bottom(), Vec2::new(room, steps_height));
    if let Some(to) = crate::gui::library::strip_steps(ui, line, &names, index, m, palette, "podcasts") {
        ui.data_mut(|d| d.insert_temp(at_id, places[to]));
        app.podcasts.focus = places[to];
    }
}

/// The third column: the episode's page, which the keyboard can be in.
fn episode_page(app: &GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, asked: &mut Option<Asked>) {
    let key = crate::gui::app::EPISODE_PAGE;
    in_page(ui, key, app.hand_on(key), width, m.row, |ui| episode_column(app, ui, m, palette, width, asked));
}

/// The third column: the episode's page, or on its way out what it held last,
/// only to be seen.
fn episode_page_or_last(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, asked: &mut Option<Asked>) {
    if app.episode_page_shown() {
        return episode_page(app, ui, m, palette, width, asked);
    }
    app.podcasts.episode = app.podcasts.page_left.take();
    if app.podcasts.episode.is_some() {
        episode_column(app, ui, m, palette, width, &mut None);
    }
    app.podcasts.page_left = app.podcasts.episode.take();
}

/// The last column: the queue, or a page in its place — not while episodes are
/// carried to the queue (`carrying`).
fn beside_the_page(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, carrying: bool, asked: &mut Option<Asked>) {
    let of = app.beside_the_episode();
    if let Some(of) = of.filter(|of| app.choosing(*of)) {
        side_choice_column(app, ui, m, palette, width, of);
        return;
    }
    let side = match of {
        Some(Beside::Side(side)) if side != crate::gui::Fourth::Queue && !carrying => side,
        _ => return episode_queue_column(app, ui, m, palette, width, asked),
    };
    let hand = app.hand_on(side.key());
    in_page(ui, side.key(), hand, width, m.row, |ui| match side {
        crate::gui::Fourth::Log => {
            crate::gui::library::fourth::log_column(app, ui, m, palette, width);
        }
        crate::gui::Fourth::Equalizer => {
            crate::gui::library::eq_col::eq_column(app, ui, m, palette, width);
        }
        _ => {
            if podcast_info_column(app, ui, m, palette, width) {
                app.close_podcast_info();
            }
        }
    });
}

/// The podcasts followed, „alle" over them; or what the search found.
fn shows_column(app: &GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, asked: &mut Option<Asked>) {
    let panel = &app.podcasts;
    let found = app.podcasts_found();
    let head = if found.is_some() { tr!("gefunden") } else { tr!("abos") };
    let refresh = if app.checking_for_episodes() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        let dots = 1 + (ui.input(|i| i.time) / 0.4) as usize % 3;
        format!("{}{}{}", tr!("sehe nach"), ".".repeat(dots), " ".repeat(3 - dots))
    } else {
        tr!("aktualisieren").to_string()
    };
    let offered = (found.is_none() && !panel.kept.show.is_empty()).then_some(refresh.as_str());
    let mark = match app.config.ui.podcast_order.as_str() {
        "a-z" => "↓",
        "z-a" => "↑",
        _ => tr!("zuletzt"),
    };
    let count = if found.is_some() { 0 } else { panel.kept.show.len() };
    let trailing = if count == 0 { String::new() } else { text::count(count as u64) };
    let views = if app.filters_at.is_none() && found.is_none() { podcast_filters(app) } else { Vec::new() };
    let inside = app.config.ui.filters_over_head && !views.is_empty();
    let drawn = |ui: &mut Ui, asked: &mut Option<Asked>| {
        if found.is_some() {
            still_heading(ui, head, &trailing, m, palette);
            return;
        }
        let head = heading_with(ui, head, &trailing, Some(mark), None, offered, m, palette);
        if head.beside_clicked() && !app.checking_for_episodes() {
            *asked = Some(Asked::CheckNow);
        } else if head.clicked() {
            *asked = Some(Asked::TurnOrder);
        }
    };
    if !inside {
        drawn(ui, asked);
        ui.add_space(HEAD_AIR);
    }
    scrolled(ui, "podcast-shows", palette, |ui| {
        if let Some((followed, directory)) = &found {
            found_shows(app, ui, m, palette, width, followed, directory, asked);
            return;
        }
        let here = panel.focus == 0 && !panel.untouched && app.nav_row().is_none();
        if !views.is_empty() {
            let (over, under) = if inside { over_head_air(ui, ui.clip_rect().top(), m) } else { (0.0, BLOCK_AIR) };
            ui.add_space(over);
            if let Some((view, _)) = filter_rows(ui, views, width, false, m, palette) {
                *asked = Some(match view {
                    ShowRow::All | ShowRow::Shows => Asked::Choose(None),
                    ShowRow::Open => Asked::Open,
                    ShowRow::Fetched => Asked::Fetched,
                    ShowRow::Starred => Asked::Starred,
                    ShowRow::Podcast(show) => Asked::Choose(Some(show)),
                });
            }
            ui.add_space(under);
        }
        if inside {
            head_in_list(ui, m, |ui| drawn(ui, asked));
        }
        if panel.kept.show.is_empty() {
            prose(ui, width, tr!("noch keinem podcast gefolgt — oben im suchfeld einen namen suchen oder eine feed-adresse einfügen"), Role::Label, palette.faint, m);
        }
        let register = app.config.ui.podcast_letters && matches!(app.config.ui.podcast_order.as_str(), "a-z" | "z-a");
        let mut last_letter: Option<String> = None;
        let beside = app.podcast_beside();
        let stood_on = beside.as_ref().or(panel.chosen.as_ref());
        for (i, show) in app.shows_in_order().iter().enumerate() {
            if register {
                super::names::register_head(ui, width, &super::names::plain_letter(&show.title), &mut last_letter, m, palette);
            }
            let chosen = stood_on.is_some_and(|c| c.feed == show.feed);
            let new = panel.new_by_show.get(&show.feed).copied().unwrap_or(0);
            show_row(ui, ("podcast-show", i), i, width, show, true, false, chosen, here, app.sounding_podcast(&show.feed), new, None, m, palette, asked, &panel.follow);
        }
    });
}

/// What a search found, in the first column, in two blocks kept well apart:
/// „in deinen podcasts" — „folgen", how many episodes match, a view as „alle"
/// is, then the podcasts followed the search found something in, each with
/// how many of its episodes match — and „neue podcasts", what the directory
/// found. Each under a head in the columns' heads' tone with its count.
#[allow(clippy::too_many_arguments)]
fn found_shows(app: &GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, followed: &[crate::gui::app::podcasts::FoundShow], directory: &[Show], asked: &mut Option<Asked>) {
    let panel = &app.podcasts;
    let Some(search) = &panel.search else { return };
    let here = panel.focus == 0 && app.nav_row().is_none();
    let count = |n: usize| if n == 0 { String::new() } else { text::count(n as u64) };
    if search.at_home() {
        let episodes = app.found_episodes();
        still_heading(ui, tr!("in deinen podcasts"), &count(followed.len()), m, palette);
        ui.add_space(HEAD_AIR);
        if let Some(n) = episodes {
            let all = panel.chosen.is_none() && !panel.only_fetched && !panel.only_starred && !panel.only_open;
            let state = RowState { selected: all, focused: all && here, arrow: all, muted: true, ..Default::default() };
            if name_row(ui, egui::Id::unique("podcast-found-episodes"), width, tr!("folgen|episoden"), &n.to_string(), Role::Label, state, m, palette).clicked() {
                *asked = Some(Asked::Choose(None));
            }
        } else if followed.is_empty() {
            say(ui, width, tr!("nichts gefunden"), Role::Label, palette.faint, m);
        }
        if !followed.is_empty() && episodes.is_some() {
            ui.add_space(BLOCK_AIR);
        }
        for (i, found) in followed.iter().enumerate() {
            let chosen = panel.chosen.as_ref().is_some_and(|c| c.feed == found.show.feed);
            show_row(ui, ("podcast-found-followed", i), i, width, &found.show, true, false, chosen, here, app.sounding_podcast(&found.show.feed), 0, Some(found.episodes), m, palette, asked, &panel.follow);
        }
        ui.add_space(m.row + BLOCK_AIR);
    }
    still_heading(ui, tr!("neue podcasts"), &count(directory.len()), m, palette);
    ui.add_space(HEAD_AIR);
    if panel.searching.is_some() || panel.typed_at.is_some() {
        say(ui, width, &format!("{}…", tr!("suche")), Role::Label, palette.faint, m);
    } else if directory.is_empty() {
        say(ui, width, tr!("nichts gefunden"), Role::Label, palette.faint, m);
    }
    for (i, show) in directory.iter().enumerate() {
        let follows = panel.kept.follows(&show.feed);
        show_row(ui, ("podcast-found", i), followed.len() + i, width, show, follows, true, panel.chosen.as_ref() == Some(show), true, app.sounding_podcast(&show.feed), 0, None, m, palette, asked, &panel.follow);
    }
}

/// One podcast in the first column, with the word at its end that the radio's
/// stations have: under the pointer „folgen" for one found, „entfernen" for one
/// followed; a found one followed says „gefolgt" while the pointer is
/// elsewhere. A click on the word follows or lets go, anywhere else on the row
/// chooses the podcast.
#[allow(clippy::too_many_arguments)]
fn show_row(
    ui: &mut Ui,
    salt: (&str, usize),
    listed: usize,
    width: f32,
    show: &Show,
    follows: bool,
    found: bool,
    chosen: bool,
    here: bool,
    sounding: bool,
    new: usize,
    matches: Option<usize>,
    m: Metrics,
    palette: &Palette,
    asked: &mut Option<Asked>,
    follow: &std::cell::RefCell<Option<String>>,
) {
    let ahead = row_ahead(ui, width, m);
    let over = super::pointer_rests_on(ui, ahead);
    let key = egui::Id::unique(("podcast-remove", &show.feed));
    if follows && !over {
        super::radio_col::removal_word(ui, key, false);
    }
    let word = match (over, follows) {
        (true, true) => super::radio_col::removal_word(ui, key, true),
        (true, false) => tr!("folgen"),
        (false, true) if found => tr!("gefolgt"),
        _ => "",
    };
    let count = match matches {
        Some(n) if n > 0 => n.to_string(),
        Some(_) => String::new(),
        None => tr!("{} neu", new),
    };
    let figure = if word.is_empty() && (new > 0 || matches.is_some()) { count.as_str() } else { word };
    let state = RowState { selected: chosen, focused: chosen && here, playing: sounding, offering: over, ..Default::default() };
    let response = name_row(ui, egui::Id::unique(salt), width, &show.title, figure, Role::Label, state, m, palette);
    if follow.borrow().as_deref() == Some(show.feed.as_str()) {
        response.scroll_to_me(Some(egui::Align::Center));
        follow.replace(None);
    }
    note_cursor_row(ui, "podcast", response.rect, chosen);
    point_at_word(ui, &response, word, over, m, palette);
    if response.secondary_clicked() {
        if let Some(pos) = ui.ctx().pointer_latest_pos() {
            *asked = Some(Asked::PodcastMenu(listed, pos));
        }
    } else if response.clicked() {
        if on_the_word(ui, &response, word, m, palette) && over {
            if !follows || super::radio_col::really(ui, key) {
                *asked = Some(Asked::Follow(show.clone()));
            }
        } else {
            *asked = Some(Asked::Choose(Some(show.clone())));
        }
    }
}

/// The episodes of the podcast chosen, or the newest of all followed.
fn episodes_column(app: &GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, asked: &mut Option<Asked>) {
    let panel = &app.podcasts;
    let chosen = panel.chosen.clone();
    let list_title = |list: &str| tr!("folgen ({})", list);
    let title = match &chosen {
        Some(show) => show.title.clone(),
        None if panel.only_fetched => list_title(tr!("heruntergeladen")),
        None if panel.only_starred => list_title(tr!("gemerkt|folge")),
        None if panel.only_open => list_title(tr!("offen")),
        None => list_title(tr!("neueste")),
    };
    let title = title.as_str();
    let follow = chosen.as_ref().map(|s| if panel.kept.follows(&s.feed) { tr!("nicht mehr folgen") } else { tr!("folgen") });
    let show_archived = app.config.ui.podcast_show_archived;
    let archived_word = if show_archived { tr!("archivierte ausblenden") } else { tr!("archivierte einblenden") };
    let (list, total) = panel.episodes_seen(show_archived);
    let trailing = if panel.narrowed() && total > 0 { text::count(total as u64) } else { String::new() };
    let head = if follow.is_some() {
        heading_with(ui, title, &trailing, None, follow, Some(archived_word), m, palette)
    } else {
        still_heading_with(ui, title, &trailing, Some(archived_word), m, palette)
    };
    if head.beside_clicked() {
        *asked = Some(Asked::ShowArchived);
    } else if head.clicked() {
        if let Some(show) = &chosen {
            *asked = Some(Asked::Follow(show.clone()));
        }
    }
    ui.add_space(HEAD_AIR);
    let reading = match &chosen {
        Some(show) => panel.reading_feed(&show.feed),
        None => !panel.reading.is_empty(),
    };
    let below = scrolled(ui, "podcast-episodes", palette, |ui| {
        if let Some(show) = &chosen {
            if let Some(feed) = panel.feeds.get(&show.feed) {
                show_head(app, ui, m, palette, width, show, feed);
            }
        }
        if reading && list.is_empty() {
            say(ui, width, &format!("{}…", tr!("lese")), Role::Label, palette.faint, m);
        } else if list.is_empty() && panel.narrowed() {
            prose(ui, width, tr!("keine folge gefunden — durchsucht werden titel, beschreibung und podcastname der neuesten folgen"), Role::Label, palette.faint, m);
        } else if list.is_empty() && panel.only_fetched {
            let (hidden, _) = panel.fetched_hidden(app.config.ui.podcast_show_archived);
            if hidden > 0 {
                let said = if hidden == 1 { tr!("1 heruntergeladene folge ist archiviert und ausgeblendet").to_string() } else { tr!("{} heruntergeladene folgen sind archiviert und ausgeblendet", hidden) };
                prose(ui, width, &said, Role::Label, palette.faint, m);
                if device_action(ui, width, tr!("archivierte einblenden"), m, palette) {
                    *asked = Some(Asked::ShowArchived);
                }
            } else {
                prose(ui, width, tr!("noch keine folge heruntergeladen — „herunterladen“ auf einer folge, oder sie abspielen"), Role::Label, palette.faint, m);
            }
        }
        let looked = panel.episode.as_ref().map(|(e, _)| e.id.clone());
        let newest_first = list.windows(2).all(|w| crate::podcast::when(&w[0].0) >= crate::podcast::when(&w[1].0));
        let today = chrono::Local::now().date_naive();
        let mut last_age = None;
        let row_height = episode_row_measure(ui, chosen.is_none(), m).height;
        for (i, (episode, show)) in list.iter().enumerate() {
            if newest_first || panel.only_open {
                let age = if panel.only_open && panel.kept.is_begun(&episode.id) { Age::Begun } else { Age::of(episode, today) };
                if last_age != Some(age) {
                    let air = if last_age.is_some() { BLOCK_AIR } else { 0.0 };
                    if air > 0.0 {
                        ui.add_space(air);
                    }
                    sub_head(ui, width, age.said(), Role::Label, palette.heading(), air, m);
                    last_age = Some(age);
                }
            }
            let room = Rect::from_min_size(ui.cursor().min, Vec2::new(width, row_height));
            let followed = panel.focus != 3 && panel.follow.borrow().as_deref() == Some(episode.id.as_str());
            if !ui.is_rect_visible(room) && !followed {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, row_height), Sense::hover());
                note_cursor_row(ui, "episode", rect, looked.as_deref() == Some(episode.id.as_str()));
                continue;
            }
            let left = panel.kept.left(&episode.id);
            let heard = left.is_some_and(|l| l.done);
            let mut facts: Vec<String> = Vec::new();
            match (episode.season, episode.number) {
                (Some(season), Some(number)) => facts.push(tr!("staffel {}, folge {}", season, number)),
                (None, Some(number)) => facts.push(tr!("folge {}", number)),
                _ => {}
            }
            facts.extend(day_of(episode));
            let heard_so_far = match (left, episode.seconds) {
                (Some(l), _) if l.done => tr!("fertig gehört").to_string(),
                (Some(l), Some(secs)) if l.at > 0.0 => tr!("noch {}", text::duration(secs.saturating_sub(l.at as u64))),
                (Some(l), None) if l.at > 0.0 => tr!("bei {}", text::duration(l.at as u64)),
                _ => tr!("noch nicht gehört").to_string(),
            };
            let coming = panel.fetching.as_ref().is_some_and(|(e, ..)| e.id == episode.id) && !app.playing_this_episode(&episode.id);
            let heard_so_far = if coming {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(400));
                format!("{}{}", tr!("lädt"), ".".repeat(1 + (ui.input(|i| i.time) / 0.4) as usize % 3))
            } else if let Some(said) = app.keeping_said(&episode.id) {
                said
            } else {
                heard_so_far
            };
            let picks_here = panel.focus != 3;
            let picked = picks_here && panel.picked.iter().any(|(e, _)| e.id == episode.id);
            let alone = panel.picked.is_empty() || !picks_here;
            let state = RowState {
                selected: picked || (alone && looked.as_deref() == Some(episode.id.as_str())),
                focused: panel.focus == 1 && (picked || (alone && looked.as_deref() == Some(episode.id.as_str()))),
                playing: app.playing_this_episode(&episode.id),
                muted: heard,
                spent: panel.kept.is_archived(&episode.id),
                ..Default::default()
            };
            let new = panel.is_new(episode);
            let offer = if panel.kept.is_archived(&episode.id) { tr!("zurückholen") } else { tr!("archivieren") };
            let here = state.playing.then(|| app.player.position().as_secs_f64());
            let share = app.config.ui.podcast_heard_line.then(|| heard_share(here, left, episode.seconds, state.spent)).flatten();
            let (row, archive) = episode_row(app, ui, egui::Id::unique(("podcast-episode", i)), width, &episode.title, chosen.is_none().then_some(show.title.as_str()), &facts.join(crate::gui::text::dot()), &heard_so_far, panel.kept.is_starred(&episode.id), show, &crate::podcast::artwork_path(show), new, !coming && crate::podcast::is_fetched(&episode.url), offer, share, state, m, palette);
            note_cursor_row(ui, "episode", row.rect, looked.as_deref() == Some(episode.id.as_str()));
            if panel.focus != 3 && panel.follow.borrow().as_deref() == Some(episode.id.as_str()) {
                row.scroll_to_me(Some(egui::Align::Center));
                panel.follow.replace(None);
            }
            if archive {
                *asked = Some(Asked::Archive(Episode::clone(episode)));
            } else if row.drag_started() {
                let lifted = if picked && panel.picked.len() > 1 { panel.picked.clone() } else { vec![(Episode::clone(episode), Show::clone(show))] };
                *asked = Some(Asked::Lift(lifted));
            } else if row.secondary_clicked() {
                if let Some(pos) = ui.ctx().pointer_latest_pos() {
                    *asked = Some(Asked::Menu(i, pos));
                }
            } else if row.double_clicked() {
                *asked = Some(Asked::Play(Episode::clone(episode), Show::clone(show)));
            } else if row.clicked() {
                let modifiers = ui.input(|input| input.modifiers);
                let from = looked.as_deref().and_then(|id| list.iter().position(|(e, _)| e.id == id));
                *asked = Some(match (modifiers.shift, modifiers.command || modifiers.ctrl, from) {
                    (true, _, Some(from)) => {
                        let (a, b) = (from.min(i), from.max(i));
                        Asked::PickThrough(list[a..=b].iter().map(|(e, s)| (Episode::clone(e), Show::clone(s))).collect())
                    }
                    (false, true, _) => Asked::PickAlso(Episode::clone(episode), Show::clone(show)),
                    _ => Asked::Look(Episode::clone(episode), Show::clone(show)),
                });
            }
        }
        if let Some(show) = &chosen {
            let older = panel.feeds.get(&show.feed).map_or(0, |f| f.older);
            let filtered = panel.only_fetched || panel.only_starred || panel.only_open;
            if older > 0 && !filtered && list.len() >= total {
                ui.add_space(BLOCK_AIR);
                if panel.whole.as_deref() == Some(show.feed.as_str()) && reading {
                    say(ui, width, &format!("{}…", tr!("lese")), Role::Label, palette.faint, m);
                } else if device_action(ui, width, &tr!("ältere folgen laden ({})", older), m, palette) {
                    *asked = Some(Asked::Older(show.clone()));
                }
            }
        }
    });
    if below < MORE_WITHIN && list.len() < total {
        *asked = Some(Asked::More);
    }
}

/// The podcasts' own queue, laid out as the music's: what it has played,
/// faint, then the episode playing, then what comes after it; „entfernen" at a
/// row's end under the pointer and „leeren" at the head's. A click looks at
/// one, a double click plays it.
fn episode_queue_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, asked: &mut Option<Asked>) {
    /// How many played rows stay in sight above the one playing, as in the
    /// music's queue; the rest are there further up.
    const SPENT_SHOWN: usize = 5;
    let panel = &app.podcasts;
    let queue: Vec<(Episode, Show)> = panel.kept.queue.iter().map(crate::podcast::Fetched::episode).collect();
    let spent: Vec<(Episode, Show)> = panel.kept.spent.iter().map(crate::podcast::Fetched::episode).collect();
    let clear = (!queue.is_empty() || !spent.is_empty()).then_some(tr!("leeren"));
    let count = if queue.is_empty() { String::new() } else { tr!("noch {}", text::count(queue.len() as u64)) };
    let queue_here = Beside::Side(crate::gui::Fourth::Queue);
    let head = side_heading(app, ui, queue_here, tr!("warteschlange"), &count, clear, 0.0, m, palette);
    if head.beside_clicked() {
        *asked = Some(Asked::ClearQueue);
    } else if head.clicked() {
        app.toggle_episode_queue();
    }
    let app: &GuiApp = app;
    let panel = &app.podcasts;
    ui.add_space(HEAD_AIR);
    let area = ui.max_rect();
    let carrying = matches!(app.dragging, Some(crate::gui::Dragged::Episodes(_) | crate::gui::Dragged::QueuedEpisode(_)));
    let pointer = ui.ctx().pointer_latest_pos();
    let mut drop_at: Option<usize> = None;
    let mut drop_line: Option<(f32, f32, f32)> = None;
    scrolled(ui, "podcast-queue", palette, |ui| {
        let playing = panel.playing.as_ref().filter(|_| app.playing_episode()).and_then(|(id, _)| {
            let (episode, show) = app.player.current_track().map(|t| (t.title.clone(), t.album.clone()))?;
            Some((id.clone(), episode, show))
        });
        let followed_id = egui::Id::unique("podcast-queue-followed");
        let now_id = playing.as_ref().map(|(id, ..)| id.clone());
        let carry_along = now_id.is_some() && ui.data(|d| d.get_temp::<Option<String>>(followed_id)) != Some(now_id.clone());
        if carry_along {
            ui.data_mut(|d| d.insert_temp(followed_id, now_id.clone()));
        }
        let keep_at_top = spent.len().saturating_sub(SPENT_SHOWN);
        let in_picked = |id: &str| panel.focus == 3 && panel.picked.iter().any(|(e, _)| e.id == id);
        let looked = panel.queue_cursor.clone().filter(|_| panel.focus == 3);
        let stood_on = |ui: &Ui, row: &egui::Response, id: &str| {
            note_cursor_row(ui, "podcast-queue", row.rect, looked.as_deref() == Some(id));
            if panel.focus == 3 && panel.follow.borrow().as_deref() == Some(id) {
                row.scroll_to_me(Some(egui::Align::Center));
                panel.follow.replace(None);
            }
        };
        let menu_on = |ui: &Ui, row: &egui::Response, id: &str| {
            let at = ui.ctx().pointer_latest_pos().filter(|_| row.secondary_clicked());
            at.map(|at| Asked::QueueMenu(id.to_string(), at))
        };
        for (i, (episode, show)) in spent.iter().enumerate() {
            let ahead = row_ahead(ui, width, m);
            let over = super::pointer_rests_on(ui, ahead);
            let key = egui::Id::unique(("podcast-spent-remove", &episode.id));
            let word = super::radio_col::removal_word(ui, key, over);
            let (figure, figure_role) = if word.is_empty() { (show.title.clone(), Role::Content) } else { (word.to_string(), Role::Label) };
            let here = in_picked(&episode.id) || (panel.picked.is_empty() || panel.focus != 3) && looked.as_deref() == Some(episode.id.as_str());
            let state = RowState { selected: here, focused: here && panel.focus == 3, offering: over, spent: true, ..Default::default() };
            let response = name_row(ui, egui::Id::unique(("podcast-spent", i)), width, &episode.title, &figure, figure_role, state, m, palette);
            stood_on(ui, &response, &episode.id);
            point_at_word(ui, &response, word, over, m, palette);
            if carry_along && i == keep_at_top {
                ui.scroll_to_rect(response.rect, Some(egui::Align::TOP));
            }
            if let Some(menu) = menu_on(ui, &response, &episode.id) {
                *asked = Some(menu);
            } else if response.double_clicked() {
                *asked = Some(Asked::PlayQueued(episode.clone(), show.clone()));
            } else if response.clicked() {
                if over && on_the_word(ui, &response, word, m, palette) {
                    if super::radio_col::really(ui, key) {
                        *asked = Some(Asked::Unspend(episode.id.clone()));
                    }
                } else {
                    *asked = Some(Asked::LookQueued(episode.clone(), show.clone()));
                }
            }
        }
        if let Some((id, title, show)) = &playing {
            let here = in_picked(id) || ((panel.picked.is_empty() || panel.focus != 3) && looked.as_deref() == Some(id.as_str()));
            let state = RowState { playing: true, selected: here, focused: here && panel.focus == 3, ..Default::default() };
            let response = name_row(ui, egui::Id::unique("podcast-queue-now"), width, title, show, Role::Content, state, m, palette);
            stood_on(ui, &response, id);
            if carry_along && spent.is_empty() {
                ui.scroll_to_rect(response.rect, Some(egui::Align::TOP));
            }
            if let Some(menu) = menu_on(ui, &response, id) {
                *asked = Some(menu);
            }
        }
        if queue.is_empty() {
            if playing.is_some() {
                ui.add_space(BLOCK_AIR);
            }
            prose(ui, width, tr!("nichts eingereiht — „in die warteschlange“ unter einer folge, oder sie hierher ziehen"), Role::Label, palette.faint, m);
            return;
        }
        for (i, (episode, show)) in queue.iter().enumerate() {
            let ahead = row_ahead(ui, width, m);
            let over = super::pointer_rests_on(ui, ahead);
            let key = egui::Id::unique(("podcast-queued-remove", &episode.id));
            let word = super::radio_col::removal_word(ui, key, over);
            let coming = panel.fetching.as_ref().is_some_and(|(e, ..)| e.id == episode.id);
            let (figure, figure_role) = if !word.is_empty() {
                (word.to_string(), Role::Label)
            } else if coming {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(400));
                (format!("{}{}", tr!("lädt"), ".".repeat(1 + (ui.input(|i| i.time) / 0.4) as usize % 3)), Role::Label)
            } else {
                (show.title.clone(), Role::Content)
            };
            let here = in_picked(&episode.id) || (panel.picked.is_empty() || panel.focus != 3) && looked.as_deref() == Some(episode.id.as_str());
            let state = RowState { selected: here, focused: here && panel.focus == 3, offering: over, muted: !here, ..Default::default() };
            let response = name_row(ui, egui::Id::unique(("podcast-queued", i)), width, &episode.title, &figure, figure_role, state, m, palette);
            stood_on(ui, &response, &episode.id);
            point_at_word(ui, &response, word, over, m, palette);
            if carrying {
                if let Some(at) = pointer {
                    let rect = response.rect;
                    if rect.x_range().contains(at.x) && rect.y_range().contains(at.y) {
                        let below = at.y > rect.center().y;
                        drop_at = Some(i + usize::from(below));
                        drop_line = Some((if below { rect.bottom() } else { rect.top() }, rect.left(), rect.width()));
                    } else if i + 1 == queue.len() && at.y > rect.bottom() && rect.x_range().contains(at.x) {
                        drop_at = Some(queue.len());
                        drop_line = Some((rect.bottom(), rect.left(), rect.width()));
                    }
                }
            }
            if let Some(menu) = menu_on(ui, &response, &episode.id) {
                *asked = Some(menu);
            } else if response.drag_started() {
                *asked = Some(Asked::LiftQueued(i));
            } else if response.double_clicked() {
                *asked = Some(Asked::PlayQueued(episode.clone(), show.clone()));
            } else if response.clicked() {
                if over && on_the_word(ui, &response, word, m, palette) {
                    if super::radio_col::really(ui, key) {
                        *asked = Some(Asked::Queue(episode.clone(), show.clone()));
                    }
                } else {
                    *asked = Some(Asked::LookQueued(episode.clone(), show.clone()));
                }
            }
        }
        if let Some((y, left, wide)) = drop_line {
            ui.painter().rect_filled(Rect::from_min_size(egui::pos2(left, y.round() - 1.0), Vec2::new(wide, 2.0)), 0.0, palette.ink);
        }
    });
    if carrying && drop_at.is_none() && panel.kept.queue.is_empty() && pointer.is_some_and(|at| area.contains(at)) {
        drop_at = Some(0);
    }
    if ui.input(|i| i.pointer.any_released()) {
        if let Some(at) = drop_at {
            *asked = Some(Asked::Drop(at));
        }
    }
}

/// The episode looked at: what it is, „abspielen", what it is about, and its
/// chapters. Without one, how one comes to stand there.
fn episode_column(app: &GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32, asked: &mut Option<Asked>) {
    let panel = &app.podcasts;
    let one = panel.episode.as_ref().filter(|_| panel.picked.len() <= 1);
    match one {
        Some((episode, show)) if !show.title.trim().is_empty() => {
            let heads = episode_heads(episode.season, episode.number, &show.title);
            let room = (width - m.marker_pad_x * 2.0).max(60.0);
            let at = heads.iter().position(|h| text::line(ui, h, Role::Label, palette.faint).size().x <= room).unwrap_or(heads.len() - 1);
            if heading(ui, &heads[at], "", None, None, m, palette).clicked() {
                *asked = Some(Asked::Choose(Some(show.clone())));
            }
        }
        _ => still_heading(ui, tr!("folge"), "", m, palette),
    }
    ui.add_space(HEAD_AIR);
    if panel.picked.len() <= 1 {
        if let Some((episode, _)) = &panel.episode {
            super::artist_col::head_paragraph(ui, width, &episode.title, Role::Content, palette.ink, m);
            ui.add_space(BLOCK_AIR);
        }
    }
    scrolled(ui, "podcast-episode", palette, |ui| {
        if panel.picked.len() > 1 {
            let n = panel.picked.len();
            paragraph(ui, width, &tr!("{} folgen", n), Role::ContentBold, palette.ink, m);
            let shows: std::collections::BTreeSet<&str> = panel.picked.iter().map(|(_, s)| s.title.as_str()).collect();
            say(ui, width, &shows.into_iter().collect::<Vec<_>>().join(crate::gui::text::dot()), Role::Label, palette.mid, m);
            ui.add_space(BLOCK_AIR);
            let all_archived = panel.picked.iter().all(|(e, _)| panel.kept.is_archived(&e.id));
            if device_action(ui, width, tr!("in die warteschlange"), m, palette) {
                *asked = Some(Asked::QueuePicked);
            }
            let word = if all_archived { tr!("zurückholen") } else { tr!("archivieren") };
            if device_action(ui, width, word, m, palette) {
                *asked = Some(Asked::ArchivePicked);
            }
            let to_fetch = app.picked_to_fetch();
            if !to_fetch.is_empty() && device_action(ui, width, tr!("herunterladen"), m, palette) {
                *asked = Some(Asked::FetchToKeep(to_fetch));
            }
            if panel.picked.iter().any(|(e, _)| crate::podcast::cached(&e.url).is_file()) && device_action(ui, width, tr!("dateien löschen"), m, palette) {
                *asked = Some(Asked::ForgetPicked);
            }
            if device_action(ui, width, tr!("auswahl aufheben"), m, palette) {
                *asked = Some(Asked::Unpick);
            }
            return;
        }
        let Some((episode, show)) = panel.episode.clone() else {
            prose(ui, width, tr!("ein klick wählt eine folge, ein doppelklick spielt sie"), Role::Label, palette.faint, m);
            return;
        };
        crate::podcast::fetch_episode_art(&episode.artwork, &show.feed);
        crate::podcast::fetch_episode_art(&episode.wide_artwork, &show.feed);
        let wide = (!episode.wide_artwork.is_empty())
            .then(|| crate::podcast::episode_art_path(&episode.wide_artwork))
            .filter(|p| p.is_file())
            .filter(|p| super::radio_col::decoded_picture(ui.ctx(), p).is_some_and(|d| d.width() as f32 > d.height() as f32 * (1.0 + SQUARE_WITHIN)));
        let path = wide.unwrap_or_else(|| crate::podcast::picture_for(&episode, &show));
        let inner = (width - m.marker_pad_x * 2.0).max(40.0);
        let side = inner.clamp(40.0, PAGE_PICTURE_MOST);
        let shape = super::radio_col::decoded_picture(ui.ctx(), &path).map(|d| d.width() as f32 / d.height().max(1) as f32);
        match shape {
            Some(wide_per_tall) if (wide_per_tall - 1.0).abs() > SQUARE_WITHIN => {
                ui.horizontal(|ui| {
                    ui.add_space(m.marker_pad_x);
                    wide_picture(app, ui, inner, side, palette, &path);
                });
            }
            _ => {
                let (area, _) = ui.allocate_exact_size(Vec2::new(width, side), Sense::hover());
                let picture = Rect::from_min_size(egui::pos2(content_rect(area, m).left(), area.top()), Vec2::splat(side));
                picture_at(app, ui, picture, palette, &path, &show.title);
            }
        }
        ui.add_space(super::tracks::ALBUM_HEAD_UNDER);
        let here = app.playing_this_episode(&episode.id).then(|| app.player.position().as_secs_f64());
        let left = panel.kept.left(&episode.id);
        let heard = left.is_some_and(|l| l.done);
        let at = here.or(left.map(|l| l.at)).unwrap_or(0.0);
        let mut said: Vec<String> = Vec::new();
        if let Some(day) = local_day(&episode) {
            said.push(near_day(day, chrono::Local::now().date_naive()));
        }
        said.extend(time_said(heard, at, episode.seconds));
        let under_way = panel.fetching.as_ref().filter(|(e, ..)| e.id == episode.id).or(panel.keeping.as_ref().filter(|(e, ..)| e.id == episode.id));
        let marks = episode_marks(
            panel.kept.is_starred(&episode.id),
            under_way.map(|(_, _, _, (have, of))| (*have, *of)),
            crate::podcast::is_fetched(&episode.url),
            panel.kept.is_queued(&episode.id),
        );
        let lit = if panel.kept.is_archived(&episode.id) { palette.faint } else { palette.accent };
        if under_way.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(400));
        }
        let facts = said.join(crate::gui::text::dot());
        let mut runs: Vec<(&str, egui::Color32)> = Vec::new();
        if !facts.is_empty() {
            runs.push((facts.as_str(), palette.faint));
        }
        for mark in &marks {
            if !runs.is_empty() {
                runs.push((crate::gui::text::dot(), palette.faint));
            }
            runs.push((mark.as_str(), lit));
        }
        if !runs.is_empty() {
            say_runs(ui, width, &runs, Role::Label, m);
        }
        ui.add_space(BLOCK_AIR * 2.0);
        let mut hearing: Vec<Entry<Asked>> = Vec::new();
        let fetching = panel.fetching.as_ref().filter(|(e, ..)| e.id == episode.id);
        if let Some((_, _, _, (have, of))) = fetching {
            let how_far = if *of > 0 { format!("{} %", have * 100 / of) } else { format!("{:.1} mb", *have as f64 / 1_000_000.0) };
            hearing.push(Entry::Said(tr!("lade … {}", how_far)));
        } else if app.playing_this_episode(&episode.id) {
            let (word, _) = super::controls::play_word(app.player.state());
            hearing.push(Entry::Action(word.to_string(), Box::new(Asked::TogglePause)));
            hearing.push(Entry::Noted(tr!("einschlafen").to_string(), app.sleep_note(), Box::new(Asked::Sleep)));
        } else {
            let left = panel.kept.left(&episode.id).filter(|l| !l.done && l.at > 0.0);
            let play = Box::new(Asked::Play(episode.clone(), show.clone()));
            hearing.push(match left {
                Some(l) => Entry::Noted(tr!("weiter").to_string(), tr!("bei {}", text::duration(l.at as u64)), play),
                None => Entry::Action(tr!("abspielen").to_string(), play),
            });
            let queue = if panel.kept.is_queued(&episode.id) { tr!("aus der warteschlange") } else { tr!("in die warteschlange") };
            hearing.push(Entry::Action(queue.to_string(), Box::new(Asked::Queue(episode.clone(), show.clone()))));
        }
        let mut groups: Vec<(&str, Vec<Entry<Asked>>)> = vec![(tr!("hören"), hearing)];
        if fetching.is_none() {
            let mut file: Vec<Entry<Asked>> = Vec::new();
            if crate::podcast::is_fetched(&episode.url) {
                let size = std::fs::metadata(crate::podcast::cached(&episode.url)).map_or(0, |f| f.len());
                file.push(Entry::Noted(tr!("datei löschen").to_string(), weight(size), Box::new(Asked::Forget(episode.clone()))));
            } else if let Some(note) = app.keeping_note(&episode.id) {
                file.push(Entry::Noted(tr!("abbrechen").to_string(), note, Box::new(Asked::Forget(episode.clone()))));
            } else {
                file.push(Entry::Noted(tr!("herunterladen").to_string(), weight(episode.bytes), Box::new(Asked::FetchToKeep(vec![(episode.clone(), show.clone())]))));
            }
            groups.push((tr!("datei"), file));
        }
        let star = if panel.kept.is_starred(&episode.id) { tr!("nicht mehr merken") } else { tr!("merken|folge") };
        let archive = if panel.kept.is_archived(&episode.id) { tr!("zurückholen") } else { tr!("archivieren") };
        let heard = panel.kept.left(&episode.id).is_some_and(|l| l.done);
        let mark = if heard { tr!("als ungehört markieren") } else { tr!("als gehört markieren") };
        groups.push((
            tr!("liste"),
            vec![
                Entry::Action(star.to_string(), Box::new(Asked::Star(episode.clone(), show.clone()))),
                Entry::Action(archive.to_string(), Box::new(Asked::Archive(episode.clone()))),
                Entry::Action(mark.to_string(), Box::new(Asked::Heard(episode.clone(), !heard))),
                Entry::Action(tr!("teilen").to_string(), Box::new(Asked::Share(episode.clone(), show.clone()))),
            ],
        ));
        action_groups(ui, width, groups, m, palette, asked);
        let chapters: Vec<Chapter> = panel.chapters.as_ref().filter(|(id, _)| *id == episode.id).map(|(_, c)| c.clone()).unwrap_or_default();
        if !chapters.is_empty() {
            ui.add_space(BLOCK_AIR * 2.0);
            say(ui, width, tr!("kapitel"), Role::Label, palette.heading(), m);
            let now = app.playing_this_episode(&episode.id).then(|| app.player.position().as_secs_f64());
            let on_rule = now.and_then(|_| pointed_chapter(ui.ctx(), ON_THE_RULE));
            let mut here = None;
            for (i, chapter) in chapters.iter().enumerate() {
                let next = chapters.get(i + 1).map_or(f64::INFINITY, |c| c.start);
                let state = RowState { playing: now.is_some_and(|t| t >= chapter.start && t < next), pointed: on_rule == Some(i), ..Default::default() };
                let response = chapter_row(ui, egui::Id::unique(("podcast-chapter", i)), width, i + 1, &chapter.title, &text::duration(chapter.start as u64), state, m, palette);
                if response.hovered() {
                    here = Some(i);
                }
                if response.clicked() {
                    *asked = Some(Asked::Chapter(episode.clone(), show.clone(), chapter.start));
                }
            }
            if now.is_some() {
                point_at_chapter(ui.ctx(), IN_THE_LIST, here);
            }
        } else if panel.chapters_reading.as_ref().is_some_and(|(id, _)| *id == episode.id) {
            ui.add_space(BLOCK_AIR);
            say(ui, width, &format!("{}…", tr!("kapitel")), Role::Label, palette.faint, m);
        }
        if !episode.about.is_empty() {
            ui.add_space(BLOCK_AIR * 2.0);
            match marked_prose(ui, width, &episode.about, true, m, palette) {
                Some(crate::podcast::marks::Mark::At(at)) => *asked = Some(Asked::Chapter(episode.clone(), show.clone(), at)),
                Some(crate::podcast::marks::Mark::Link(url)) => {
                    crate::lastfm::open_in_browser(&url);
                }
                None => {}
            }
        }
        links_block(ui, width, &episode.links, m, palette);
        let inner = (width - m.marker_pad_x * 2.0).max(40.0);
        for url in &episode.images {
            crate::podcast::fetch_episode_art(url, &show.feed);
            let path = crate::podcast::episode_art_path(url);
            if path.is_file() {
                ui.add_space(BLOCK_AIR * 2.0);
                ui.horizontal(|ui| {
                    ui.add_space(m.marker_pad_x);
                    wide_picture(app, ui, inner, inner * PICTURE_MOST_TALL, palette, &path);
                });
            }
        }
    });
}

/// One chapter in the third column, numbered as a record's tracks are: its
/// number in the track list's number column — the same number the timeline
/// shows for it, and in the ink while the hand is on its stretch there, the
/// arrow before the one playing, its title, and where it starts at the end.
#[allow(clippy::too_many_arguments)]
fn chapter_row(ui: &mut Ui, id: egui::Id, width: f32, number: usize, title: &str, start: &str, state: RowState, m: Metrics, palette: &Palette) -> Response {
    use crate::gui::columns::TrackColumn;
    let (rect, mut response) = allocate_row(ui, width, m);
    let on = stop(ui, marker_rect(rect, m), &mut response, palette);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let plated = RowState { selected: on, focused: on, ..state };
    paint_hover(ui, rect, &response, plated, m, palette);
    let hovered = response.hovered() || state.pointed;
    let ground = behind(ui, plated, hovered, palette);
    let content = content_rect(rect, m);
    let secondary = state.secondary(palette);

    let column = TrackColumn::Number;
    let number_colour = if state.pointed { palette.ink } else { secondary };
    let g = text::line_within(ui, &number.to_string(), column.role(), number_colour, column.width());
    let x = if column.right_aligned() { content.left() + column.width() - g.size().x } else { content.left() };
    let y = text::beside_content(ui, &g, column.role(), rect.top(), m.row);
    ui.painter().galley(egui::pos2(x, y), g, palette.ink);
    let left = content.left() + column.width() + crate::gui::columns::number_gap(CELL_GAP);

    let g = text::line(ui, start, Role::FiguresLabel, secondary);
    let start_width = g.size().x;
    let y = text::beside_content(ui, &g, Role::FiguresLabel, rect.top(), m.row);
    ui.painter().galley(egui::pos2(content.right() - start_width, y), g, palette.ink);

    let cell = Rect::from_min_max(egui::pos2(left, content.top()), egui::pos2((content.right() - start_width - 12.0).max(left + 1.0), content.bottom()));
    let ink = eased_colour(ui, response.id, state.primary(palette));
    let lead = lead_arrow(ui, id, cell, text::row_line(ui, m.row, Role::Content), state.playing, ink);
    chosen_cell_text(ui, Rect::from_min_max(egui::pos2(cell.left() + lead, cell.top()), cell.max), id, title, state.role(), ink, hovered, state.selected, ground, m);
    response
}

/// How much of the ground lies over an archived episode's picture.
const ARCHIVED_VEIL: f32 = 0.6;

/// How far in from the picture's top right corner the plate stands, in
/// points.
const NEW_INSET: f32 = 2.0;

/// The word set closer than the small face's own tracking, which is for
/// heads standing alone: in a corner the letters want to hold together.
const NEW_TRACKING: f32 = 0.35;

/// The air round the word on its plate, the same on every side, in points.
const NEW_PLATE_PAD: f32 = 2.5;

/// The episode is new: „neu" in the ground on a small plate of the accent,
/// its corners the window's, tucked into the picture's top right corner. Cut
/// to the letters' ink, not their box, which keeps room below for a
/// descender the word has none of: the same air on all four sides.
fn new_mark(ui: &Ui, picture: Rect, palette: &Palette) {
    let painter = ui.painter().with_clip_rect(picture);
    let g = text::line_tracked(ui, tr!("neu"), Role::Label, palette.ground, -Role::Label.tracking() * (1.0 - NEW_TRACKING));
    let size = text::ink_size(&g) + Vec2::splat(NEW_PLATE_PAD * 2.0);
    let plate = Rect::from_min_size(egui::pos2(picture.right() - NEW_INSET - size.x, picture.top() + NEW_INSET), size);
    let corner = f32::from(MARKER_RADIUS) * 0.6;
    painter.rect_filled(plate, corner, palette.accent);
    painter.rect_stroke(
        plate,
        corner,
        egui::Stroke::new(1.0 / ui.ctx().pixels_per_point(), palette.ground),
        egui::StrokeKind::Inside,
    );
    painter.galley(text::ink_centred(&g, plate), g, palette.ground);
}

/// How long ago an episode came out, for the heads over the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Age {
    /// Begun and not finished — „offen" only.
    Begun,
    Today,
    ThisWeek,
    Older,
}

impl Age {
    /// Today, in the last seven days, or before; one without a day is older.
    fn of(episode: &Episode, today: chrono::NaiveDate) -> Age {
        let Some(day) = local_day(episode) else {
            return Age::Older;
        };
        if day >= today {
            Age::Today
        } else if day > today - chrono::Days::new(7) {
            Age::ThisWeek
        } else {
            Age::Older
        }
    }

    fn said(self) -> &'static str {
        match self {
            Age::Begun => tr!("angefangen"),
            Age::Today => tr!("heute"),
            Age::ThisWeek => tr!("diese woche"),
            Age::Older => tr!("älter"),
        }
    }
}

/// How tall an episode's row is: the room of its three lines, the side of its
/// picture, and the row's whole height.
fn episode_row_measure(ui: &Ui, with_show: bool, m: Metrics) -> EpisodeLines {
    let small = text::SMALL_LINE;
    let step = m.row * crate::gui::theme::head_line();
    let to_show = step;
    let big_lines = if with_show { 2.0 } else { 1.0 };
    let to_facts = text::row_line(ui, m.row, Role::Content) + step * big_lines - text::row_line(ui, small, Role::Content);
    let words = to_facts + small * 2.0;
    let side = (words * EPISODE_PICTURE).round();
    EpisodeLines { side, height: side + m.marker_pad_x * 2.0 + m.marker_inset_y * 2.0, to_show, to_facts }
}

/// Where an episode's lines stand in its row — see [`episode_row_measure`].
#[derive(Clone, Copy)]
struct EpisodeLines {
    /// The picture's side.
    side: f32,
    /// The whole row.
    height: f32,
    /// From the title's row down to the podcast's.
    to_show: f32,
    /// From the title's row down to the day's.
    to_facts: f32,
}

/// One episode in the second column, set as a record's head is in the track
/// list: its podcast's picture small, and beside it the title in the bold face
/// and its facts under it in the second tone, with air round them. A click
/// looks at it, a double click plays it.
#[allow(clippy::too_many_arguments)]
fn episode_row(
    app: &GuiApp,
    ui: &mut Ui,
    id: egui::Id,
    width: f32,
    title: &str,
    show_name: Option<&str>,
    facts: &str,
    heard: &str,
    starred: bool,
    show: &Show,
    art: &std::path::Path,
    new: bool,
    fetched: bool,
    offer: &str,
    heard_share: Option<f32>,
    state: RowState,
    m: Metrics,
    palette: &Palette,
) -> (Response, bool) {
    let pad = m.marker_pad_x;
    let lines = episode_row_measure(ui, show_name.is_some(), m);
    let EpisodeLines { side, height, to_show, to_facts } = lines;
    let small = text::SMALL_LINE;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    if !ui.is_rect_visible(rect) {
        return (response, false);
    }
    let response = response.on_hover_cursor(egui::CursorIcon::Default);
    let plate = Rect::from_min_size(rect.min, Vec2::new(rect.width(), height - m.marker_inset_y * 2.0));
    let active = response.hovered();
    let plated = state.selected && state.focused;
    let ground = if plated {
        marker_colour(palette)
    } else if active {
        hover_colour(ui, palette)
    } else {
        palette.ground
    };
    let shown = ui.ctx().animate_bool_with_time(response.id.with("plate"), plated, HOVER_FADE);
    let corner = crate::gui::theme::ROW_RADIUS;
    if active && !plated {
        ui.painter().rect_filled(plate, corner, ground);
    }
    if shown > 0.0 {
        ui.painter().rect_filled(plate, corner, marker_colour(palette).gamma_multiply(shown));
    }
    let content = content_rect(rect, m);
    let picture = Rect::from_min_size(egui::pos2(content.left(), rect.top() + pad), Vec2::splat(side));
    let x_top = text::row_line(ui, m.row, Role::Content) - text::x_rise(ui, Role::ContentBold);
    let last_baseline = to_facts + small + text::row_line(ui, small, Role::Content);
    let top = text::optically_beside(picture.top(), picture.bottom(), x_top, last_baseline);
    match heard_share {
        Some(share) => {
            picture_top(app, ui, picture, side - HEARD_ROOM, palette, art, &show.title);
            heard_line(ui, picture.left(), picture.bottom() - super::RULE_THIN, side, share, palette);
        }
        None => picture_at(app, ui, picture, palette, art, &show.title),
    }
    if state.spent {
        ui.painter().rect_filled(picture.expand(0.5), MARKER_RADIUS, ground.gamma_multiply(ARCHIVED_VEIL));
    }
    let left = picture.right() + ALBUM_HEAD_GAP;
    let mut room = (content.right() - left).max(1.0);
    let mut on_word = false;
    if active && !offer.is_empty() {
        let probe = text::line(ui, offer, Role::Label, palette.mid);
        let word_width = probe.size().x;
        let inset = m.marker_pad_x;
        let cell = Rect::from_min_size(egui::pos2(plate.right() - inset - word_width, plate.top()), Vec2::new(word_width, m.row));
        on_word = response.hover_pos().is_some_and(|at| at.x >= cell.left() - 6.0 && at.y <= cell.bottom());
        if on_word {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let colour = if on_word { palette.ink } else { palette.mid };
        let g = text::line(ui, offer, Role::Label, colour);
        let y = text::on_line(&g, plate.top(), inset + text::tall_rise(ui, Role::Label));
        ui.painter().galley(egui::pos2(cell.left(), y), g, colour);
        room = (room.min(cell.left() - left) - 12.0).max(1.0);
    }
    if new {
        new_mark(ui, picture, palette);
    }
    let (title_colour, facts_colour) = if state.playing {
        (palette.accent, palette.mid)
    } else if state.spent {
        (palette.faint, palette.faint)
    } else if state.muted {
        (palette.mid, palette.faint)
    } else {
        (palette.ink, state.secondary(palette))
    };
    let title_colour = eased_colour(ui, response.id, title_colour);
    let facts_room = (content.right() - left).max(1.0);
    let title_cell = Rect::from_min_size(egui::pos2(left, top), Vec2::new(room, m.row));
    let lead = lead_arrow(ui, id, title_cell, text::row_line(ui, m.row, Role::Content), state.playing, title_colour);
    let title_cell = Rect::from_min_max(egui::pos2(title_cell.left() + lead, title_cell.top()), title_cell.max);
    cell_text(ui, title_cell, id.with(0), title, Role::ContentBold, title_colour, active, ground, m);
    if let Some(name) = show_name {
        let show_cell = Rect::from_min_size(egui::pos2(left, top + to_show), Vec2::new(facts_room, m.row));
        let show_colour = if state.spent { palette.faint } else { palette.mid };
        cell_text(ui, show_cell, id.with(3), name, Role::Content, show_colour, active, ground, m);
    }
    let facts_cell = Rect::from_min_size(egui::pos2(left, top + to_facts), Vec2::new(facts_room, small));
    cell_text(ui, facts_cell, id.with(1), facts, Role::Label, facts_colour, active, ground, m);
    let mut x = left;
    let third = top + to_facts + small;
    for (on, word) in [(starred, tr!("gemerkt|folge"))] {
        if !on {
            continue;
        }
        let y = text::on_line(&text::line(ui, word, Role::Label, palette.accent), third, text::row_line(ui, small, Role::Content));
        let g = text::line(ui, word, Role::Label, palette.accent);
        let wide = g.size().x;
        ui.painter().galley(egui::pos2(x, y), g, palette.accent);
        let dot = text::line(ui, crate::gui::text::dot(), Role::Label, facts_colour);
        let dot_wide = dot.size().x;
        ui.painter().galley(egui::pos2(x + wide, y), dot, facts_colour);
        x += wide + dot_wide;
    }
    if fetched {
        let g = text::line(ui, &format!("{} · ", tr!("heruntergeladen")), Role::Label, palette.accent);
        let wide = g.size().x;
        let y = text::on_line(&g, third, text::row_line(ui, small, Role::Content));
        let word = text::line(ui, tr!("heruntergeladen"), Role::Label, palette.accent);
        ui.painter().galley(egui::pos2(x, y), word, palette.accent);
        let dot_x = x + text::line(ui, tr!("heruntergeladen"), Role::Label, palette.accent).size().x;
        let dot = text::line(ui, crate::gui::text::dot(), Role::Label, facts_colour);
        ui.painter().galley(egui::pos2(dot_x, y), dot, facts_colour);
        x += wide;
    }
    let cell = Rect::from_min_max(egui::pos2(x, third), egui::pos2(left + facts_room, third + small));
    cell_text(ui, cell, id.with(2), heard, Role::Label, facts_colour, active, ground, m);
    let word_clicked = on_word && response.clicked();
    (response, word_clicked)
}

/// How much taller an episode's picture is than its three lines.
const EPISODE_PICTURE: f32 = 1.12;

/// What a picture gives up at its foot for the line of how far its episode
/// was heard: the line and the air between the two.
const HEARD_ROOM: f32 = 6.0;

/// How far an episode was heard, `share` of it: a line as thick as the
/// timeline at rest and `width` long, from `left` at `top` — the whole of it
/// in the rule's tone, what was heard over it in the second tone, with a
/// straight end where it stands, as the timeline's hand has. Only the line
/// itself is round.
fn heard_line(ui: &Ui, left: f32, top: f32, width: f32, share: f32, palette: &Palette) {
    let thick = super::RULE_THIN;
    let line = Rect::from_min_size(egui::pos2(left, top), Vec2::new(width, thick));
    let round = (thick / 2.0).round() as u8;
    ui.painter().rect_filled(line, round, palette.rule);
    let ppp = ui.ctx().pixels_per_point();
    let heard = ((width * share.clamp(0.0, 1.0)) * ppp).round() / ppp;
    let heard = heard.max(thick);
    let corners = if heard >= width - round as f32 {
        egui::CornerRadius::same(round)
    } else {
        egui::CornerRadius { nw: round, sw: round, ne: 0, se: 0 }
    };
    ui.painter().rect_filled(Rect::from_min_size(line.min, Vec2::new(heard, thick)), corners, palette.mid);
}

/// How much of an episode was heard, for the line under its picture: begun
/// or playing, not yet heard to its end and not archived, with a length
/// known; `here` where it plays now, else where it was left.
fn heard_share(here: Option<f64>, left: Option<&crate::podcast::Left>, seconds: Option<u64>, archived: bool) -> Option<f32> {
    let length = seconds.filter(|&s| s > 0)? as f64;
    if archived || left.is_some_and(|l| l.done) {
        return None;
    }
    let at = here.or(left.map(|l| l.at).filter(|&at| at > 0.0))?;
    Some((at / length).clamp(0.0, 1.0) as f32)
}

/// The day an episode came out, as the window writes days.
///
/// From the date read once with the feed, not from its words on every frame.
fn day_of(episode: &Episode) -> Option<String> {
    let day = local_day(episode)?;
    let today = chrono::Local::now().date_naive();
    Some(said_day(day, today))
}

/// A day as the episodes say it: „heute" and „gestern" in words, from the
/// day before that on as a date.
fn said_day(day: chrono::NaiveDate, today: chrono::NaiveDate) -> String {
    match (today - day).num_days() {
        0 => tr!("heute").to_string(),
        1 => tr!("gestern").to_string(),
        _ => day.format("%d.%m.%Y").to_string(),
    }
}

/// The day an episode came out, where the window is.
fn local_day(episode: &Episode) -> Option<chrono::NaiveDate> {
    let at = crate::podcast::when(episode);
    (at > 0).then(|| chrono::DateTime::from_timestamp(at, 0)).flatten().map(|d| d.with_timezone(&chrono::Local).date_naive())
}

/// What an episode's page is headed with, the longest first: its place in
/// the podcast where the feed counts them and whose it is; then the
/// podcast's name alone.
fn episode_heads(season: Option<u32>, number: Option<u32>, show: &str) -> Vec<String> {
    let whose = match (season, number) {
        (Some(season), Some(number)) => tr!("staffel {}, folge {} von {}", season, number, show),
        (None, Some(number)) => tr!("folge {} von {}", number, show),
        _ => tr!("folge von {}", show),
    };
    vec![whose, show.to_string()]
}

/// A day as an episode's page says it: „heute" and „gestern" in words, from
/// the day before that on short — „16. dez".
fn near_day(day: chrono::NaiveDate, today: chrono::NaiveDate) -> String {
    match (today - day).num_days() {
        0 => tr!("heute").to_string(),
        1 => tr!("gestern").to_string(),
        _ => short_day(day, today),
    }
}

/// How long an episode is, until it is begun; then how much is left; where
/// its length is not known, where it was left off; heard, that it was.
fn time_said(heard: bool, at: f64, seconds: Option<u64>) -> Option<String> {
    if heard {
        return Some(tr!("fertig gehört").to_string());
    }
    if at > 0.0 {
        return Some(match seconds {
            Some(length) if length as f64 > at => tr!("noch {}", spoken(length as f64 - at)),
            _ => tr!("bei {}", text::duration(at as u64)),
        });
    }
    seconds.map(|s| spoken(s as f64))
}

/// How large a file is, as one says it beside its word: „840 kb", „4.2 mb",
/// whole megabytes from ten on, „1.3 gb" — nothing where it is not known.
fn weight(bytes: u64) -> String {
    match bytes {
        0 => String::new(),
        1..1_000_000 => format!("{} kb", (bytes as f64 / 1000.0).round().max(1.0)),
        9_950_000..999_500_000 => format!("{} mb", (bytes as f64 / 1_000_000.0).round()),
        1_000_000..1_000_000_000 => format!("{:.1} mb", bytes as f64 / 1_000_000.0),
        _ => format!("{:.1} gb", bytes as f64 / 1_000_000_000.0),
    }
}

/// A length as one says it: whole minutes, at least one — „50 min" —, from
/// the hour on in hours and minutes — „1 std 12 min".
pub(super) fn spoken(seconds: f64) -> String {
    let all = ((seconds.clamp(0.0, 9_999_999.0) / 60.0).round() as u64).max(1);
    match (all / 60, all % 60) {
        (0, minutes) => tr!("{} min", minutes),
        (hours, 0) => tr!("{} std", hours),
        (hours, minutes) => tr!("{} std {} min", hours, minutes),
    }
}

/// The marks an episode's page shows in the accent, as the lists do:
/// bookmarked; being downloaded, how far, or downloaded; in the queue.
fn episode_marks(starred: bool, under_way: Option<(u64, u64)>, fetched: bool, queued: bool) -> Vec<String> {
    let mut marks = Vec::new();
    if starred {
        marks.push(tr!("gemerkt|folge").to_string());
    }
    if let Some((have, of)) = under_way {
        let how_far = match (have * 100).checked_div(of) {
            Some(percent) => format!("{percent} %"),
            None => format!("{:.1} mb", have as f64 / 1_000_000.0),
        };
        marks.push(tr!("lädt {}", how_far));
    } else if fetched {
        marks.push(tr!("geladen").to_string());
    }
    if queued {
        marks.push(tr!("eingereiht").to_string());
    }
    marks
}

/// A day as a head writes it, short and in words: „16. dez", the year after
/// it only when it is another — „3. dez 2025".
pub(super) fn short_day(day: chrono::NaiveDate, today: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let n = day.day();
    let said = match day.month() {
        1 => tr!("{}. jan", n),
        2 => tr!("{}. feb", n),
        3 => tr!("{}. mär", n),
        4 => tr!("{}. apr", n),
        5 => tr!("{}. mai", n),
        6 => tr!("{}. jun", n),
        7 => tr!("{}. jul", n),
        8 => tr!("{}. aug", n),
        9 => tr!("{}. sep", n),
        10 => tr!("{}. okt", n),
        11 => tr!("{}. nov", n),
        _ => tr!("{}. dez", n),
    };
    if day.year() == today.year() {
        said
    } else {
        format!("{} {}", said, day.year())
    }
}

/// One line of a group on an episode's page: something it does, or how
/// something stands.
pub(super) enum Entry<T> {
    Action(String, Box<T>),
    /// An action with a note after it, small: how long, how far.
    Noted(String, String, Box<T>),
    Said(String),
}

/// Groups of actions under small heads, side by side, each its own column
/// of words one under another, as wide as its longest word and a share of
/// what is left; one group under another where they do not all fit.
pub(super) fn action_groups<T>(ui: &mut Ui, width: f32, groups: Vec<(&str, Vec<Entry<T>>)>, m: Metrics, palette: &Palette, asked: &mut Option<T>) {
    let wants: Vec<f32> = groups
        .iter()
        .map(|(head, entries)| {
            let words = entries.iter().map(|entry| match entry {
                Entry::Action(word, _) => text::line(ui, word, Role::Content, palette.mid).size().x,
                Entry::Noted(word, note, _) => {
                    let note = if note.is_empty() { 0.0 } else { text::line(ui, note, Role::Label, palette.faint).size().x + super::rows::MARK_GAP };
                    text::line(ui, word, Role::Content, palette.mid).size().x + note
                }
                Entry::Said(said) => text::line(ui, said, Role::Label, palette.mid).size().x,
            });
            words.chain([text::line(ui, head, Role::Label, palette.mid).size().x]).fold(0.0, f32::max) + 2.0 * m.marker_pad_x
        })
        .collect();
    let draw = |ui: &mut Ui, w: f32, head: &str, entries: Vec<Entry<T>>, asked: &mut Option<T>| {
        say(ui, w, head, Role::Label, palette.heading(), m);
        for entry in entries {
            match entry {
                Entry::Action(word, does) => {
                    if device_action(ui, w, &word, m, palette) {
                        *asked = Some(*does);
                    }
                }
                Entry::Noted(word, note, does) => {
                    if device_action_noted(ui, w, &word, &note, m, palette) {
                        *asked = Some(*does);
                    }
                }
                Entry::Said(said) => say(ui, w, &said, Role::Label, palette.accent, m),
            }
        }
    };
    let count = wants.len().max(1) as f32;
    let widest = wants.iter().copied().fold(0.0, f32::max);
    if widest * count + CELL_GAP * (count - 1.0) <= width {
        let w = (width / count).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (head, entries) in groups {
                ui.allocate_ui_with_layout(Vec2::new(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| draw(ui, w, head, entries, asked));
            }
        });
    } else if groups.len() > 2 && widest * 2.0 + CELL_GAP <= width {
        let w = (width / 2.0).floor();
        let mut groups = groups;
        let last = groups.pop();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(Vec2::new(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                for (i, (head, entries)) in groups.into_iter().enumerate() {
                    if i > 0 {
                        ui.add_space(BLOCK_AIR * 2.0);
                    }
                    draw(ui, w, head, entries, asked);
                }
            });
            if let Some((head, entries)) = last {
                ui.allocate_ui_with_layout(Vec2::new(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| draw(ui, w, head, entries, asked));
            }
        });
    } else {
        for (i, (head, entries)) in groups.into_iter().enumerate() {
            if i > 0 {
                ui.add_space(BLOCK_AIR * 2.0);
            }
            draw(ui, width, head, entries, asked);
        }
    }
}

/// A title — wrapped where it is long —, a name under it in the plain cut
/// and the second tone, and facts under that small and faint: each line a
/// heading's step under the one before, baseline to baseline, as a record's
/// head sets its title, artist and facts.
fn title_lines(ui: &mut Ui, width: f32, title: &str, name: &str, facts: &str, m: Metrics, palette: &Palette) {
    let room = (width - m.marker_pad_x * 2.0).max(60.0);
    let step = m.row * crate::gui::theme::head_line();
    let title = text::paragraph(ui, title, Role::ContentBold, palette.ink, room);
    let name = (!name.is_empty()).then(|| text::line_within(ui, name, Role::Content, palette.mid, room));
    let facts = (!facts.is_empty()).then(|| text::line_within(ui, facts, Role::Label, palette.faint, room));
    let first = text::row_line(ui, m.row, Role::Content);
    let title_base = first + text::last_baseline(&title) - text::baseline(&title);
    let name_base = title_base + step;
    let facts_base = if name.is_some() { name_base + step } else { name_base };
    let bottom = match (&name, &facts) {
        (_, Some(f)) => facts_base - text::baseline(f) + f.size().y,
        (Some(n), None) => name_base - text::baseline(n) + n.size().y,
        (None, None) => title_base - text::baseline(&title) + title.size().y,
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, bottom.max(m.row)), Sense::hover());
    let left = content_rect(rect, m).left();
    ui.painter().galley(egui::pos2(left, rect.top() + first - text::baseline(&title)), title, palette.ink);
    if let Some(n) = name {
        ui.painter().galley(egui::pos2(left, rect.top() + name_base - text::baseline(&n)), n, palette.mid);
    }
    if let Some(f) = facts {
        ui.painter().galley(egui::pos2(left, rect.top() + facts_base - text::baseline(&f)), f, palette.faint);
    }
}

/// What an episode says about itself, as prose, with what can be clicked in
/// it — the times its notes give and the addresses they name — in the second
/// tone, the ink and a hand under the pointer, as every action is; what is
/// clicked is handed back.
fn marked_prose(ui: &mut Ui, width: f32, text: &str, times: bool, m: Metrics, palette: &Palette) -> Option<crate::podcast::marks::Mark> {
    use crate::podcast::marks::{marks_in, Mark};
    let marks: Vec<_> = marks_in(text).into_iter().filter(|(_, mark)| times || matches!(mark, Mark::Link(_))).collect();
    let mut parts: Vec<(&str, Option<Mark>)> = Vec::new();
    let mut at = 0;
    for (range, mark) in marks {
        if range.start > at {
            parts.push((&text[at..range.start], None));
        }
        parts.push((&text[range.clone()], Some(mark)));
        at = range.end;
    }
    if at < text.len() {
        parts.push((&text[at..], None));
    }
    let room = (width - m.marker_pad_x * 2.0).max(60.0);
    let lay = |ui: &Ui, lit: Option<usize>| {
        let coloured: Vec<(&str, Color32)> = parts
            .iter()
            .enumerate()
            .map(|(i, (words, mark))| {
                let colour = match mark {
                    None => palette.ink,
                    Some(_) if lit == Some(i) => palette.ink,
                    Some(_) => palette.mid,
                };
                (*words, colour)
            })
            .collect();
        text::prose_parts(ui, &coloured, Role::Content, room)
    };
    let (galley, ranges) = lay(ui, None);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, galley.size().y + 4.0), Sense::click());
    let origin = egui::pos2(rect.left() + m.marker_pad_x, rect.top() + 2.0);
    let under = response.hover_pos().and_then(|p| {
        let local = p - origin;
        let near = galley.cursor_from_pos(local).index.0;
        [near, near.saturating_sub(1)].into_iter().find(|&i| {
            let from = galley.pos_from_cursor(egui::text::CCursor::new(i));
            let to = galley.pos_from_cursor(egui::text::CCursor::new(i + 1));
            from.min.y == to.min.y && (from.min.x..=to.min.x).contains(&local.x) && (from.min.y..=from.max.y).contains(&local.y)
        })
    });
    let lit = under.and_then(|i| ranges.iter().position(|r| r.contains(&i))).filter(|&k| parts[k].1.is_some());
    if lit.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let mut on = None;
    for (k, range) in ranges.iter().enumerate().filter(|(k, _)| parts[*k].1.is_some()) {
        let from = galley.pos_from_cursor(egui::text::CCursor::new(range.start));
        let to = galley.pos_from_cursor(egui::text::CCursor::new(range.end));
        let right = if to.min.y == from.min.y { to.min.x } else { galley.size().x.max(from.min.x) };
        let words = Rect::from_min_max(origin + from.min.to_vec2(), origin + egui::vec2(right, from.max.y));
        let plate = words.expand2(Vec2::new(m.marker_pad_x / 2.0, 0.0));
        let stood = stood(ui, plate, plate, palette);
        if stood.act {
            return parts[k].1.clone();
        }
        if stood.on {
            on = Some(k);
        }
    }
    let galley = if lit.or(on).is_some() { lay(ui, lit.or(on)).0 } else { galley };
    ui.painter().galley(origin, galley, palette.ink);
    if response.clicked() {
        return lit.and_then(|k| parts[k].1.clone());
    }
    None
}

#[cfg(test)]
mod day_tests {
    #[test]
    fn today_and_yesterday_are_said_in_words() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 23).unwrap();
        assert_eq!(super::said_day(today, today), "heute");
        assert_eq!(super::said_day(today.pred_opt().unwrap(), today), "gestern");
        assert_eq!(super::said_day(chrono::NaiveDate::from_ymd_opt(2026, 11, 21).unwrap(), today), "21.11.2026");
    }

    #[test]
    fn an_episode_is_headed_by_its_place_and_its_podcast() {
        let show = "the vergecast";
        assert_eq!(super::episode_heads(None, Some(233), show), ["folge 233 von the vergecast", "the vergecast"]);
        assert_eq!(super::episode_heads(None, None, show), ["folge von the vergecast", "the vergecast"]);
        assert_eq!(super::episode_heads(Some(2), Some(5), show), ["staffel 2, folge 5 von the vergecast", "the vergecast"]);
    }

    #[test]
    fn under_the_picture_the_day_is_short_and_the_year_only_when_another() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
        assert_eq!(super::near_day(today, today), "heute");
        assert_eq!(super::near_day(today.pred_opt().unwrap(), today), "gestern");
        assert_eq!(super::near_day(chrono::NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(), today), "9. dez");
        assert_eq!(super::near_day(chrono::NaiveDate::from_ymd_opt(2025, 3, 3).unwrap(), today), "3. mär 2025");
    }

    #[test]
    fn the_time_says_how_long_then_how_much_is_left() {
        assert_eq!(super::time_said(false, 0.0, Some(50 * 60 + 6)).as_deref(), Some("50 min"));
        assert_eq!(super::time_said(false, 0.0, Some(72 * 60)).as_deref(), Some("1 std 12 min"));
        assert_eq!(super::time_said(false, 0.0, Some(120 * 60)).as_deref(), Some("2 std"));
        assert_eq!(super::time_said(false, 0.0, Some(20)).as_deref(), Some("1 min"));
        assert_eq!(super::time_said(false, 18.0 * 60.0, Some(50 * 60)).as_deref(), Some("noch 32 min"));
        assert_eq!(super::time_said(false, 218.0, None).as_deref(), Some("bei 3:38"));
        assert_eq!(super::time_said(true, 600.0, Some(3000)).as_deref(), Some("fertig gehört"));
        assert_eq!(super::time_said(false, 0.0, None), None);
    }

    #[test]
    fn a_file_says_how_large_it_is_roughly() {
        assert_eq!(super::weight(0), "");
        assert_eq!(super::weight(400), "1 kb");
        assert_eq!(super::weight(840_000), "840 kb");
        assert_eq!(super::weight(4_240_000), "4.2 mb");
        assert_eq!(super::weight(48_700_000), "49 mb");
        assert_eq!(super::weight(1_340_000_000), "1.3 gb");
    }

    #[test]
    fn the_line_shows_only_what_is_begun_and_not_done() {
        let left = |at: f64, done: bool| crate::podcast::Left { id: "a".into(), at, done };
        assert_eq!(super::heard_share(None, None, Some(600), false), None);
        assert_eq!(super::heard_share(None, Some(&left(150.0, false)), Some(600), false), Some(0.25));
        assert_eq!(super::heard_share(None, Some(&left(150.0, true)), Some(600), false), None);
        assert_eq!(super::heard_share(None, Some(&left(150.0, false)), Some(600), true), None);
        assert_eq!(super::heard_share(None, Some(&left(150.0, false)), None, false), None);
        assert_eq!(super::heard_share(Some(0.0), None, Some(600), false), Some(0.0));
        assert_eq!(super::heard_share(Some(300.0), Some(&left(150.0, false)), Some(600), false), Some(0.5));
        assert_eq!(super::heard_share(Some(900.0), None, Some(600), false), Some(1.0));
    }

    #[test]
    fn the_marks_say_bookmarked_downloaded_and_queued() {
        assert_eq!(super::episode_marks(true, None, true, true), ["gemerkt", "geladen", "eingereiht"]);
        assert_eq!(super::episode_marks(false, Some((25, 100)), false, false), ["lädt 25 %"]);
        assert!(super::episode_marks(false, None, false, false).is_empty());
    }
}

#[cfg(test)]
mod width_tests {
    use super::*;

    const GAP: f32 = 40.0;

    fn row(slid: [f32; 4]) -> Vec<Standing> {
        slid.into_iter().enumerate().filter(|(_, slid)| *slid > 0.0).map(|(place, slid)| Standing { place, slid }).collect()
    }

    /// The rooms and the gaps that come with the columns fill the row.
    fn fills(row: &[Standing], shares: &[f32], full: f32) -> Vec<(f32, f32)> {
        let rooms = podcast_room(row, shares, full, GAP);
        let gaps = GAP * (row.iter().map(|c| c.slid).sum::<f32>() - 1.0);
        let all: f32 = rooms.iter().map(|r| r.0).sum();
        assert!((all + gaps - full).abs() < 0.1, "{row:?} {rooms:?}");
        rooms
    }

    #[test]
    fn the_columns_there_share_the_row_alike() {
        for slid in [[1.0, 1.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0]] {
            let row = row(slid);
            let rooms = fills(&row, &[], 1200.0);
            assert!(rooms.iter().all(|r| (r.0 - rooms[0].0).abs() < 0.01 && r.0 == r.1));
        }
    }

    #[test]
    fn a_column_comes_in_without_a_jump() {
        for shares in [vec![], vec![0.2, 0.45]] {
            let mut last: Option<Vec<f32>> = None;
            for step in 0..=100 {
                let t = step as f32 / 100.0;
                let mut now: Vec<f32> = fills(&row([1.0, 1.0, t, 1.0]), &shares, 1400.0).iter().map(|r| r.0).collect();
                if step == 0 {
                    now.insert(2, 0.0);
                }
                if let Some(last) = &last {
                    assert!(now.iter().zip(last).all(|(a, b)| (a - b).abs() < 12.0), "{step}: {last:?} {now:?}");
                }
                last = Some(now);
            }
        }
    }

    #[test]
    fn a_width_dragged_stays_and_gives_way_where_there_is_no_room() {
        let two = podcast_widths(&[0, 1], &[0.3], 1000.0, GAP);
        assert_eq!(two, [300.0, 660.0]);
        let least = crate::gui::theme::MIN_NAME_COLUMN;
        let four = podcast_widths(&[0, 1, 2, 3], &[0.0, 0.8], 1200.0, GAP);
        assert!(four.iter().all(|w| *w >= least - 0.01), "{four:?}");
        assert!((four.iter().sum::<f32>() + 3.0 * GAP - 1200.0).abs() < 0.1, "{four:?}");
    }
}
