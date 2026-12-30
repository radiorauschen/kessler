//! The iPod: noticing it, its panel, the transfer and what is read back
//! from it.

use crate::gui::*;

impl GuiApp {
    /// Albums and tracks, read off the device rather than out of the library.
    ///
    /// The same three lists, narrowed the same way, sorted by the same
    /// headings — only the shelf they come from is different.
    pub(in crate::gui) fn reload_from_device(
        &mut self,
        artist: Option<String>,
        album: Option<String>,
        query: Option<&str>,
    ) -> Result<()> {
        let Some(device) = &self.attached else {
            return Ok(());
        };

        self.albums = device.albums(artist.as_deref(), query);
        if self.album_index > self.albums.len() {
            self.album_index = 0;
        }
        let album = if album.is_some() {
            self.selected_album()
        } else {
            None
        };
        let artist = self.selected_album_artist().or(artist);

        let (sort, order) = self.track_order();
        let device = self.attached.as_ref().expect("held above");
        self.tracks = device.tracks(artist.as_deref(), album.as_deref(), sort, order, query);
        if self.track_index >= self.tracks.len() {
            self.track_index = 0;
        }
        self.reset_track_selection();
        Ok(())
    }

    /// Stop looking for iPods, and let go of one there: the watch's thread ends
    /// the next time it has news.
    pub(in crate::gui) fn give_up_devices(&mut self) {
        self.device_watch = None;
        if self.attached.is_none() {
            return;
        }
        if self.showing_ipod() {
            if let Err(e) = self.use_device(false) {
                self.set_status(format!("{e}"));
            }
        }
        self.close_device_panel();
        self.attached = None;
        if let Err(e) = self.reload_all() {
            self.set_status(format!("{e}"));
        }
    }

