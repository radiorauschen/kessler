//! „aufs iphone": tracks, records or an artist's whole run sent to kessler
//! on the iPhone by way of the abgleich folder. The files are copied into
//! `zum iphone/<artist>/<album>/` beside `kessler-sync.json`; the phone takes
//! them into its own library at its next look and empties the folder again.
//! No account, no server, nothing on the network but the folder's own
//! keeping-alike. The rules are in `docs/sync.md`.
//!
//! Or, chosen in the menu, over the home network: see [`super::phone_wlan`].

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::db::models::Track;
use crate::gui::GuiApp;

/// The folder beside the sync file that the phone empties.
pub const INBOX: &str = "zum iphone";

/// What the phone plays: AVFoundation's kinds, and Ogg only where it holds
/// Opus.
const PLAYS: &[&str] = &["mp3", "m4a", "m4b", "aac", "alac", "flac", "wav", "aif", "aiff", "caf", "opus"];

/// How a sending went.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Sent {
    /// Files copied now.
    pub copied: usize,
    /// Already waiting there, the same size: not copied again.
    pub waiting: usize,
    /// Of a kind the phone does not play (Ogg Vorbis, WMA …).
    pub unplayable: usize,
    /// Could not be read or written.
    pub failed: usize,
    /// On the phone already, the same: not sent again.
    pub on_phone: usize,
}

/// A file's mark for the phone: its key — the same file here, whatever its
/// tags say, so a new version on the phone takes the old one's place — and
/// its stamp, size and time of change, which edited tags move on. The phone
/// keeps both and says in the sync file what it holds; see `docs/sync.md`.
pub fn mark(path: &Path) -> Option<(String, String)> {
    let meta = std::fs::metadata(path).ok()?;
    let changed = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let key = sha1_smol::Sha1::from(path.to_string_lossy().as_bytes()).digest().to_string()[..16].to_string();
    Some((key, format!("{}-{changed}", meta.len())))
}

/// Whether the phone holds this file already, as it is here.
fn on_phone(path: &Path, has: &BTreeMap<String, String>) -> bool {
    mark(path).is_some_and(|(key, stamp)| has.get(&key) == Some(&stamp))
}

/// Whether the phone plays this file. An Ogg file is looked into: Opus plays,
/// Vorbis does not.
fn plays(path: &Path) -> bool {
    let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if PLAYS.contains(&kind.as_str()) {
        return true;
    }
    if kind == "ogg" || kind == "oga" {
        use std::io::Read;
        let mut head = [0u8; 128];
        let read = std::fs::File::open(path).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
        return head[..read].windows(8).any(|w| w == b"OpusHead");
    }
    false
}

/// A name made safe for a folder on any of the systems the folder passes
/// through: no separators, no characters Windows or iCloud refuse, no
/// leading dot (the phone leaves hidden files alone), not empty.
fn safe(name: &str, otherwise: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.').trim_end_matches('.').trim();
    if cleaned.is_empty() { otherwise.to_string() } else { cleaned.to_string() }
}

/// Where a track goes, on the phone as in the inbox: by the record's
/// artist, so a compilation stays one folder, then the record.
fn place(track: &Track) -> Option<String> {
    let artist = if track.album_artist.trim().is_empty() { &track.artist } else { &track.album_artist };
    let name = track.path.file_name()?.to_str()?;
    Some(format!("{}/{}/{}", safe(artist, "unbekannt"), safe(&track.album, "ohne album"), safe(name, "titel")))
}

/// Copy the tracks into the inbox of `folder`. Each file is written under
/// a hidden name first and then renamed, so the phone never takes half of
/// one; beside it, hidden too, its mark (`.<name>.kessler`). A record's
/// picture in its folder goes along. What the phone holds already, the same
/// (`has`, from the sync file), is not sent again.
pub fn send(folder: &Path, tracks: &[Track], has: &BTreeMap<String, String>) -> Sent {
    let inbox = folder.join(INBOX);
    let mut sent = Sent::default();
    let mut pictured: HashSet<PathBuf> = HashSet::new();
    for track in tracks {
        if !plays(&track.path) {
            sent.unplayable += 1;
            continue;
        }
        if on_phone(&track.path, has) {
            sent.on_phone += 1;
            continue;
        }
        let Some(target) = place(track).map(|path| inbox.join(path)) else {
            sent.failed += 1;
            continue;
        };
        if let (Some((key, stamp)), Some(dir), Some(name)) =
            (mark(&track.path), target.parent(), target.file_name().and_then(|n| n.to_str()))
        {
            let said = format!("{{\"key\":\"{key}\",\"stamp\":\"{stamp}\"}}");
            let _ = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(dir.join(format!(".{name}.kessler")), said));
        }
        let size = std::fs::metadata(&track.path).map(|m| m.len()).ok();
        if size.is_some() && std::fs::metadata(&target).map(|m| m.len()).ok() == size {
            sent.waiting += 1;
            continue;
        }
        if copy(&track.path, &target).is_ok() {
            sent.copied += 1;
        } else {
            sent.failed += 1;
            continue;
        }
        if let (Some(from), Some(to)) = (track.path.parent(), target.parent()) {
            if pictured.insert(to.to_path_buf()) {
                if let Some(picture) = cover_in(from) {
                    if let Some(name) = picture.file_name() {
                        let _ = copy(&picture, &to.join(name));
                    }
                }
            }
        }
    }
    sent
}

