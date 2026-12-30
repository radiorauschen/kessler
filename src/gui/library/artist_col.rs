//! The artist's column — see [`crate::gui::artist`] for its state.

use super::*;
use crate::gui::app::Beside;

/// What is known about the artist being looked at — see [`crate::gui::artist`].
///
/// From the top: their picture, the few facts that place them, a paragraph
/// about them, what the person wrote themselves, who they are like — those
/// in the library a click away — and where to read further. At the foot, the
/// three things to do about it: write in what is missing, search again, and
/// choose a picture.
pub(super) fn artist_column(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) -> Rect {
    app.follow_the_artist();
    let top = ui.cursor().min;
    let height = ui.available_height();
    let mut close = false;
    let mut look = false;
    let mut edit = false;
    let mut open_url: Option<String> = None;
    let mut go_to: Option<usize> = None;
    let mut copied: Option<String> = None;
    let mut visit: Option<String> = None;
    let mut back = false;
    let mut to_gaps = false;

    ui.allocate_ui(Vec2::new(width, height), |ui| {
        ui.set_width(width);
        ui.vertical(|ui| {
            let name = app.artist.name.clone();
            if side_heading(app, ui, Beside::Side(crate::gui::Fourth::Artist), tr!("informationen"), "", None, 0.0, m, palette).clicked() {
                close = true;
            }
            ui.add_space(HEAD_AIR);
            if let Some(before) = app.artist_trail.last() {
                if device_action(ui, width, &tr!("← {}", before), m, palette) {
                    back = true;
                }
            } else if app.gaps.came_from && device_action(ui, width, &tr!("← {}", tr!("andere künstler:innen")), m, palette) {
                to_gaps = true;
            }
            let Some(name) = name else {
                say(ui, width, tr!("niemand ausgewählt"), Role::Content, palette.faint, m);
                return;
            };
            head_paragraph(ui, width, &name, Role::Content, palette.ink, m);
            ui.add_space(BLOCK_AIR);
            if app.artist_form.is_some() {
                artist_form(app, ui, m, palette, width);
                return;
            }
            let key = app.artist.key;
            let looking = app.artist.looking_for(key);
            let info = app.artist.info.clone().unwrap_or_default();

            let shows = {
                let ui = &app.config.ui;
                (ui.info_picture, ui.info_facts, ui.info_wikipedia, ui.info_library, ui.info_ties, ui.info_similar)
            };
            let (show_picture, show_facts, show_wikipedia, show_library, show_ties, show_similar) = shows;
            scrolled(ui, "artist", palette, |ui| {
                let full = artist_full_picture(app);
                if show_picture {
                    let inner = (width - m.marker_pad_x * 2.0).max(40.0);
                    if let Some(path) = &full {
                        ui.horizontal(|ui| {
                            ui.add_space(m.marker_pad_x);
                            super::radio_col::wide_picture(app, ui, inner, inner * INFO_PICTURE_MOST_TALL, palette, path);
                        });
                    } else {
                        let side = picture_side(inner);
                        let (area, _) = ui.allocate_exact_size(Vec2::new(width, side), Sense::hover());
                        let rect = Rect::from_min_size(
                            egui::pos2(content_rect(area, m).left(), area.top()),
                            Vec2::splat(side),
                        );
                        artist_picture(app, ui, rect, palette, &name);
                    }
                    let (facts, style) = facts_lines(&info, false);
                    let has_facts = show_facts && !(facts.is_empty() && style.is_empty());
                    ui.add_space(if has_facts { BLOCK_AIR } else { BLOCK_AIR * 2.0 });
                }

                let fact = |ui: &mut Ui, label: &str, value: &str| {
                    if !value.trim().is_empty() {
                        device_fact(ui, width, label, value, palette.ink, m, palette);
                    }
                };
                if show_facts {
                    let paragraph = show_wikipedia && !info.found.about_in(crate::lang::current().key()).0.is_empty();
                    let (facts, style) = facts_lines(&info, !paragraph);
                    if !facts.is_empty() {
                        prose(ui, width, &facts, Role::Content, palette.ink, m);
                    }
                    if !style.is_empty() {
                        prose(ui, width, &style, Role::Label, palette.faint, m);
                    }
                }

                let shown_for = std::time::Duration::from_secs(crate::gui::artist::TROUBLE_SECS);
                let trouble = app
                    .artist
                    .trouble
                    .as_ref()
                    .filter(|(k, _, at)| *k == key && at.elapsed() < shown_for);
                if let Some((_, _, at)) = trouble {
                    ui.ctx().request_repaint_after(shown_for.saturating_sub(at.elapsed()));
                }
                if looking {
                    ui.add_space(BLOCK_AIR);
                    let dots = ".".repeat(1 + (ui.input(|i| i.time) / 0.4) as usize % 3);
                    say(ui, width, &format!("{}{}", tr!("lade informationen"), dots), Role::Label, palette.faint, m);
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                } else if let Some((_, why, _)) = trouble {
                    ui.add_space(BLOCK_AIR);
                    prose(ui, width, why, Role::Label, palette.faint, m);
                } else if !info.looked_up.is_empty() && !info.recognised && info.own.is_empty() {
                    ui.add_space(BLOCK_AIR);
                    prose(
                        ui,
                        width,
                        tr!("nichts gefunden — unter „bearbeiten“ lässt sich selbst eintragen, was man weiss"),
                        Role::Label,
                        palette.faint,
                        m,
                    );
                }

                let (about, from, other) = info.found.about_in(crate::lang::current().key());
                let waiting = looking && other.is_some();
                if show_wikipedia && !about.is_empty() && !waiting {
                    ui.add_space(BLOCK_AIR * 2.0);
                    if !from.is_empty() {
                        let said = match other {
                            Some(lang) => tr!("aus {} ({})", from, lang),
                            None => tr!("aus {}", from),
                        };
                        say(ui, width, &said, Role::Label, palette.heading(), m);
                    }
                    prose(ui, width, about, Role::Content, palette.ink, m);
                }
                let in_library = |name: &str| {
                    let plain = crate::library::artistinfo::plain(name);
                    app.artists
                        .iter()
                        .position(|a| crate::library::artistinfo::plain(&a.name) == plain)
                };
                for (heading, ties) in [
                    (tr!("mitglieder"), &info.found.members),
                    (tr!("in gruppen"), &info.found.groups),
                ] {
                    if !show_ties || ties.is_empty() {
                        continue;
                    }
                    ui.add_space(BLOCK_AIR * 2.0);
                    say(ui, width, heading, Role::Label, palette.heading(), m);
                    for tie in ties.iter().take(ARTIST_TIES) {
                        let colour = if in_library(&tie.name).is_some() { palette.mid } else { palette.ink };
                        match in_library(&tie.name) {
                            Some(at) => {
                                if device_action(ui, width, &tie.name, m, palette) {
                                    go_to = Some(at);
                                }
                            }
                            None => {
                                match other_row(ui, width, &tie.name, colour, m, palette) {
                                    Some(Other::Visit) => visit = Some(tie.name.clone()),
                                    Some(Other::Copy) => copied = Some(tie.name.clone()),
                                    None => {}
                                }
                            }
                        }
                        let mut aside = tie.years.clone();
                        if aside.ends_with('–') {
                            aside.push_str(tr!("heute|bis jetzt"));
                        }
                        if !tie.current {
                            if !aside.is_empty() {
                                aside.push(' ');
                            }
                            aside.push_str(tr!("(ehemalig)"));
                        }
                        if !tie.also.is_empty() {
                            if !aside.is_empty() {
                                aside.push_str(crate::gui::text::dot());
                            }
                            aside.push_str(&tr!("auch in {}", tie.also.join(", ")));
                        }
                        if !aside.is_empty() {
                            prose(ui, width, &aside, Role::Label, palette.faint, m);
                        }
                    }
                }

                let on_radio = app.artist.name.clone().and_then(|name| app.heard_on_radio(&name));
                let radio_fact = |ui: &mut Ui, heard: &crate::radio::heard::Hearing| {
                    let today = chrono::Local::now().date_naive();
                    let when = text::day(&heard.day, today);
                    fact(ui, tr!("im radio"), &format!("{when} · {}", heard.station));
                };
                let on_radio = on_radio.filter(|_| show_library);
                let mine = app.artist.mine.clone().filter(|_| show_library);
                if mine.is_none() {
                    if let Some(heard) = &on_radio {
                        ui.add_space(BLOCK_AIR * 2.0);
                        say(ui, width, tr!("zuletzt gehört"), Role::Label, palette.heading(), m);
                        radio_fact(ui, heard);
                    }
                }
                if let Some(mine) = mine {
                    let today = chrono::Local::now().date_naive();
                    ui.add_space(BLOCK_AIR * 2.0);
                    say(ui, width, tr!("in deiner bibliothek"), Role::Label, palette.heading(), m);
                    fact(
                        ui,
                        tr!("alben"),
                        &text::count(mine.albums as u64),
                    );
                    fact(
                        ui,
                        tr!("titel"),
                        &format!(
                            "{} · {}",
                            text::count(mine.tracks as u64),
                            crate::gui::device::spoken_length(mine.seconds)
                        ),
                    );
                    if mine.plays > 0 {
                        fact(ui, tr!("gespielt"), &tr!("{} mal", text::count(mine.plays)));
                    }
                    fact(ui, tr!("seit"), &text::day(&mine.since, today));
                    if !mine.last_played.is_empty() {
                        fact(ui, tr!("zuletzt|gespielt"), &text::day(&mine.last_played, today));
                    }
                    if let Some(heard) = &on_radio {
                        radio_fact(ui, heard);
                    }
                }

                if !info.own.note.is_empty() {
                    ui.add_space(BLOCK_AIR * 2.0);
                    say(ui, width, tr!("notiz"), Role::Label, palette.heading(), m);
                    prose(ui, width, &info.own.note, Role::Content, palette.ink, m);
                }

                if show_similar && !info.found.similar.is_empty() {
                    ui.add_space(BLOCK_AIR * 2.0);
                    say(ui, width, tr!("ähnliche künstler:innen"), Role::Label, palette.heading(), m);
                    for other in info.found.similar.iter().take(ARTIST_SIMILAR) {
                        let plain = crate::library::artistinfo::plain(other);
                        let here = app
                            .artists
                            .iter()
                            .position(|a| crate::library::artistinfo::plain(&a.name) == plain);
                        match here {
                            Some(at) => {
                                if device_action(ui, width, other, m, palette) {
                                    go_to = Some(at);
                                }
                            }
                            None => match other_row(ui, width, other, palette.mid, m, palette) {
                                Some(Other::Visit) => visit = Some(other.clone()),
                                Some(Other::Copy) => copied = Some(other.clone()),
                                None => {}
                            },
                        }
                    }
                }

                let mut links = info.found.links.clone();
                if !info.own.link.trim().is_empty() {
                    links.insert(
                        0,
                        crate::library::artistinfo::Link {
                            label: tr!("eigener link").to_string(),
                            url: info.own.link.trim().to_string(),
                        },
                    );
                }
                let encoded = crate::library::coverart::encode(&name);
                let has = |label: &str, links: &[crate::library::artistinfo::Link]| {
                    links.iter().any(|l| l.label == label)
                };
                if !has("last.fm", &links) {
                    links.push(crate::library::artistinfo::Link {
                        label: "last.fm".into(),
                        url: format!("https://www.last.fm/music/{}", encoded.replace("%20", "+")),
                    });
                }
                if !has("bandcamp", &links) {
                    links.push(crate::library::artistinfo::Link {
                        label: tr!("bandcamp suchen").to_string(),
                        url: format!("https://bandcamp.com/search?q={encoded}&item_type=b"),
                    });
                }
                if !has("discogs", &links) {
                    links.push(crate::library::artistinfo::Link {
                        label: tr!("discogs suchen").to_string(),
                        url: format!("https://www.discogs.com/search/?q={encoded}&type=artist"),
                    });
                }
                if let Some(at) = links.iter().position(|l| l.label == "website") {
                    let site = links.remove(at);
                    links.insert(0, site);
                }
                ui.add_space(BLOCK_AIR * 2.0);
                say(ui, width, tr!("mehr lesen"), Role::Label, palette.heading(), m);
                for link in &links {
                    if link_action(ui, width, &link.label, m, palette) {
                        open_url = Some(link.url.clone());
                    }
                }

                ui.add_space(BLOCK_AIR * 2.0);
                if device_action(ui, width, tr!("bearbeiten"), m, palette) {
                    edit = true;
                }
                if !looking {
                    let today = chrono::Local::now().date_naive();
                    let when = if info.looked_up.is_empty() {
                        String::new()
                    } else {
                        tr!("(aktualisiert {})", text::day(&info.looked_up, today))
                    };
                    if super::device_col::device_action_noted(ui, width, tr!("aktualisieren"), &when, m, palette) {
                        look = true;
                    }
                }

                let sources = sources(&info, show_picture, full.is_some(), show_wikipedia, show_facts);
                if !sources.is_empty() {
                    ui.add_space(BLOCK_AIR * 2.0);
                    say(ui, width, tr!("quellen"), Role::Label, palette.heading(), m);
                    for (said, url) in sources {
                        if super::device_col::link_line(ui, width, &said, !url.is_empty(), m, palette) {
                            open_url = Some(url);
                        }
                    }
                }
            });
        });
    });

    if close {
        app.toggle_artist();
    }
    if look {
        app.look_up_artist();
    }
    if edit {
        app.edit_artist();
    }
    if let Some(url) = open_url {
        if !crate::lastfm::open_in_browser(&url) {
            app.set_status(tr!("der browser liess sich nicht öffnen"));
        }
    }
    if let Some(name) = copied {
        ui.ctx().copy_text(name.clone());
        app.set_status(tr!("„{}“ kopiert", name));
    }
    if let Some(name) = visit {
        if let Some(now) = app.artist.name.clone() {
            app.artist_trail.push(now);
        }
        app.about_artist(&name);
    }
    if back {
        if let Some(before) = app.artist_trail.pop() {
            app.about_artist(&before);
        }
    }
    if to_gaps {
        app.show_gaps();
    }
    if let Some(at) = go_to {
        if let Err(e) = app.select(Column::Artists, ArtistRow::Named(at).index()) {
            app.set_status(format!("{e}"));
        }
        app.scroll_to = Some(Column::Artists);
    }
    Rect::from_min_size(top, Vec2::new(width, height))
}