    /// Watch for an iPod being plugged in or pulled out.
    ///
    /// On its own thread and on a slow clock: looking costs a directory
    /// listing, but *reading* a device costs a few thousand records, so the
    /// database is only read when the volume that is there has changed. The
    /// window learns about it the same way it learns about a finished scan —
    /// a message, picked up on the next frame.
    pub(in crate::gui) fn watch_for_devices(&mut self) {
        if self.device_watch.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut known: Option<std::path::PathBuf> = None;
            let mut mounted: Option<Vec<std::path::PathBuf>> = None;
            #[cfg(target_os = "linux")]
            let mut tried: Vec<std::path::PathBuf> = Vec::new();
            loop {
                #[cfg(target_os = "linux")]
                if crate::ipod::udisks::AUTO.load(std::sync::atomic::Ordering::Relaxed) {
                    use crate::ipod::udisks;
                    tried.retain(|device| device.exists());
                    for device in udisks::unmounted() {
                        if tried.contains(&device) {
                            continue;
                        }
                        tried.push(device.clone());
                        let said = match udisks::mount(&device) {
                            Ok(at) => tr!("ipod eingehängt: {}", at.display()),
                            Err(why) => tr!("ipod nicht eingehängt: {}", why),
                        };
                        if tx.send(DeviceNews::Said(said)).is_err() {
                            return;
                        }
                    }
                }
                let now = crate::ipod::mounted();
                if mounted.as_ref() == Some(&now) {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    continue;
                }
                mounted = Some(now);
                let found = crate::ipod::IpodDevice::detect().into_iter().next();
                let here = found.as_ref().map(|d| d.mount_point.clone());

                if here != known {
                    known = here;
                    let news = found.and_then(|device| {
                        let db = device.read_database().ok()?;
                        let info =
                            crate::ipod::device_info::DeviceInfo::read(&device.mount_point);
                        Some(attached::Attached::read(
                            device.name.clone(),
                            device.mount_point.clone(),
                            &db,
                            device.capacity(),
                            &info,
                        ))
                    });
                    if tx.send(DeviceNews::Attached(news)).is_err() {
                        return;
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        });
        self.device_watch = Some(rx);
    }

    /// Pick up what the watcher found.
    pub(in crate::gui) fn poll_devices(&mut self) -> Result<()> {
        let Some(rx) = &self.device_watch else {
            return Ok(());
        };
        let news = match rx.try_recv() {
            Ok(DeviceNews::Attached(news)) => news,
            Ok(DeviceNews::Said(said)) => {
                self.note(log::Kind::Ipod, said.clone());
                self.set_status(said);
                return Ok(());
            }
            Err(_) => return Ok(()),
        };

        let was_showing = self.showing_ipod();
        let was_there = self.attached.is_some();
        let gone = news.is_none();
        let name = news.as_ref().map(|a| a.name.clone());
        let count = news.as_ref().map(|a| a.tracks.len()).unwrap_or(0);
        self.attached = news;
        if gone {
            self.close_device_panel();
        } else if self.device_open {
            self.refresh_device_summary();
        }

        if gone {
            if was_there {
                self.note(log::Kind::Ipod, tr!("abgezogen"));
            }
            if was_showing {
                self.set_notice(tr!("ipod abgezogen"));
                self.use_device(false)?;
            } else {
                self.reload_all()?;
            }
        } else {
            let said = tr!("{} angesteckt — {} titel",
                name.unwrap_or_default(),
                text::count(count as u64)
            );
            self.note(log::Kind::Ipod, said.clone());
            self.set_status(said);
            self.take_plays();
            self.on_connect();
        }
        Ok(())
    }

    /// What the iPod played and rated while it was away, into the library and
    /// to last.fm — only what was not taken at an earlier plug-in; see
    /// `ipod::playcounts`. Reads the device, writes nothing to it.
    fn take_plays(&mut self) {
        use crate::ipod::playcounts;
        if !self.config.ipod_take_plays {
            return;
        }
        let Some(mount) = self.attached.as_ref().map(|a| a.mount.clone()) else {
            return;
        };
        let Ok(device) = crate::ipod::IpodDevice::at(&mount) else {
            return;
        };
        let played = match playcounts::read(&device) {
            Ok(played) if !played.is_empty() => played,
            _ => return,
        };
        let Ok(db) = device.read_database() else {
            return;
        };
        let store = self.config.ipod_plays_path();
        let mut all: std::collections::HashMap<String, playcounts::Taken> = std::fs::read_to_string(&store)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        let key = format!("{:016x}", db.db_id);
        let taken = all.get(&key).cloned().unwrap_or_default();
        let (heard, now) = playcounts::new_plays(&db, &played, &taken, &playcounts::database_stamp(&device));
        if heard.is_empty() {
            return;
        }
        let Ok(library) = self.db.get_tracks(None, None, SortField::Artist, SortOrder::Ascending, None) else {
            return;
        };
        let oldest = chrono::Utc::now().timestamp() - 14 * 24 * 3600;
        let (mut plays, mut scrobbled, mut rated, mut unknown) = (0u32, 0u32, 0u32, 0u32);
        for one in &heard {
            let Some(at) = crate::ipod::sync::library_index(&one.track, &library) else {
                unknown += one.plays;
                continue;
            };
            let track = &library[at];
            if one.plays > 0 {
                let last = one
                    .last_played
                    .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
                    .map(|t| t.naive_utc())
                    .unwrap_or_else(|| chrono::Local::now().naive_local());
                let seconds = track.duration_secs.max(1.0);
                if self.db.add_plays(track.id, one.plays, last, seconds).is_ok() {
                    plays += one.plays;
                }
                if let Some(scrobbler) = &self.scrobbler {
                    for k in (0..one.plays).rev() {
                        let ended = last - chrono::Duration::milliseconds((seconds * 1000.0) as i64) * k as i32;
                        let started = ended - chrono::Duration::milliseconds((seconds * 1000.0) as i64);
                        let Some(at) = chrono::TimeZone::from_local_datetime(&chrono::Local, &started).earliest() else {
                            continue;
                        };
                        let started_at = at.timestamp();
                        if started_at < oldest {
                            continue;
                        }
                        scrobbler.submit(crate::lastfm::watch::Event::Scrobble {
                            track: Box::new(track.clone()),
                            started_at,
                        });
                        scrobbled += 1;
                    }
                }
            }
            if let Some(rating) = one.rating {
                if self.db.set_rating(track.id, rating / 20).is_ok() {
                    rated += 1;
                }
            }
        }
        all.insert(key, now);
        if let Ok(text) = toml::to_string(&all) {
            let _ = std::fs::write(&store, text);
        }
        let mut said = tr!("vom ipod: {} wiedergaben übernommen", text::count(plays as u64));
        if scrobbled > 0 {
            said.push_str(&tr!(", {} an last.fm", text::count(scrobbled as u64)));
        }
        if rated > 0 {
            said.push_str(&tr!(", {} bewertungen", text::count(rated as u64)));
        }
        if unknown > 0 {
            said.push_str(&tr!(", {} nicht in der bibliothek", text::count(unknown as u64)));
        }
        self.note(log::Kind::Ipod, said.clone());
        self.set_status(said);
        let _ = self.reload_all();
    }

    /// What the menu says is to happen when an iPod comes: nothing, the
    /// overview of a whole-library sync, or that sync straight away — see
    /// `Config::ipod_on_connect`. Never on one that cannot be written to,
    /// and never over a transfer already under way.
    fn on_connect(&mut self) {
        let wanted = self.config.ipod_on_connect.clone();
        if (wanted != "fragen" && wanted != "abgleichen") || !self.config.ui.music {
            return;
        }
        let writable = self.attached.as_ref().is_some_and(|a| a.refusal.is_none());
        if !writable || self.transfer.is_some() {
            return;
        }
        if let Err(e) = self.transfer_library() {
            self.set_status(format!("{e}"));
            return;
        }
        if wanted == "abgleichen" {
            let convert = self.converts_for_ipod();
            let idle = self.transfer.as_ref().is_some_and(|t| {
                t.plan.is_empty() && !(convert && !t.plan.incompatible.is_empty())
            });
            if idle {
                self.transfer = None;
                self.set_status(tr!("nichts zu überspielen"));
                return;
            }
            self.run_transfer(convert);
            self.note(log::Kind::Ipod, tr!("synchronisierung beim anschliessen gestartet"));
        }
    }

    /// Go over to the device — its shelf in the columns, what it says about
    /// itself in the fourth — or come back to the library, both together. The
    /// device's column is never beside the library's own columns: the two are
    /// kept strictly apart, so a click on its name in the masthead and one on
    /// its line in the foot do the same.
    pub fn toggle_device_view(&mut self) {
        let to = !self.showing_ipod();
        if let Err(e) = self.use_device(to) {
            self.set_status(format!("{e}"));
        }
        if to {
            self.open_device_panel();
        }
    }

    /// Open the device column and work out what it says.
    ///
    /// The comparison with the library is a walk over every track in both,
    /// so it is done here, once, and not while drawing.
    pub fn open_device_panel(&mut self) {
        if self.attached.is_none() {
            self.set_status(tr!("kein ipod angesteckt"));
            return;
        }
        self.menu_open = false;
        self.show_device_panel();
    }

    /// The device into the fourth column, whatever held it.
    pub(in crate::gui) fn show_device_panel(&mut self) {
        self.device_open = true;
        if !self.all_sides() {
            self.put_sides(Sides::default());
        }
        self.leave_the_left();
        self.refresh_device_summary();
    }

    pub fn close_device_panel(&mut self) {
        self.close_transfer();
        if self.transfer.is_some() && self.attached.is_some() {
            self.set_status(tr!("die synchronisierung läuft noch"));
        }
        self.device_open = false;
        self.device_art = None;
        self.device_handling = device::Handling::default();
        self.naming_device = None;
        self.follow_the_playing();
    }

    /// Work the device column's figures out again if the device they were
    /// worked out for is not the one there now — another one plugged in, or
    /// the same one after a transfer.
    pub fn refresh_device_summary(&mut self) {
        let Some(attached) = &self.attached else {
            self.device_summary = None;
            return;
        };
        let key = (attached.mount.clone(), attached.tracks.len());
        if self
            .device_summary
            .as_ref()
            .is_some_and(|s| s.for_device == key)
        {
            return;
        }
        let info = crate::ipod::device_info::DeviceInfo::read(&attached.mount);
        let written = crate::ipod::IpodDevice::at(&attached.mount)
            .ok()
            .and_then(|d| std::fs::metadata(d.itunesdb_path()).ok())
            .and_then(|m| m.modified().ok())
            .map(|t| {
                chrono::DateTime::<chrono::Local>::from(t)
                    .format("%Y-%m-%d")
                    .to_string()
            });
        let library = self
            .db
            .get_tracks(None, None, SortField::Artist, SortOrder::Ascending, None)
            .unwrap_or_default();
        let generation = info.generation;
        let mut summary = device::Summary::of(
            attached.mount.clone(),
            &attached.tracks,
            &library,
            |format| generation.plays(format),
            info.serial.clone(),
            written,
        );
        let device_db = crate::ipod::IpodDevice::at(&attached.mount)
            .ok()
            .and_then(|d| d.read_database().ok());
        if let Some(device_db) = device_db {
            let newest = self.newest_list();
            if let Some(list) = &newest {
                summary.newest_current = crate::ipod::sync::list_is_current(
                    list,
                    &device_db,
                    generation,
                    self.converts_for_ipod(),
                );
            }
            let loud = crate::ipod::sync::soundcheck_table(&self.db);
            let plan = crate::ipod::sync::plan(&library, &device_db, generation, &loud);
            summary.missing = plan.to_copy.len() + plan.incompatible.len();
            summary.missing_bytes = plan.bytes_to_copy
                + plan.incompatible.iter().map(|t| t.file_size).sum::<u64>();
            summary.unplayable = plan.incompatible.len();
            summary.unplayable_formats = plan.incompatible_formats();
            summary.retag = plan.retag.len();
            summary.sound_only = plan.sound_only;
            summary.respell = plan.respell.len();
            summary.reorder = plan.reorder;
            let keep: Vec<_> = newest.into_iter().collect();
            summary.old_lists = crate::ipod::sync::foreign_lists(&device_db, &keep).len();
            if self.converts_for_ipod() {
                let target = crate::ipod::sync::Target::from_name(&self.config.ipod_format);
                summary.reconvert = crate::ipod::sync::stale_conversions(&library, &device_db, generation, target).len();
            }
            if !generation.has_playlists() {
                summary.newest_current = true;
                summary.old_lists = 0;
            }
        }
        self.device_summary = Some(summary);
    }

    /// The library's tracks the plugged-in iPod has already, worked out once
    /// per device and per count of tracks on it — a sync or a removal
    /// changes the count, and a read of the device's database every frame
    /// would be a read too many. Empty with nothing plugged in.
    pub fn tracks_on_device(&mut self) -> crate::gui::OnDevice {
        let Some(attached) = &self.attached else {
            self.on_device = None;
            return std::sync::Arc::default();
        };
        let key = (attached.mount.clone(), attached.tracks.len());
        if let Some((at, ids)) = &self.on_device {
            if *at == key {
                return ids.clone();
            }
        }
        let library = self
            .db
            .get_tracks(None, None, SortField::Artist, SortOrder::Ascending, None)
            .unwrap_or_default();
        let ids = crate::ipod::IpodDevice::at(&attached.mount)
            .ok()
            .and_then(|d| d.read_database().ok())
            .map(|db| crate::ipod::sync::on_device(&library, &db))
            .unwrap_or_default();
        let ids = std::sync::Arc::new(ids);
        self.on_device = Some((key, ids.clone()));
        ids
    }

    /// Whether a sync converts what the device cannot play: asked for in
    /// the menu, and possible because ffmpeg is there.
    pub fn converts_for_ipod(&self) -> bool {
        self.config.ipod_convert && crate::ipod::sync::transcoder_available()
    }

    /// The library's newest tracks, as the playlist the device keeps of them:
    /// as many as the „zuletzt" row shows, newest first. Named in the window's
    /// language, and known by the other's too, so switching does not leave two
    /// of it on the device.
    pub fn newest_list(&self) -> Option<crate::ipod::sync::DeviceList> {
        const NAME: &str = "zuletzt hinzugefügt";
        if self.attached.as_ref().is_some_and(|a| !a.generation.has_playlists()) {
            return None;
        }
        let tracks = self
            .db
            .get_recent_tracks(None, crate::config::RECENT_SHOWN)
            .ok()?;
        if tracks.is_empty() {
            return None;
        }
        let name = crate::lang::t(NAME).to_string();
        let also_named = crate::lang::Lang::ALL
            .into_iter()
            .map(|lang| crate::lang::in_lang(lang, NAME).to_string())
            .filter(|n| *n != name)
            .collect();
        Some(crate::ipod::sync::DeviceList { name, also_named, tracks })
    }

    /// The episodes fetched and still to be heard, as the playlist the
    /// device keeps of them, the newest first — the experiment of
    /// `[ipod_podcasts]`: an old iPod has no podcasts of its own, but it
    /// has playlists. An episode heard to its end or archived is not among
    /// them, unless it is kept on purpose. Each as a track: its title, its
    /// podcast as artist and record, its length read off the file — the
    /// feed's word for it is often a little out, and the length is what
    /// tells the device's copy from another.
    pub fn podcast_list(&self) -> Option<crate::ipod::sync::DeviceList> {
        if !self.config.ipod_podcasts || !self.config.ui.podcasts {
            return None;
        }
        if self.attached.as_ref().is_some_and(|a| !a.generation.has_playlists()) {
            return None;
        }
        let kept = crate::podcast::Kept::read();
        let mut tracks = Vec::new();
        for (episode, show) in kept.fetched_episodes() {
            let starred = kept.is_starred(&episode.id);
            let heard = kept.left(&episode.id).is_some_and(|left| left.done);
            if !starred && (heard || kept.is_archived(&episode.id)) {
                continue;
            }
            let path = crate::podcast::cached(&episode.url);
            let Ok(mut track) = crate::library::metadata::read_metadata(&path) else { continue };
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&episode.id, &mut hasher);
            track.id = -1 - (std::hash::Hasher::finish(&hasher) & 0x7FFF_FFFF) as i64;
            track.title = episode.title.clone();
            track.artist = show.title.clone();
            track.album_artist = String::new();
            track.album = show.title.clone();
            track.genre = "podcast".into();
            track.track_number = None;
            track.disc_number = None;
            tracks.push(track);
        }
        if tracks.is_empty() {
            return None;
        }
        Some(crate::ipod::sync::DeviceList { name: "podcasts".into(), also_named: Vec::new(), tracks })
    }