/// The picture a record's folder holds, by the names the scanner reads.
fn cover_in(dir: &Path) -> Option<PathBuf> {
    ["cover.jpg", "cover.png", "folder.jpg", "folder.png", "front.jpg", "front.png"]
        .iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    let dir = to.parent().ok_or_else(|| std::io::Error::other("no folder"))?;
    std::fs::create_dir_all(dir)?;
    let name = to.file_name().and_then(|n| n.to_str()).unwrap_or("titel");
    let half = dir.join(format!(".{name}.part"));
    let copied = std::fs::copy(from, &half).and_then(|_| std::fs::rename(&half, to));
    if copied.is_err() {
        let _ = std::fs::remove_file(&half);
    }
    copied
}

/// The sending under way, on a thread of its own: a record of flac files
/// takes longer than a frame.
#[derive(Default)]
pub struct PhoneWatch {
    running: Option<Receiver<Sent>>,
    /// The files offered over the home network, and the server for them.
    pub wlan: super::phone_wlan::Wlan,
}

/// How „aufs iphone" goes, as the menu sets it (`[ui] to_phone`).
pub const BY_FOLDER: &str = "ordner";
pub const BY_WLAN: &str = "wlan (beta)";

impl GuiApp {
    fn by_wlan(&self) -> bool {
        self.config.ui.to_phone == BY_WLAN
    }

    /// Whether „aufs iphone" can be offered: over the home network always,
    /// through the folder only with one chosen.
    pub(in crate::gui) fn can_send_to_phone(&self) -> bool {
        self.to_phone_on() && (self.by_wlan() || self.sync_folder().is_some())
    }

    /// Whether „aufs iphone" is switched on: off, it is not in the right-click
    /// menu and its part of the menu is only the switch.
    pub(in crate::gui) fn to_phone_on(&self) -> bool {
        self.config.ui.to_phone_on.unwrap_or(self.by_wlan() || self.config.sync_folder.is_some())
    }

    /// Send these tracks to the phone, and say what is under way.
    pub(in crate::gui) fn send_to_phone(&mut self, tracks: Vec<Track>) {
        if self.by_wlan() {
            self.offer_to_phone(tracks);
            return;
        }
        let Some(folder) = self.sync_folder() else { return };
        if self.phone.running.is_some() {
            self.set_status(tr!("es wird schon etwas aufs iphone gelegt"));
            return;
        }
        let tracks: Vec<Track> = tracks.into_iter().filter(|t| t.id >= 0).collect();
        if tracks.is_empty() {
            return;
        }
        self.set_status(tr!("legt {} titel fürs iphone bereit…", crate::gui::text::count(tracks.len() as u64)));
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let has = crate::sync::phone_has(&folder);
            let _ = tx.send(send(&folder, &tracks, &has));
        });
        self.phone.running = Some(rx);
    }

    /// Over the home network: the files put on the shelf the phone fetches
    /// from, nothing copied.
    fn offer_to_phone(&mut self, tracks: Vec<Track>) {
        let tracks: Vec<Track> = tracks.into_iter().filter(|t| t.id >= 0).collect();
        let unplayable = tracks.iter().filter(|t| !plays(&t.path)).count();
        let has = self.sync_folder().as_deref().map(crate::sync::phone_has).unwrap_or_default();
        let on_phone_already = tracks.iter().filter(|t| plays(&t.path) && on_phone(&t.path, &has)).count();
        let files: Vec<super::phone_wlan::Offered> = tracks
            .iter()
            .filter(|t| plays(&t.path) && !on_phone(&t.path, &has))
            .filter_map(|t| {
                let path = place(t)?;
                let (key, stamp) = mark(&t.path).unwrap_or_default();
                Some(super::phone_wlan::Offered { from: t.path.clone(), path, key, stamp })
            })
            .collect();
        if files.is_empty() && unplayable == 0 {
            if on_phone_already > 0 {
                self.set_notice(tr!("{} schon auf dem iphone", crate::gui::text::count(on_phone_already as u64)));
            }
            return;
        }
        match self.phone.wlan.offer(files) {
            Ok(_) => {
                let waiting = self.phone.wlan.waiting();
                let mut said = tr!("{} titel warten aufs iphone im wlan", crate::gui::text::count(waiting as u64));
                if unplayable > 0 {
                    said = format!("{said} · {}", tr!("{} spielt das iphone nicht", crate::gui::text::count(unplayable as u64)));
                }
                if on_phone_already > 0 {
                    said = format!("{said} · {}", tr!("{} schon auf dem iphone", crate::gui::text::count(on_phone_already as u64)));
                }
                self.set_notice(said);
            }
            Err(e) => self.set_status(tr!("wlan fürs iphone geht nicht: {}", e)),
        }
    }

    /// Every frame: what a finished sending came to, said once; the server
    /// for the home network stopped once nothing waits.
    pub(in crate::gui) fn tend_phone(&mut self, ctx: &eframe::egui::Context) {
        if self.phone.wlan.offering() {
            let before = self.phone.wlan.waiting();
            self.phone.wlan.tend();
            if !self.phone.wlan.offering() && before == 0 {
                self.set_notice(tr!("das iphone hat alle titel"));
            }
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
        }
        let Some(rx) = &self.phone.running else { return };
        match rx.try_recv() {
            Ok(sent) => {
                self.phone.running = None;
                let said = said(&sent);
                self.set_notice(said);
                self.sync_now();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(300)),
            Err(TryRecvError::Disconnected) => self.phone.running = None,
        }
    }
}