/// How big the artist's picture is at most, and how many similar artists
/// are listed.
pub(super) const ARTIST_PICTURE: f32 = 176.0;

/// How big the artist's or station's square picture is in a column whose room
/// is `inner`: [`ARTIST_PICTURE`] at most.
pub(super) fn picture_side(inner: f32) -> f32 {
    inner.min(ARTIST_PICTURE)
}

/// How tall a picture in its own shape is at most, against the column's
/// width: a portrait narrower than the column rather than taller than this.
/// Lower than the column is wide — a tall portrait as high as the column
/// was broad stood over everything under it.
pub(super) const INFO_PICTURE_MOST_TALL: f32 = 0.8;

/// The artist's picture uncut, where „bildformat" asks for the original and
/// it is there. A picture found anew is read again: the decoded ones are let
/// go of when the artist's picture changes.
fn artist_full_picture(app: &GuiApp) -> Option<std::path::PathBuf> {
    static SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);
    if !app.config.ui.info_picture_wide {
        return None;
    }
    let stamp = app.artist.stamp;
    if SEEN.swap(stamp, std::sync::atomic::Ordering::Relaxed) != stamp {
        super::forget_decoded_pictures();
    }
    let path = crate::library::artistinfo::full_picture_path(&app.config.artists_dir(), app.artist.key);
    path.is_file().then_some(path)
}