    /// Whether the columns are reading the device.
    pub fn showing_ipod(&self) -> bool {
        self.source == Source::Device && self.attached.is_some()
    }

    /// Read the device instead of the library, or go back.
    ///
    /// The whole of the first column changes, so every selection in it is a
    /// selection of something that is no longer there — the cursor goes back to
    /// the top rather than to whatever now happens to stand at its old number.
    pub fn use_device(&mut self, on: bool) -> Result<()> {
        let wanted = match (on, self.attached.is_some()) {
            (true, true) => Source::Device,
            _ => Source::Library,
        };
        if wanted == self.source {
            return Ok(());
        }
        self.source = wanted;
        if wanted == Source::Device {
            self.leave_radio();
            self.switch_sides(View::Music, View::Ipod);
        } else {
            self.switch_sides(View::Ipod, View::Music);
            self.close_device_panel();
        }
        self.go_home();
        self.album_index = 0;
        self.track_index = 0;
        self.focus = Column::Artists;
        self.doorstep.standing = false;
        self.reveal_all = true;
        self.reload_all()
    }

    /// Hand the volume to the system to be unmounted, and forget it.
    ///
    /// Returns the name, so whoever asked can say which one went. The watcher
    /// would notice the mount point vanishing within two seconds anyway, but
    /// two seconds of a status line still describing a device that is being
    /// pulled out of a socket is two seconds too many.
    pub fn eject_device(&mut self) -> Result<String> {
        let Some(device) = &self.attached else {
            return Err(crate::error::KesslerError::Ipod(tr!("kein ipod da").into()));
        };
        let name = device.name.clone();
        let mount = device.mount.clone();

        let playing_from_it = self
            .player
            .current_track()
            .is_some_and(|track| track.path.starts_with(&mount));
        if playing_from_it {
            self.player.stop();
        }

        crate::ipod::IpodDevice::at(&mount)?.eject()?;

        self.attached = None;
        self.close_device_panel();
        if self.source == Source::Device {
            self.use_device(false)?;
        } else {
            self.reload_all()?;
        }
        self.note(log::Kind::Ipod, tr!("{} kann abgezogen werden", name));
        Ok(name)
    }