/// A sending in words: what went, and what did not and why.
fn said(sent: &Sent) -> String {
    use crate::gui::text::count;
    let mut parts = Vec::new();
    let ready = sent.copied + sent.waiting;
    if ready > 0 {
        parts.push(tr!("{} titel liegen fürs iphone bereit", count(ready as u64)));
    }
    if sent.on_phone > 0 {
        parts.push(tr!("{} schon auf dem iphone", count(sent.on_phone as u64)));
    }
    if sent.unplayable > 0 {
        parts.push(tr!("{} spielt das iphone nicht", count(sent.unplayable as u64)));
    }
    if sent.failed > 0 {
        parts.push(tr!("{} nicht kopiert", count(sent.failed as u64)));
    }
    if parts.is_empty() {
        return tr!("nichts fürs iphone").to_string();
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(path: PathBuf, artist: &str, album_artist: &str, album: &str) -> Track {
        Track {
            id: 1,
            path,
            title: "t".into(),
            artist: artist.into(),
            album_artist: album_artist.into(),
            album: album.into(),
            genre: String::new(),
            year: None,
            track_number: None,
            disc_number: None,
            duration_secs: 1.0,
            bitrate: None,
            sample_rate: None,
            file_size: 0,
            format: "mp3".into(),
            rating: 0,
            play_count: 0,
            last_played: None,
            date_added: chrono::NaiveDateTime::default(),
            date_modified: chrono::NaiveDateTime::default(),
            file_hash: None,
            has_artwork: false,
        }
    }

    #[test]
    fn names_are_made_safe() {
        assert_eq!(safe("ac/dc: live?", "x"), "ac_dc_ live_");
        assert_eq!(safe("  ..hidden. ", "x"), "hidden");
        assert_eq!(safe("", "unbekannt"), "unbekannt");
    }

    #[test]
    fn sends_by_record_artist_with_the_cover_and_not_twice() {
        let root = std::env::temp_dir().join(format!("kessler-phone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let music = root.join("music/various/mix");
        std::fs::create_dir_all(&music).unwrap();
        std::fs::write(music.join("01 a.mp3"), b"aaaa").unwrap();
        std::fs::write(music.join("02 b.flac"), b"bbbb").unwrap();
        std::fs::write(music.join("03 c.ogg"), b"OggS....\x01vorbis").unwrap();
        std::fs::write(music.join("04 d.ogg"), b"OggS....OpusHead").unwrap();
        std::fs::write(music.join("cover.jpg"), b"jpg").unwrap();
        let folder = root.join("sync");
        let tracks: Vec<Track> = ["01 a.mp3", "02 b.flac", "03 c.ogg", "04 d.ogg"]
            .iter()
            .map(|name| track(music.join(name), "someone", "various artists", "mix"))
            .collect();

        let sent = send(&folder, &tracks, &BTreeMap::new());
        assert_eq!(sent, Sent { copied: 3, waiting: 0, unplayable: 1, failed: 0, on_phone: 0 });
        let record = folder.join(INBOX).join("various artists").join("mix");
        assert!(record.join("01 a.mp3").is_file());
        assert!(record.join("04 d.ogg").is_file());
        assert!(!record.join("03 c.ogg").exists());
        assert!(record.join("cover.jpg").is_file());
        let hidden: Vec<String> = std::fs::read_dir(&record)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with('.'))
            .collect();
        assert!(hidden.iter().all(|n| n.ends_with(".kessler")), "{hidden:?}");
        let (key, stamp) = mark(&music.join("01 a.mp3")).unwrap();
        let said = std::fs::read_to_string(record.join(".01 a.mp3.kessler")).unwrap();
        assert_eq!(said, format!("{{\"key\":\"{key}\",\"stamp\":\"{stamp}\"}}"));

        let again = send(&folder, &tracks, &BTreeMap::new());
        assert_eq!(again, Sent { copied: 0, waiting: 3, unplayable: 1, failed: 0, on_phone: 0 });

        let _ = std::fs::remove_dir_all(folder.join(INBOX));
        let has = BTreeMap::from([(key, stamp)]);
        let held = send(&folder, &tracks, &has);
        assert_eq!(held, Sent { copied: 2, waiting: 0, unplayable: 1, failed: 0, on_phone: 1 });
        assert!(!record.join("01 a.mp3").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