/// The facts of an artist as a sentence and their style: where they come
/// from and their years, as one would say them — „geboren 1962 in
/// jacksonville.", „gruppe aus manchester, 1976–1993.", „seit 1986" for one
/// still going — and MusicBrainz's short note after it, „us soul singer.". A
/// person's first year is their birth and the second their death, a group's
/// its beginning and end, as MusicBrainz counts them. What a person does
/// comes first, where it is known, and the note not after it: it says the
/// same. „person" says nothing a name does not; a group, an orchestra, a choir says what it is.
fn facts_lines(info: &crate::library::artistinfo::ArtistInfo, with_note: bool) -> (String, String) {
    let kind = info.found.kind.as_str();
    let jobs = info.jobs();
    let person = kind == "person" || !jobs.is_empty();
    let what = if person || kind.is_empty() { "" } else { crate::lang::t(kind) };
    let place = info.origin().trim();
    let years = info.active().trim();
    let year = |y: &str| (y.len() == 4 && y.chars().all(|c| c.is_ascii_digit())).then(|| y.to_string());
    let (begin, end, own) = match years.split_once('–') {
        Some((b, e)) => (year(b), year(e), (b.is_empty() || year(b).is_some()) && (e.is_empty() || e == "?" || year(e).is_some())),
        None => (year(years), None, year(years).is_some() || years.is_empty()),
    };
    let mut parts: Vec<String> = Vec::new();
    let does = !jobs.is_empty();
    parts.extend(jobs);
    if person {
        match (&begin, place.is_empty()) {
            (Some(b), false) => parts.push(tr!("geboren {} in {}", b, place)),
            (Some(b), true) => parts.push(tr!("geboren {}", b)),
            (None, false) => parts.push(tr!("aus {}|herkunft", place)),
            (None, true) => {}
        }
        if let Some(e) = &end {
            parts.push(tr!("gestorben {}", e));
        }
    } else {
        match (what.is_empty(), place.is_empty()) {
            (false, false) => parts.push(tr!("{} aus {}", what, place)),
            (false, true) => parts.push(what.to_string()),
            (true, false) => parts.push(tr!("aus {}|herkunft", place)),
            (true, true) => {}
        }
        match (&begin, &end) {
            (Some(b), Some(e)) => parts.push(format!("{b}–{e}")),
            (Some(b), None) if years.ends_with('–') => parts.push(tr!("seit {}", b)),
            (Some(b), None) => parts.push(b.clone()),
            (None, Some(e)) => parts.push(format!("–{e}")),
            (None, None) => {}
        }
    }
    if !own && !years.is_empty() {
        parts.push(years.to_string());
    }
    let mut sentence = String::new();
    if !parts.is_empty() {
        sentence = tr!("{}.", parts.join(tr!(", ")));
    }
    let note = if with_note && !does { crate::gui::theme::lower(info.found.disambiguation.trim()) } else { String::new() };
    if !note.is_empty() {
        if !sentence.is_empty() {
            sentence.push(' ');
        }
        sentence.push_str(&tr!("{}.", note));
    }
    (sentence, info.style())
}

