//! What is known here about the artists, laid beside the sync file for
//! kessler on the iPhone: the texts, facts, similar artists, links, the
//! person's own notes, and the square pictures. It is the person's own
//! collection, copied only between their own machines through their own
//! folder, and only while the phone asks for it (`iphone.artists` in the
//! sync file); asked no longer, the folder goes again. The phone never
//! writes in it. The rules are in `docs/sync.md`.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use crate::library::artistinfo::{self, ArtistInfo};
use crate::sync::{quoted, write_new};

/// The folder beside the sync file.
pub const FOLDER: &str = "künstler";

/// The file in it.
pub const FILE: &str = "kessler-künstler.json";

/// The most similar artists written for each: the phone shows a few, and
/// more only make the file larger.
const MOST_SIMILAR: usize = 30;
/// The most occupations written for each.
const MOST_JOBS: usize = 60;

/// The longest text written, in characters: as much as the phone takes.
const LONGEST_TEXT: usize = 20_000;

/// What was last laid out: the artists' folder as it stood then, so a look
/// with nothing changed there reads none of the files again.
static LAID: Mutex<Option<(PathBuf, SystemTime)>> = Mutex::new(None);

/// After each look of the abgleich: the artists laid out in `folder` while
/// the phone wants them, taken away when it no longer does. Errors are
/// logged and left for the next look.
pub fn tend(folder: &Path, artists: &Path) {
    let out = folder.join(FOLDER);
    if !crate::sync::phone_wants_artists() {
        *LAID.lock().unwrap() = None;
        let gone = match std::fs::symlink_metadata(&out) {
            Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(&out),
            Ok(meta) if meta.file_type().is_symlink() => std::fs::remove_file(&out),
            _ => Ok(()),
        };
        if let Err(e) = gone {
            tracing::warn!("abgleich, künstler: {e}");
        }
        return;
    }
    let stands = stands(artists);
    let laid = LAID.lock().unwrap().clone();
    if let (Some(stands), Some((was_folder, was))) = (stands, &laid) {
        if *was_folder == out && *was == stands && out.join(FILE).exists() {
            return;
        }
    }
    match lay_out(&out, artists) {
        Ok(()) => *LAID.lock().unwrap() = stands.map(|s| (out, s)),
        Err(e) => tracing::warn!("abgleich, künstler: {e}"),
    }
}

/// When anything in the artists' folder last changed: the folder's own time
/// says only that a file came or went, not that one was written over in
/// place, as a picture replaced is.
fn stands(artists: &Path) -> Option<SystemTime> {
    let mut latest = std::fs::metadata(artists).and_then(|m| m.modified()).ok()?;
    for item in std::fs::read_dir(artists).ok()?.flatten() {
        if let Ok(changed) = item.metadata().and_then(|m| m.modified()) {
            latest = latest.max(changed);
        }
    }
    Some(latest)
}

/// The file and the pictures, written where they differ from what is there.
pub fn lay_out(out: &Path, artists: &Path) -> std::io::Result<()> {
    own_folder(out)?;
    let mut entries: Vec<(String, String)> = Vec::new();
    let mut pictures: HashSet<String> = HashSet::new();
    for (key, info) in collection(artists) {
        let picture = artistinfo::picture_path(artists, key);
        let mut shown = None;
        if let Ok(meta) = std::fs::metadata(&picture) {
            let name = format!("{key:016x}.jpg");
            let stamp = stamp(&meta);
            if copy_picture(&picture, &out.join(&name), &meta)? {
                pictures.insert(name.clone());
                shown = Some((name, stamp));
            }
        }
        if let Some(entry) = entry(&info, shown.as_ref()) {
            entries.push((info.name.to_lowercase(), entry));
        }
    }
    entries.sort();
    let entries: Vec<String> = entries.into_iter().map(|(_, e)| e).collect();
    let text = format!(
        "{{\n  \"format\": 1,\n  \"by\": {},\n  \"artists\": [\n    {}\n  ]\n}}\n",
        quoted(if cfg!(target_os = "macos") { "mac" } else { "linux" }),
        entries.join(",\n    ")
    );
    let file = out.join(FILE);
    if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
        let aside = out.join(format!(".{FILE}.part"));
        write_new(&aside, text.as_bytes())?;
        std::fs::rename(&aside, &file)?;
    }
    for item in std::fs::read_dir(out)?.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if is_picture_name(&name) && !pictures.contains(&name) {
            let _ = std::fs::remove_file(item.path());
        }
    }
    Ok(())
}