    /// Send the whole shelf, not a selection of it.
    ///
    /// The one iPod job that was only ever a terminal command
    /// (`kessler ipod sync --apply`): everything the library has that the
    /// device does not. It goes through the same panel a right-click does —
    /// nothing is copied before somebody has read what would be.
    pub fn transfer_library(&mut self) -> Result<()> {
        let mut everything =
            self.db
                .get_tracks(None, None, SortField::Artist, SortOrder::Ascending, None)?;
        let podcasts = self.podcast_list();
        if let Some(list) = &podcasts {
            everything.extend(list.tracks.iter().cloned());
        }
        self.menu_open = false;
        let lists = self.newest_list().into_iter().chain(podcasts.clone()).collect();
        self.plan_transfer(everything, tr!("die ganze bibliothek").to_string(), lists)?;
        let keep: Vec<crate::ipod::sync::DeviceList> = self.newest_list().into_iter().chain(podcasts.clone()).collect();
        let db = self
            .attached
            .as_ref()
            .and_then(|a| crate::ipod::IpodDevice::at(&a.mount).ok())
            .and_then(|d| d.read_database().ok());
        if let (Some(transfer), Some(db)) = (self.transfer.as_mut(), db) {
            crate::ipod::sync::plan_dropping_lists(&mut transfer.plan, &db, &keep);
            if self.config.ipod_podcasts {
                let now = podcasts.unwrap_or(crate::ipod::sync::DeviceList { name: "podcasts".into(), also_named: Vec::new(), tracks: Vec::new() });
                crate::ipod::sync::plan_podcasts(&mut transfer.plan, &now, &db);
            }
        }
        Ok(())
    }