/// The sources of what the column shows, each as it is said and where it
/// goes (empty for nowhere): the picture shown, the text, the facts.
fn sources(info: &crate::library::artistinfo::ArtistInfo, picture: bool, full: bool, text: bool, facts: bool) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if picture {
        let credit = if full { &info.found.full_credit } else { &info.found.picture_credit };
        if info.own.picture {
            out.push((tr!("bild: eigenes").to_string(), String::new()));
        } else if !credit.from.is_empty() {
            let mut said = format!("{}: {}", tr!("bild"), credit.from);
            for part in [&credit.author, &credit.license] {
                if !part.is_empty() {
                    said.push_str(crate::gui::text::dot());
                    said.push_str(part);
                }
            }
            let page = if credit.page.is_empty() {
                info.found.links.iter().find(|l| l.label == credit.from).map(|l| l.url.clone()).unwrap_or_default()
            } else {
                credit.page.clone()
            };
            out.push((said, page));
        }
    }
    if text && !info.found.about_from.is_empty() {
        let page = info.found.links.iter().find(|l| l.label == info.found.about_from).map(|l| l.url.clone()).unwrap_or_default();
        out.push((format!("{}: {}", tr!("text|quelle"), info.found.about_from), page));
    }
    if facts && !info.found.mbid.is_empty() {
        out.push((format!("{}: musicbrainz", tr!("eckdaten")), format!("https://musicbrainz.org/artist/{}", info.found.mbid)));
    }
    if facts && !info.found.item.is_empty() && !info.jobs().is_empty() {
        out.push((format!("{}: wikidata", tr!("beruf")), format!("https://www.wikidata.org/wiki/{}", info.found.item)));
    }
    out
}