/// The folder made where it is missing, and a real folder of its own: a
/// link left under its name by whoever can write in the sync folder would
/// have the file written, and old pictures cleared, wherever it pointed.
/// Such a link goes (the link only); anything else not a folder is an error.
fn own_folder(out: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(out).is_ok_and(|m| m.file_type().is_symlink()) {
        std::fs::remove_file(out)?;
    }
    if let Err(e) = std::fs::create_dir(out) {
        if e.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(e);
        }
    }
    if std::fs::symlink_metadata(out)?.is_dir() {
        Ok(())
    } else {
        Err(std::io::Error::other("künstler is not a folder"))
    }
}

/// `<16 hex>.jpg`, the names the pictures are written under.
fn is_picture_name(name: &str) -> bool {
    name.strip_suffix(".jpg").is_some_and(|hex| hex.len() == 16 && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// Every artist kept here, by key: one file each, named by the key.
fn collection(artists: &Path) -> BTreeMap<u64, ArtistInfo> {
    let mut found = BTreeMap::new();
    let Ok(items) = std::fs::read_dir(artists) else { return found };
    for item in items.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        let Some(hex) = name.strip_suffix(".toml").filter(|h| h.len() == 16) else { continue };
        let Ok(key) = u64::from_str_radix(hex, 16) else { continue };
        if let Some(info) = artistinfo::load(artists, key).filter(|i| !i.name.trim().is_empty()) {
            found.insert(key, info);
        }
    }
    found
}

/// `<size>-<seconds>`: a new one fetches the picture again.
fn stamp(meta: &std::fs::Metadata) -> String {
    let secs = meta.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    format!("{}-{secs}", meta.len())
}

/// The picture copied unless the one there is as large and no older; under a
/// hidden name first, so the phone never takes half of one.
fn copy_picture(from: &Path, to: &Path, meta: &std::fs::Metadata) -> std::io::Result<bool> {
    if let Ok(there) = std::fs::symlink_metadata(to).and_then(|m| if m.is_file() { Ok(m) } else { Err(std::io::Error::other("not a file")) }) {
        let newer = match (meta.modified(), there.modified()) {
            (Ok(here), Ok(there)) => here > there,
            _ => true,
        };
        if there.len() == meta.len() && !newer {
            return Ok(true);
        }
    }
    let Ok(bytes) = std::fs::read(from) else { return Ok(false) };
    let name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let aside = to.with_file_name(format!(".{name}.part"));
    write_new(&aside, &bytes)?;
    std::fs::rename(&aside, to)?;
    Ok(true)
}

fn clipped(text: &str) -> String {
    text.chars().take(LONGEST_TEXT).collect()
}

/// One artist as a line of the file, or nothing when nothing is known of
/// them worth carrying.
fn entry(info: &ArtistInfo, picture: Option<&(String, String)>) -> Option<String> {
    let found = &info.found;
    let mut about: Vec<String> = found
        .told
        .iter()
        .filter(|t| !t.text.trim().is_empty())
        .map(|t| format!("{{ \"lang\": {}, \"text\": {}, \"from\": {} }}", quoted(&t.lang), quoted(&clipped(&t.text)), quoted(&t.from)))
        .collect();
    if about.is_empty() && !found.about.trim().is_empty() {
        about.push(format!("{{ \"lang\": \"\", \"text\": {}, \"from\": {} }}", quoted(&clipped(&found.about)), quoted(&found.about_from)));
    }
    let similar: Vec<String> = if found.kin.is_empty() {
        found.similar.iter().take(MOST_SIMILAR).map(|name| format!("{{ \"name\": {}, \"weight\": 0 }}", quoted(name))).collect()
    } else {
        found
            .kin
            .iter()
            .take(MOST_SIMILAR)
            .map(|kin| format!("{{ \"name\": {}, \"weight\": {:.3} }}", quoted(&kin.name), kin.weight.clamp(0.0, 1.0)))
            .collect()
    };
    let mut links: Vec<String> = Vec::new();
    if crate::sync::web(&info.own.link) {
        links.push(format!("{{ \"label\": \"seite\", \"url\": {} }}", quoted(&info.own.link)));
    }
    for link in &found.links {
        if crate::sync::web(&link.url) {
            links.push(format!("{{ \"label\": {}, \"url\": {} }}", quoted(&link.label), quoted(&link.url)));
        }
    }
    let kind = artistinfo::kind_word(&found.kind);
    let kind = if kind.is_empty() { found.kind.as_str() } else { kind };
    let (origin, active, style) = (info.origin(), info.active(), info.style());
    let note = info.own.note.trim();
    if about.is_empty() && similar.is_empty() && picture.is_none() && note.is_empty() && origin.is_empty() && active.is_empty() && kind.is_empty() {
        return None;
    }
    let mut fields = vec![format!("\"name\": {}", quoted(&info.name))];
    for (key, value) in [
        ("kind", kind),
        ("origin", origin),
        ("active", active),
        ("disambiguation", found.disambiguation.as_str()),
        ("style", style.as_str()),
        ("note", note),
    ] {
        if !value.is_empty() {
            fields.push(format!("\"{key}\": {}", quoted(&clipped(value))));
        }
    }
    if !about.is_empty() {
        fields.push(format!("\"about\": [{}]", about.join(", ")));
    }
    if !similar.is_empty() {
        fields.push(format!("\"similar\": [{}]", similar.join(", ")));
    }
    if !links.is_empty() {
        fields.push(format!("\"links\": [{}]", links.join(", ")));
    }
    let jobs: Vec<String> = found.jobs.iter().flatten().take(MOST_JOBS).map(|item| quoted(item)).collect();
    if !jobs.is_empty() {
        fields.push(format!("\"jobs\": [{}]", jobs.join(", ")));
        if !found.form.is_empty() {
            fields.push(format!("\"form\": {}", quoted(&found.form)));
        }
    }
    if let Some((name, stamp)) = picture {
        fields.push(format!("\"picture\": {}", quoted(name)));
        fields.push(format!("\"stamp\": {}", quoted(stamp)));
    }
    Some(format!("{{ {} }}", fields.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::artistinfo::{Found, Kin, Own, Told};

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kessler-artists-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_artist_is_laid_out_with_text_similar_and_picture() {
        let artists = folder("from");
        let out = folder("to").join(FOLDER);
        let info = ArtistInfo {
            name: "Coil".into(),
            found: Found {
                kind: "Group".into(),
                jobs: Some(vec!["Q486748".into()]),
                form: "f".into(),
                origin: "London".into(),
                told: vec![Told { lang: "de".into(), text: "Coil war \"eine\" Band.".into(), from: "wikipedia".into() }],
                kin: vec![Kin { name: "Current 93".into(), weight: 1.0 }],
                links: vec![
                    artistinfo::Link { label: "wikipedia".into(), url: "https://de.wikipedia.org/wiki/Coil".into() },
                    artistinfo::Link { label: "x".into(), url: "javascript:1".into() },
                ],
                ..Default::default()
            },
            own: Own { note: "gekauft in london".into(), ..Default::default() },
            ..Default::default()
        };
        artistinfo::save(&artists, 0xab, &info).unwrap();
        std::fs::write(artistinfo::picture_path(&artists, 0xab), b"jpeg").unwrap();
        artistinfo::save(&artists, 0xcd, &ArtistInfo { name: "Leer".into(), ..Default::default() }).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("00000000000000ff.jpg"), b"old").unwrap();

        lay_out(&out, &artists).unwrap();
        let text = std::fs::read_to_string(out.join(FILE)).unwrap();
        let json = crate::json::Json::parse(&text).unwrap();
        let list = json.get("artists").and_then(|a| a.as_array()).unwrap();
        assert_eq!(list.len(), 1);
        let coil = &list[0];
        assert_eq!(coil.text("name"), Some("Coil"));
        assert_eq!(coil.text("kind"), Some("gruppe"));
        assert_eq!(coil.list("jobs").first().and_then(|j| j.as_str()), Some("Q486748"));
        assert_eq!(coil.text("form"), Some("f"));
        assert_eq!(coil.text("note"), Some("gekauft in london"));
        assert_eq!(coil.text("picture"), Some("00000000000000ab.jpg"));
        assert_eq!(coil.get("about").and_then(|a| a.as_array()).unwrap()[0].text("text"), Some("Coil war \"eine\" Band."));
        assert_eq!(coil.get("similar").and_then(|a| a.as_array()).unwrap()[0].text("name"), Some("Current 93"));
        assert_eq!(coil.get("links").and_then(|a| a.as_array()).unwrap().len(), 1);
        assert_eq!(std::fs::read(out.join("00000000000000ab.jpg")).unwrap(), b"jpeg");
        assert!(!out.join("00000000000000ff.jpg").exists());
        let written = std::fs::metadata(out.join(FILE)).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        lay_out(&out, &artists).unwrap();
        assert_eq!(std::fs::metadata(out.join(FILE)).unwrap().modified().unwrap(), written);
    }

    /// A picture written over in place leaves the folder's own time as it
    /// was; it still counts as a change, so the phone gets the new one.
    #[test]
    fn a_picture_written_over_counts_as_a_change() {
        let artists = folder("over");
        artistinfo::save(&artists, 0xab, &ArtistInfo { name: "Coil".into(), own: Own { note: "n".into(), ..Default::default() }, ..Default::default() }).unwrap();
        let picture = artistinfo::picture_path(&artists, 0xab);
        std::fs::write(&picture, b"old").unwrap();
        let then = SystemTime::now() - std::time::Duration::from_secs(3600);
        for path in [artists.clone(), picture.clone(), artistinfo::info_path(&artists, 0xab)] {
            std::fs::File::options().write(true).open(&path).or_else(|_| std::fs::File::open(&path)).unwrap().set_modified(then).ok();
        }
        let before = stands(&artists).unwrap();
        std::fs::write(&picture, b"new").unwrap();
        assert!(stands(&artists).unwrap() > before);
    }

    /// A link left under the folder's name is not written through, nor are
    /// pictures cleared where it points; it goes, and the folder is made.
    #[cfg(unix)]
    #[test]
    fn a_link_in_the_folders_place_is_not_followed() {
        let artists = folder("link-from");
        let synced = folder("link-to");
        let elsewhere = folder("link-elsewhere");
        std::fs::write(elsewhere.join("holiday.jpg"), b"keep").unwrap();
        std::fs::write(elsewhere.join("00000000000000ff.jpg"), b"keep").unwrap();
        let out = synced.join(FOLDER);
        std::os::unix::fs::symlink(&elsewhere, &out).unwrap();
        artistinfo::save(&artists, 0xab, &ArtistInfo { name: "Coil".into(), own: Own { note: "n".into(), ..Default::default() }, ..Default::default() }).unwrap();

        lay_out(&out, &artists).unwrap();
        assert!(std::fs::symlink_metadata(&out).unwrap().is_dir());
        assert!(out.join(FILE).exists());
        assert_eq!(std::fs::read(elsewhere.join("holiday.jpg")).unwrap(), b"keep");
        assert_eq!(std::fs::read(elsewhere.join("00000000000000ff.jpg")).unwrap(), b"keep");
        assert!(!elsewhere.join(FILE).exists());
        std::fs::write(out.join("mine.jpg"), b"keep").unwrap();
        lay_out(&out, &artists).unwrap();
        assert!(out.join("mine.jpg").exists());
    }
}