    /// „neu umwandeln": the device's converted copies not in the form now
    /// chosen, converted again and put on in place of the old ones — which
    /// go once the new database is written. The usual plan first, to say yes
    /// to.
    pub fn reconvert_on_device(&mut self) -> Result<()> {
        let Some(mount) = self.attached.as_ref().map(|a| a.mount.clone()) else { return Ok(()) };
        let library = self.db.get_tracks(None, None, SortField::Artist, SortOrder::Ascending, None)?;
        let device = crate::ipod::IpodDevice::at(&mount)?;
        let info = crate::ipod::device_info::DeviceInfo::read(&mount);
        let db = device.read_database()?;
        let target = crate::ipod::sync::Target::from_name(&self.config.ipod_format);
        let stale = crate::ipod::sync::stale_conversions(&library, &db, info.generation, target);
        if stale.is_empty() {
            self.set_status(tr!("nichts neu umzuwandeln"));
            return Ok(());
        }
        let tracks: Vec<Track> = stale.iter().map(|(_, t)| t.clone()).collect();
        self.menu_open = false;
        let lists = self.newest_list().into_iter().collect();
        self.plan_transfer(tracks.clone(), tr!("neu umwandeln").to_string(), lists)?;
        if let Some(transfer) = self.transfer.as_mut() {
            transfer.plan.to_copy.clear();
            transfer.plan.bytes_to_copy = 0;
            transfer.plan.incompatible = tracks;
            transfer.plan.drop_tracks.extend(stale.iter().map(|(id, _)| *id));
            transfer.can_convert = true;
        }
        Ok(())
    }