pub(super) const ARTIST_SIMILAR: usize = 8;

pub(super) const ARTIST_TIES: usize = 12;

/// The artist's picture, screened the way the covers are — or, while there
/// is none, the blank a cover without a picture gets, with their initial.
pub(super) fn artist_picture(app: &mut GuiApp, ui: &Ui, rect: Rect, palette: &Palette, name: &str) {
    use crate::library::artistinfo;
    let key = app.artist.key;
    let dithered = app.config.ui.cover_dither;
    let grain = crate::gui::dither::grain_for(
        rect.width(),
        ui.ctx().pixels_per_point(),
        app.config.ui.picture_fineness(),
    );
    let pixels = (rect.width() * ui.ctx().pixels_per_point()).round() as u32;
    let stamp = app.artist.stamp;
    let negative = palette.screens_negative();
    let method = crate::gui::dither::Look::of(&app.config.ui);
    let stamp = (stamp, negative, dithered, method);
    let fresh = !matches!(
        &app.artist.picture,
        Some((k, g, s, _)) if *k == key && *g == grain && *s == stamp
    );
    if fresh {
        if app.artist.picture.as_ref().is_some_and(|(k, ..)| *k != key) {
            app.artist.picture = None;
        }
        let path = artistinfo::picture_path(&app.config.artists_dir(), key);
        static FORGOTTEN: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
        if app.artist.picture.as_ref().is_some_and(|(_, _, held, _)| held.0 != stamp.0) {
            let this = format!("{key:?}{:?}", stamp.0);
            let mut forgotten = FORGOTTEN.lock().unwrap_or_else(|e| e.into_inner());
            if *forgotten != this {
                *forgotten = this;
                super::radio_col::forget_decoded(&path);
            }
        }
        if let Some(decoded) = super::radio_col::decoded_picture(ui.ctx(), &path) {
            let image = if dithered {
                let id = egui::Id::unique(("artist-picture", key, grain, format!("{stamp:?}")));
                super::radio_col::screened_later(ui.ctx(), id, move || crate::gui::covers::screened(&decoded, grain, pixels, method, negative))
            } else {
                let rgba = decoded.to_rgba8();
                Some(egui::ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                ))
            };
            if let Some(image) = image {
                let handle = ui.ctx().load_texture("artist-picture", image, egui::TextureOptions::NEAREST);
                app.artist.picture = Some((key, grain, stamp, handle));
            }
        }
    }
    match &app.artist.picture {
        Some((_, _, _, handle)) => {
            let tint = if dithered { palette.dots() } else { Color32::WHITE };
            if dithered {
                crate::gui::covers::halftone_ground(ui, rect, palette);
            }
            let under = if dithered { palette.tones_under(tint, method.tones) } else { Vec::new() };
            crate::gui::covers::paint_screened(ui, rect, MARKER_RADIUS, handle.id(), &under, tint);
        }
        None => match song_cover_for(app, name).filter(|_| !artistinfo::picture_path(&app.config.artists_dir(), key).is_file()) {
            Some(cover) => super::radio_col::picture_at(app, ui, rect, palette, &cover, name),
            None => crate::gui::covers::blank(ui, rect, name, palette, false),
        },
    }
}

/// The cover of the song the station on the air plays now, where it names
/// `name` as its artist and a cover was found for it — see
/// `crate::radio::cover`.
fn song_cover_for(app: &GuiApp, name: &str) -> Option<std::path::PathBuf> {
    if !app.config.ui.radio_song_covers {
        return None;
    }
    app.on_air.as_ref()?;
    let aired = app.aired.first()?;
    let artist = aired.artist.as_deref()?;
    (crate::db::sort_key(artist) == crate::db::sort_key(name)).then(|| crate::radio::cover::found(artist, &aired.title)).flatten()
}

/// Words wrapped to the column, on as many rows as they take.
pub(super) fn paragraph(ui: &mut Ui, width: f32, words: &str, role: Role, colour: Color32, m: Metrics) {
    let room = (width - m.marker_pad_x * 2.0).max(60.0);
    let g = text::paragraph(ui, words, role, colour, room);
    place_wrapped(ui, width, g, colour, m);
}

/// [`paragraph`] for the first words under a column's head — the artist's
/// name, the show on now: its first line on a row's line, as every other
/// column's first row stands, and the rest under it. Set from its own top,
/// as a paragraph is, the name stood a few points above the first row
/// beside it.
pub(super) fn head_paragraph(ui: &mut Ui, width: f32, words: &str, role: Role, colour: Color32, m: Metrics) {
    let room = (width - m.marker_pad_x * 2.0).max(60.0);
    let g = text::paragraph(ui, words, role, colour, room);
    let down = text::on_line(&g, 0.0, text::row_line(ui, m.row, Role::Content));
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, (down + g.size().y).max(m.row)), Sense::hover());
    ui.painter().galley(egui::pos2(rect.left() + m.marker_pad_x, rect.top() + down), g, colour);
}

/// Prose wrapped to the column, its lines a little further apart — see
/// [`text::prose`].
pub(super) fn prose(ui: &mut Ui, width: f32, words: &str, role: Role, colour: Color32, m: Metrics) {
    let room = (width - m.marker_pad_x * 2.0).max(60.0);
    let g = text::prose(ui, words, role, colour, room);
    place_wrapped(ui, width, g, colour, m);
}