    /// Put today's copy of the device's database somewhere safe.
    ///
    /// The other terminal-only command (`kessler ipod backup`). A sync makes
    /// one of these by itself before it writes; this is for making one when
    /// you are *not* about to write — before letting another program at the
    /// device, say.
    pub fn backup_device(&mut self) {
        let Some(mount) = self.attached.as_ref().map(|a| a.mount.clone()) else {
            self.set_status(tr!("kein ipod angesteckt"));
            return;
        };
        let done = crate::ipod::IpodDevice::at(&mount)
            .and_then(|device| crate::ipod::sync::backup_database(&device));
        match done {
            Ok(path) => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                self.backup_said = Some(tr!("gesichert").to_string());
                self.set_status(tr!("datenbank gesichert: {}", name));
            }
            Err(e) => {
                self.backup_said = Some(tr!("ging nicht").to_string());
                self.set_status(format!("{e}"));
            }
        }
    }

    /// „name", clicked in the device column: a field opens on the name it
    /// has now, all of it marked.
    pub fn start_naming_device(&mut self) {
        let Some(device) = &self.attached else { return };
        let mut entry = crate::gui::tagedit::Entry::new(device.name.clone());
        entry.mark_all();
        self.naming_device = Some(entry);
    }

    /// The typed name, onto the device. Written at once, like „sichern": it is
    /// a few bytes in a database read back before it goes in — see
    /// `sync::rename`. The name unchanged, or nothing typed, is nothing to
    /// write.
    pub fn rename_device(&mut self) {
        let Some(entry) = self.naming_device.take() else { return };
        let Some(device) = &self.attached else { return };
        let name = entry.text().trim().to_string();
        if name.is_empty() || name == device.name {
            return;
        }
        let mount = device.mount.clone();
        let done = crate::ipod::IpodDevice::at(&mount).and_then(|ipod| {
            let info = crate::ipod::device_info::DeviceInfo::read(&mount);
            crate::ipod::sync::rename(&ipod, &info, &name)
        });
        match done {
            Ok(()) => {
                let said = tr!("der ipod heisst jetzt {}", crate::gui::theme::lower(&name));
                self.note(log::Kind::Ipod, said.clone());
                self.set_notice(said);
                self.reread_device();
            }
            Err(e) => self.set_status(format!("{e}")),
        }
    }

    /// „bericht speichern": the report on the device — see
    /// `crate::ipod::report` — onto the desktop, and shown there, to be sent
    /// along.
    pub fn save_device_report(&mut self) {
        let Some(mount) = self.attached.as_ref().map(|a| a.mount.clone()) else { return };
        let library = self
            .db
            .get_tracks(None, None, SortField::Artist, SortOrder::Ascending, None)
            .unwrap_or_default();
        let loud = crate::ipod::sync::soundcheck_table(&self.db);
        let done = crate::ipod::IpodDevice::at(&mount).and_then(|device| {
            let info = crate::ipod::device_info::DeviceInfo::read(&mount);
            let db = device.read_database()?;
            let plan = crate::ipod::sync::plan(&library, &db, info.generation, &loud);
            let said = crate::ipod::report::write(&device, &info, &db, Some(&plan));
            let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
            let desktop = home.join("Desktop");
            let dir = if desktop.is_dir() { desktop } else { home };
            let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M");
            let path = dir.join(format!("kessler-ipod-report-{stamp}.txt"));
            std::fs::write(&path, said)?;
            Ok(path)
        });
        match done {
            Ok(path) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let said = tr!("bericht gespeichert: {}", name);
                self.note(log::Kind::Ipod, said.clone());
                self.set_notice(said);
                self.report_said = Some(tr!("bericht gespeichert: {}", crate::gui::menu::shorten(&path)));
                let _ = crate::gui::reveal::show(&path);
            }
            Err(e) => {
                self.report_said = Some(format!("{e}"));
                self.set_status(format!("{e}"));
            }
        }
    }

    /// „aufräumen" in the device's column and in the menu: the files on it that its database
    /// does not list — a sync broken off before the database was written left
    /// them, taking room and showing nowhere — taken off. Not while a sync
    /// runs, which has files on their way that are not listed yet.
    pub fn tidy_device(&mut self) {
        if self.copying() {
            self.say_tidied(tr!("auf den ipod wird gerade kopiert").to_string());
            return;
        }
        let Some(mount) = self.attached.as_ref().map(|a| a.mount.clone()) else { return };
        let done = crate::ipod::IpodDevice::at(&mount).and_then(|device| crate::ipod::sync::remove_unlisted(&device));
        match done {
            Ok((0, _)) => self.say_tidied(tr!("nichts aufzuräumen").to_string()),
            Ok((count, bytes)) => {
                let said = tr!("{} unbekannte dateien entfernt ({})", text::count(count as u64), crate::ipod::format_bytes(bytes));
                self.note(log::Kind::Ipod, said.clone());
                self.say_tidied(said);
            }
            Err(e) => self.say_tidied(format!("{e}")),
        }
    }

    /// What tidying came to, in the status line and under the menu's row.
    fn say_tidied(&mut self, said: String) {
        self.tidy_said = Some(said.clone());
        self.set_status(said);
    }

    /// A model chosen for a device that cannot say which it is: written to
    /// it, and the device read again, known now.
    pub fn choose_device_model(&mut self, generation: crate::ipod::device_info::Generation) {
        self.choosing_model = false;
        let Some(mount) = self.attached.as_ref().map(|a| a.mount.clone()) else { return };
        match crate::ipod::device_info::write_model(&mount, generation) {
            Ok(()) => {
                let said = tr!("modell gesetzt: {}", generation.label());
                self.note(log::Kind::Ipod, said.clone());
                self.set_status(said);
                self.device_summary = None;
                self.reread_device();
            }
            Err(e) => self.set_status(format!("{e}")),
        }
    }

    /// Typing the device's name: enter writes it, escape leaves it as it was.
    pub(in crate::gui) fn handle_naming_keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        const NONE: Modifiers = Modifiers::NONE;
        let pressed = |m: Modifiers, k: Key| -> bool { ctx.input_mut(|i| i.consume_key(m, k)) };
        if pressed(NONE, Key::Escape) {
            self.naming_device = None;
            return;
        }
        if pressed(NONE, Key::Enter) {
            self.rename_device();
            return;
        }
        if let Some(entry) = self.naming_device.as_mut() {
            type_into(ctx, entry);
        }
    }

    /// Work out what sending these tracks to the device would do.
    ///
    /// Nothing is written here. The plan is a reading of both sides — what is
    /// already there, what would be copied, what this generation cannot play,
    /// what has gone missing off the disk since the last scan — and it goes on
    /// screen to be read before anybody says yes.
    pub fn plan_transfer(
        &mut self,
        tracks: Vec<Track>,
        what: String,
        lists: Vec<crate::ipod::sync::DeviceList>,
    ) -> Result<()> {
        let Some(attached) = &self.attached else {
            self.set_status(tr!("kein ipod angesteckt"));
            return Ok(());
        };
        if !self.config.ui.music {
            self.set_status(tr!("die musik ist ausgeschaltet — kein abgleich mit dem ipod"));
            return Ok(());
        }
        if tracks.is_empty() {
            self.set_status(tr!("nichts ausgewählt"));
            return Ok(());
        }

        let device = crate::ipod::IpodDevice::at(&attached.mount)?;
        let info = crate::ipod::device_info::DeviceInfo::read(&attached.mount);
        if let Err(why) = info.writable() {
            self.set_status(why);
            return Ok(());
        }

        let on_device = device.read_database()?;
        let loud = crate::ipod::sync::soundcheck_table(&self.db);
        let whole = self
            .db
            .get_tracks(None, None, SortField::Artist, SortOrder::Ascending, None)
            .unwrap_or_default();
        let mut plan = crate::ipod::sync::plan_in(&tracks, &whole, &on_device, info.generation, &loud);
        for list in lists {
            crate::ipod::sync::plan_list(
                &mut plan,
                list,
                &on_device,
                info.generation,
                self.converts_for_ipod(),
            );
        }
        let can_convert =
            !plan.incompatible.is_empty() && crate::ipod::sync::transcoder_available();

        self.row_menu = None;
        if !self.showing_ipod() {
            self.use_device(true)?;
        }
        self.show_device_panel();
        if self.removal.as_ref().is_some_and(|r| r.going.is_none()) {
            self.removal = None;
        }
        let music_at_start = self.device_summary.as_ref().map_or(0, |s| s.music_bytes);
        self.transfer = Some(Transfer {
            what,
            plan,
            free: device.capacity().map(|(_, free)| free),
            can_convert,
            stage: Stage::Asking,
            music_at_start,
            space_read_at: None,
        });
        Ok(())
    }

    /// Say yes: copy the files, then write the database.
    ///
    /// On a thread of its own, because copying a gigabyte to a twenty-year-old
    /// disk over USB takes minutes and a window that stops answering for
    /// minutes looks broken. What it reports comes back down a channel, the
    /// same way scanning and adding do.
    pub fn run_transfer(&mut self, convert: bool) {
        let Some(transfer) = self.transfer.as_mut() else {
            return;
        };
        if !matches!(transfer.stage, Stage::Asking) {
            return;
        }
        let Some(mount) = self.attached.as_ref().map(|a| a.mount.clone()) else {
            self.set_status(tr!("kein ipod angesteckt"));
            return;
        };
        let plan = std::mem::take(&mut transfer.plan);
        let total = plan.to_copy.len() + if convert { plan.incompatible.len() } else { 0 };

        let (tx, steps) = mpsc::channel();
        let said = tx.clone();
        let target = crate::ipod::sync::Target::from_name(&self.config.ipod_format);
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopping = std::sync::Arc::clone(&stop);
        std::thread::spawn(move || {
            let outcome = (|| -> std::result::Result<(), String> {
                let device =
                    crate::ipod::IpodDevice::at(&mount).map_err(|e| e.to_string())?;
                let info = crate::ipod::device_info::DeviceInfo::read(&mount);
                crate::ipod::sync::apply(&device, &info, plan, convert, target, &stopping, |step| {
                    let _ = said.send(Moved::Along(step));
                })
                .map_err(|e| e.to_string())
            })();
            let _ = tx.send(Moved::Ended(outcome));
        });

        transfer.stage = Stage::Going {
            done: 0,
            total,
            doing: String::new(),
            failed: 0,
            steps,
            stop,
        };
    }

    /// „abbrechen" while it copies: it stops before the next track, and the
    /// database is written for what is across, so nothing copied lies on the
    /// device unlisted.
    pub fn stop_transfer(&mut self) {
        if let Some(Stage::Going { stop, doing, .. }) = self.transfer.as_mut().map(|t| &mut t.stage) {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            *doing = tr!("hält nach diesem titel an…").to_string();
        }
    }

    /// Put the panel away.
    pub fn close_transfer(&mut self) {
        if matches!(
            self.transfer.as_ref().map(|t| &t.stage),
            Some(Stage::Going { .. })
        ) {
            return;
        }
        self.transfer = None;
    }

    /// Whether a transfer is on screen at all.
    pub fn transferring(&self) -> bool {
        self.transfer.is_some()
    }

    /// Why tracks carried from the library cannot be put down on „ipod"
    /// just now, if they cannot. Only what is under way stands in the way:
    /// a plan or a removal waiting for its yes gives way to the new plan.
    pub fn refuses_drops(&self) -> Option<String> {
        let attached = self.attached.as_ref()?;
        if let Some(why) = &attached.refusal {
            return Some(why.clone());
        }
        if self.copying() {
            return Some(tr!("auf den ipod wird gerade kopiert").to_string());
        }
        if self.removal.as_ref().is_some_and(|r| r.going.is_some()) {
            return Some(tr!("vom ipod wird gerade gelöscht").to_string());
        }
        None
    }

    /// Whether files are being copied this moment. A plan waiting for its
    /// yes, or the result of one finished, is not that: tracks dropped on
    /// „ipod" replace it with a plan of their own.
    pub fn copying(&self) -> bool {
        matches!(
            self.transfer.as_ref().map(|t| &t.stage),
            Some(Stage::Going { .. })
        )
    }

    /// Pick up what the worker has said since the last frame.
    /// While the copy runs, the device's free space as it is now — read
    /// twice a second, not every frame: it is a question to the file system.
    /// The bar in the device's column grows with it, the music part by what
    /// has landed since the copy began.
    pub(in crate::gui) fn follow_the_space(&mut self) {
        const EVERY: std::time::Duration = std::time::Duration::from_millis(500);
        let Some(transfer) = self.transfer.as_mut() else {
            return;
        };
        if !matches!(transfer.stage, Stage::Going { .. })
            || transfer.space_read_at.is_some_and(|at| at.elapsed() < EVERY)
        {
            return;
        }
        transfer.space_read_at = Some(std::time::Instant::now());
        let Some(attached) = self.attached.as_mut() else {
            return;
        };
        let Some(space) = crate::ipod::IpodDevice::at(&attached.mount).ok().and_then(|d| d.capacity())
        else {
            return;
        };
        attached.capacity = Some(space);
        if let (Some(summary), Some(was)) = (self.device_summary.as_mut(), transfer.free) {
            summary.music_bytes = transfer.music_at_start + was.saturating_sub(space.1);
        }
    }

    pub(in crate::gui) fn poll_transfer(&mut self) {
        use crate::ipod::sync::SyncProgress;
        self.follow_the_space();
        let Some(transfer) = self.transfer.as_mut() else {
            return;
        };
        let Stage::Going {
            done,
            total,
            doing,
            failed,
            steps,
            ..
        } = &mut transfer.stage
        else {
            return;
        };

        let mut ended: Option<std::result::Result<String, String>> = None;
        while let Ok(moved) = steps.try_recv() {
            match moved {
                Moved::Along(SyncProgress::Copying { index, title, .. })
                | Moved::Along(SyncProgress::Transcoding { index, title, .. }) => {
                    *done = index;
                    *doing = title;
                }
                Moved::Along(SyncProgress::CopyFailed { .. }) => *failed += 1,
                Moved::Along(SyncProgress::WritingDatabase) => {
                    *done = *total;
                    *doing = tr!("datenbank").to_string();
                }
                Moved::Along(SyncProgress::Done {
                    copied,
                    failed: f,
                    lists,
                    retagged,
                    dropped,
                    stopped,
                }) => {
                    let mut parts: Vec<String> = Vec::new();
                    match copied {
                        0 => {}
                        1 => parts.push(tr!("1 titel überspielt").to_string()),
                        n => parts.push(tr!("{} titel überspielt", text::count(n as u64))),
                    }
                    if f > 0 {
                        parts.push(tr!("{} nicht", text::count(f as u64)));
                    }
                    if retagged > 0 {
                        parts.push(tr!("{} titel aktualisiert", text::count(retagged as u64)));
                    }
                    if lists > 0 {
                        parts.push(tr!("playlist neu").to_string());
                    }
                    if dropped > 0 {
                        parts.push(tr!("{} alte playlists entfernt", text::count(dropped as u64)));
                    }
                    let said = if parts.is_empty() {
                        tr!("überspielt").to_string()
                    } else {
                        parts.join(", ")
                    };
                    let said = if stopped { tr!("abgebrochen — {}", said) } else { said };
                    ended = Some(Ok(said));
                }
                Moved::Along(SyncProgress::BackedUp(_)) => {}
                Moved::Ended(Ok(())) => {
                    ended.get_or_insert_with(|| Ok(tr!("überspielt").to_string()));
                }
                Moved::Ended(Err(why)) => ended = Some(Err(why)),
            }
        }

        let Some(outcome) = ended else {
            return;
        };
        let said = match &outcome {
            Ok(said) => said.clone(),
            Err(why) => tr!("überspielen fehlgeschlagen: {}", why),
        };
        transfer.stage = Stage::Done(outcome);
        self.note(log::Kind::Ipod, said);
        self.reread_device();
    }

    /// Read the attached device again, in place.
    ///
    /// After a transfer: the shelf it stands for has changed, and the watcher
    /// only looks for devices arriving and leaving, not for their contents.
    pub(in crate::gui) fn reread_device(&mut self) {
        let Some(mount) = self.attached.as_ref().map(|a| a.mount.clone()) else {
            return;
        };
        let Ok(device) = crate::ipod::IpodDevice::at(&mount) else {
            return;
        };
        let Ok(db) = device.read_database() else {
            return;
        };
        let info = crate::ipod::device_info::DeviceInfo::read(&mount);
        self.attached = Some(attached::Attached::read(
            device.name.clone(),
            mount,
            &db,
            device.capacity(),
            &info,
        ));
        if self.device_open {
            self.refresh_device_summary();
        }
        let _ = self.reload_all();
    }

    /// : asked in the iPod's column, with how much room it gives back, before
    /// anything goes.
    pub fn ask_to_remove(&mut self, tracks: Vec<Track>, what: String) {
        let Some(device) = &self.attached else { return };
        if let Some(why) = &device.refusal {
            self.set_status(why.clone());
            return;
        }
        if tracks.is_empty() {
            return;
        }
        let bytes = tracks.iter().map(|t| t.file_size).sum();
        let ids = tracks.iter().map(|t| t.id as u32).collect();
        self.removal = Some(device::Removal { ids, what, bytes, going: None });
        self.show_device_panel();
    }

    /// „entfernen", pressed.
    pub fn run_removal(&mut self) {
        let Some(mount) = self.attached.as_ref().map(|a| a.mount.clone()) else { return };
        let Some(removal) = self.removal.as_mut() else { return };
        if removal.going.is_some() {
            return;
        }
        let ids = removal.ids.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = crate::ipod::IpodDevice::at(&mount).and_then(|device| {
                let info = crate::ipod::device_info::DeviceInfo::read(&mount);
                crate::ipod::sync::remove(&device, &info, &ids)
            });
            let _ = tx.send(result);
        });
        removal.going = Some(rx);
    }

    pub(in crate::gui) fn poll_removal(&mut self) {
        let Some(rx) = self.removal.as_ref().and_then(|r| r.going.as_ref()) else { return };
        let answer = match rx.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err(crate::error::KesslerError::Ipod(tr!("entfernen abgebrochen").into()))
            }
        };
        self.removal = None;
        match answer {
            Ok(done) => {
                let mut said = tr!(
                    "{} titel vom ipod entfernt · {} frei geworden",
                    text::count(done.tracks as u64),
                    crate::ipod::format_bytes(done.bytes)
                );
                if done.files_left > 0 {
                    said = format!("{said} · {}", tr!("{} dateien blieben liegen", text::count(done.files_left as u64)));
                }
                self.note(log::Kind::Ipod, said.clone());
                self.set_notice(said);
                self.reread_device();
                self.refresh_device_summary();
            }
            Err(e) => {
                self.note(log::Kind::Ipod, tr!("entfernen fehlgeschlagen: {}", e));
                self.set_status(format!("{e}"));
            }
        }
    }
}