/// How far down its own room a paragraph is set.
const PROSE_TOP: f32 = 2.0;

fn place_wrapped(ui: &mut Ui, width: f32, g: std::sync::Arc<egui::Galley>, colour: Color32, m: Metrics) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, g.size().y + PROSE_TOP * 2.0), Sense::hover());
    ui.painter()
        .galley(egui::pos2(rect.left() + m.marker_pad_x, rect.top() + PROSE_TOP), g, colour);
}

/// The form for what the person writes about an artist themselves: a row a
/// field, the note on as many rows as it has lines, and the keys said at the
/// foot. Drawn like the tag editor, and typed into the same way.
pub(super) fn artist_form(app: &mut GuiApp, ui: &mut Ui, m: Metrics, palette: &Palette, width: f32) {
    use crate::gui::artist::{LABELS, NOTE};
    let blink = ui.input(|i| i.time).rem_euclid(1.06) < 0.62;
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(120));
    let mut focus_on: Option<usize> = None;
    let mut save = false;
    let mut cancel = false;
    let mut pick = false;
    {
        let Some(form) = app.artist_form.as_ref() else {
            return;
        };
        for (i, label) in LABELS.iter().enumerate() {
            let focused = form.focus == i;
            let state = RowState {
                selected: focused,
                focused,
                ..Default::default()
            };
            let text = form.entries[i].text();
            let lines: Vec<&str> = if i == NOTE { text.split('\n').collect() } else { vec![text] };
            let rows = lines.len().max(1);
            let (rect, response) = ui.allocate_exact_size(
                Vec2::new(width, m.row * rows as f32),
                Sense::click(),
            );
            paint_marker(ui, rect, response.id, state, m, palette);
            paint_hover(ui, rect, &response, state, m, palette);
            if response.clicked() {
                focus_on = Some(i);
            }
            let content = content_rect(rect, m);
            let label_colour = if focused { palette.ink } else { palette.faint };
            let g = text::line(ui, crate::lang::t(label), Role::Label, label_colour);
            let first = text::row_line(ui, m.row, Role::Content);
            ui.painter().galley(
                egui::pos2(content.left(), text::on_line(&g, rect.top(), first)),
                g,
                label_colour,
            );
            let left = content.left() + TAG_LABEL_WIDTH;
            let room = (content.right() - left).max(20.0);
            let caret = form.entries[i].caret();
            let before = &text[..caret];
            let caret_line = before.matches('\n').count();
            let caret_col = before.rsplit('\n').next().unwrap_or("");
            let marked = focused && form.entries[i].is_marked();
            for (n, line) in lines.iter().enumerate() {
                let top = rect.top() + m.row * n as f32;
                let g = text::cased_within(ui, line, Role::Content, palette.ink, room);
                let at = egui::pos2(left, text::on_line(&g, top, first));
                if marked {
                    let row = Rect::from_min_size(egui::pos2(rect.left(), top), Vec2::new(rect.width(), m.row));
                    paint_field_mark(ui, at, &g, row, palette);
                }
                ui.painter().galley(at, g, palette.ink);
                if focused && blink && !marked && n == caret_line {
                    let at = text::cased_within(ui, caret_col, Role::Content, palette.ink, f32::INFINITY)
                        .size()
                        .x;
                    let bar = Rect::from_min_size(
                        egui::pos2((left + at + 1.0).min(content.right() - CARET_WIDTH), top + 6.0),
                        Vec2::new(CARET_WIDTH, m.row - 12.0),
                    );
                    ui.painter().rect_filled(bar, 0.0, palette.ink);
                }
            }
        }
        ui.add_space(16.0);
        say(
            ui,
            width,
            tr!("tab wechselt     enter speichert     esc bricht ab"),
            Role::Label,
            palette.mid,
            m,
        );
        if form.focus == NOTE {
            say(ui, width, tr!("shift-enter: neue zeile"), Role::Label, palette.faint, m);
        }
        ui.add_space(6.0);
        if device_action(ui, width, tr!("bild aus datei…"), m, palette) {
            pick = true;
        }
        if device_action(ui, width, tr!("speichern"), m, palette) {
            save = true;
        }
        if device_action(ui, width, tr!("abbrechen"), m, palette) {
            cancel = true;
        }
    }
    if let Some(i) = focus_on {
        if let Some(form) = app.artist_form.as_mut() {
            form.focus = i;
            form.entries[i].end();
        }
    }
    if pick {
        app.artist_picture_from_file();
    }
    if save {
        app.save_artist_form();
    } else if cancel {
        app.artist_form = None;
    }
}

/// What a click on a name from outside the library asks for.
enum Other {
    /// Its own page, here in the column.
    Visit,
    /// The name, to search for elsewhere.
    Copy,
}

/// A name that is not in the library — a similar artist, a member, a group.
///
/// A click opens what is known about them here, in this column, looked up the
/// way anyone in the library is, with the way back at the top. Under the
/// pointer „kopieren" stands at the right, and a click there copies the name
/// instead, for a search elsewhere. Set as it was, not in the accent: the
/// accent says „in your library".
fn other_row(ui: &mut Ui, width: f32, name: &str, colour: Color32, m: Metrics, palette: &Palette) -> Option<Other> {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, m.row), Sense::click());
    paint_hover(ui, rect, &response, RowState::default(), m, palette);
    let on = stop(ui, marker_rect(rect, m), &mut response, palette);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let content = content_rect(rect, m);
    let line = text::row_line(ui, m.row, Role::Content);
    let hint = text::line(ui, tr!("kopieren"), Role::Label, palette.faint);
    let hint_at = egui::pos2(content.right() - hint.size().x, text::on_x_middle(ui, &hint, Role::Label, marker_rect(rect, m).center().y));
    let hint_rect = Rect::from_min_max(
        egui::pos2(hint_at.x - 6.0, rect.top()),
        egui::pos2(rect.right(), rect.bottom()),
    );
    let over_hint = response.hover_pos().is_some_and(|p| hint_rect.contains(p));
    let room = content.width() - if response.hovered() { hint.size().x + 12.0 } else { 0.0 };
    let colour = if on || (response.hovered() && !over_hint) { palette.ink } else { colour };
    let g = text::line_within(ui, name, Role::Content, colour, room.max(20.0));
    ui.painter()
        .galley(egui::pos2(content.left(), text::on_line(&g, rect.top(), line)), g, colour);
    if response.hovered() {
        let tint = if over_hint { palette.ink } else { palette.mid };
        ui.painter().galley(hint_at, hint, tint);
    }
    if !response.clicked() {
        return None;
    }
    let at = response.interact_pointer_pos();
    Some(if at.is_some_and(|p| hint_rect.contains(p)) { Other::Copy } else { Other::Visit })
}

#[cfg(test)]
mod facts_sentence {
    use crate::library::artistinfo::ArtistInfo;

    fn said(kind: &str, origin: &str, active: &str, note: &str) -> String {
        let mut info = ArtistInfo::default();
        info.found.kind = kind.into();
        info.found.origin = origin.into();
        info.found.active = active.into();
        info.found.disambiguation = note.into();
        super::facts_lines(&info, true).0
    }

    /// A person's years are their life, a group's its time; the note after.
    #[test]
    fn the_facts_read_as_a_sentence() {
        assert_eq!(said("person", "Jacksonville", "1962–", "US soul singer"), "geboren 1962 in Jacksonville. us soul singer.");
        assert_eq!(said("person", "Memphis", "1946–1994", ""), "geboren 1946 in Memphis, gestorben 1994.");
        assert_eq!(said("person", "", "", ""), "");
        let mut info = ArtistInfo::default();
        info.found.kind = "person".into();
        info.found.origin = "Danzig".into();
        info.found.active = "1990–".into();
        info.found.disambiguation = "Polish pianist".into();
        info.found.jobs = Some(vec!["Q486748".into()]);
        info.found.form = "f".into();
        assert_eq!(super::facts_lines(&info, true).0, "pianistin, geboren 1990 in Danzig.");
        assert_eq!(said("gruppe", "Manchester", "1976–1993", ""), "gruppe aus Manchester, 1976–1993.");
        assert_eq!(said("gruppe", "Edinburgh", "1986–", ""), "gruppe aus Edinburgh, seit 1986.");
        assert_eq!(said("", "Berlin", "seit den achtzigern", ""), "aus Berlin, seit den achtzigern.");
    }
}