/// One field's keys while it is typed into, other than escape and enter,
/// which the field's own owner answers: the caret, marking all, deleting,
/// and what is typed.
pub(in crate::gui) fn type_into(ctx: &egui::Context, entry: &mut crate::gui::tagedit::Entry) {
    use egui::{Key, Modifiers};
    const NONE: Modifiers = Modifiers::NONE;
    let taken = |m: Modifiers, k: Key| -> usize { ctx.input_mut(|i| i.count_and_consume_key(m, k)) };
    let pressed = |m: Modifiers, k: Key| -> bool { ctx.input_mut(|i| i.consume_key(m, k)) };
    let all = pressed(Modifiers::COMMAND, Key::A);
    let cleared = pressed(Modifiers::COMMAND, Key::Backspace);
    let typed = crate::gui::typed(ctx, false);
    if all {
        entry.mark_all();
    }
    if cleared {
        entry.clear();
    }
    for _ in 0..taken(NONE, Key::ArrowLeft) {
        entry.left();
    }
    for _ in 0..taken(NONE, Key::ArrowRight) {
        entry.right();
    }
    if pressed(NONE, Key::Home) || pressed(NONE, Key::ArrowUp) {
        entry.home();
    }
    if pressed(NONE, Key::End) || pressed(NONE, Key::ArrowDown) {
        entry.end();
    }
    for _ in 0..taken(NONE, Key::Backspace) {
        entry.backspace();
    }
    for _ in 0..taken(NONE, Key::Delete) {
        entry.delete();
    }
    if !typed.is_empty() {
        entry.insert(&typed);
    }
}
