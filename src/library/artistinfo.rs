//! What is known about an artist: looked up once, kept on disk, added to by
//! hand.
//!
//! A good part of listening is spent in a browser — Wikipedia, last.fm,
//! a search engine — finding out who somebody is. This gathers the answer
//! into one place beside the music and keeps it, so it is there the next
//! time without a network: a picture, where they are from and when they were
//! active, a paragraph about them, the tags and the similar artists last.fm
//! knows, and the links to read further. What the sources do not know, the
//! person fills in: those fields are theirs, and a new search never touches
//! them.
//!
//! The sources, asked side by side, none of which wants anything but the
//! last.fm key the program already has for scrobbling:
//!
//! * **MusicBrainz** — who it is: person or group, origin, years, genres,
//!   and the links to everywhere else (Discogs, Bandcamp, the artist's own
//!   site). Its name match decides whom the rest is about. It is the slow
//!   one, and often too busy to answer.
//! * **Wikidata** — what a person does ([`super::artistjob`]), the articles
//!   about them and a free picture, found by MusicBrainz's number. Until
//!   that is known, the only musician it has of exactly this name is shown.
//! * **Wikipedia**, reached through Wikidata's link rather than by name —
//!   „Coil" by name is a spring — in every language the window speaks: the
//!   paragraph, and a picture when there is a free one.
//! * **Deezer** — a square picture, the likeliest source of one; taken only
//!   when the name is exactly the same. Wikipedia's is kept beside it, uncut,
//!   for showing a picture in its own shape.
//! * **Wikimedia** — who made Wikipedia's picture and under which licence,
//!   for the sources at the foot of the column.
//! * **last.fm**, when a key is set up — tags, similar artists, and its
//!   biography where Wikipedia has none.
//!
//! What has come in so far is handed on at once ([`Early`]), so the column
//! fills in a second or two instead of waiting for the slowest.
//!
//! Through `curl`, like every other request this program makes. Nothing is
//! asked unless the artist is looked at, or a new search is asked for.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::coverart::{encode, fetch, fetch_text, fetch_waiting, Turns};
use crate::error::{KesslerError, Result};
use crate::json::Json;

/// One link to read further, as the panel says it and where it goes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub label: String,
    pub url: String,
}

/// Where a picture is from, as the sources at the foot of the column name
/// it: the source, the page it stands on, and — from Wikimedia — who made it
/// and under which licence.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Credit {
    /// „wikimedia commons", „wikipedia", „deezer"; empty for none.
    pub from: String,
    pub page: String,
    pub author: String,
    pub license: String,
}

/// The pictures a search brought: the square one to show as it is (Deezer's,
/// else Wikipedia's cut to a square), and the one to show in its own shape
/// (Wikipedia's, uncut, else the square one).
#[derive(Debug, Clone, Default)]
pub struct Pictures {
    pub square: Option<Vec<u8>>,
    pub full: Option<Vec<u8>>,
}

impl Pictures {
    pub fn is_some(&self) -> bool {
        self.square.is_some() || self.full.is_some()
    }
}

/// What the sources said, the last time they were asked. Replaced whole by
/// a new search.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Found {
    /// MusicBrainz's id, when it recognised the name.
    pub mbid: String,
    /// „person", „gruppe", …, in the window's words — see [`kind_word`].
    pub kind: String,
    /// Where they are from: the begin area, else the area, else the country.
    pub origin: String,
    /// „1986–2004", „seit 1986", „1946–1994" for a person.
    pub active: String,
    /// MusicBrainz's own few words telling two of the same name apart.
    pub disambiguation: String,
    /// Where the square picture is from, and the one in its own shape.
    pub picture_credit: Credit,
    pub full_credit: Credit,
    /// A paragraph or two about them.
    pub about: String,
    /// Where `about` came from: „wikipedia" or „last.fm".
    pub about_from: String,
    /// The paragraph in each language it was found in — German and English
    /// both, when Wikipedia has both — so switching the window's language
    /// switches the paragraph without asking anyone again. Older files have
    /// only `about`.
    pub told: Vec<Told>,
    /// The languages Wikipedia was asked in, so a paragraph missing in the
    /// window's language is asked for once and not again: German and
    /// English, and Japanese. Empty in older files.
    pub asked: Vec<String>,
    /// Genres and tags, the most agreed-on first.
    pub tags: Vec<String>,
    /// MusicBrainz's genres alone, the most agreed-on first: the style. Its
    /// tags and last.fm's are anyone's words — „seen live", „american".
    /// Empty in older files.
    pub genres: Vec<String>,
    /// Similar artists, by last.fm.
    pub similar: Vec<String>,
    /// Similar artists again, more of them and with how similar each is —
    /// last.fm's `artist.getSimilar`. What the gaps are counted from;
    /// `similar`, from `artist.getInfo`, holds only five and no measure.
    pub kin: Vec<Kin>,
    pub links: Vec<Link>,
    /// For a group, who is or was in it — and where else each of them played.
    pub members: Vec<Tie>,
    /// For a person, the groups they are or were in.
    pub groups: Vec<Tie>,
    /// Wikidata's number for them, where it knows them.
    pub item: String,
    /// What a person does, by Wikidata's numbers, as it lists them — said
    /// through [`super::artistjob`]. `None`: not asked, or no answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jobs: Option<Vec<String>>,
    /// How they are addressed, for the German word: `f`, `m` or nothing.
    pub form: String,
}

/// A paragraph about them in one language, and where it came from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    /// `de`, `en` or `ja`.
    pub lang: String,
    pub text: String,
    /// „wikipedia" or „last.fm".
    pub from: String,
}

impl Found {
    /// The paragraph to show in `lang`: in that language if it was found in
    /// it, else whichever was found — with its language, when that is
    /// known and is not `lang`, so it can be said.
    pub fn about_in(&self, lang: &str) -> (&str, &str, Option<&str>) {
        if let Some(told) = self.told.iter().find(|t| t.lang == lang && !t.text.is_empty()) {
            return (&told.text, &told.from, None);
        }
        let other = self
            .told
            .iter()
            .find(|t| t.text == self.about)
            .map(|t| t.lang.as_str())
            .filter(|l| *l != lang);
        (&self.about, &self.about_from, other)
    }

    /// Whether the paragraph in `lang` could still be found by asking again:
    /// there is none in it, and the last search did not ask in it — a file from
    /// before that language was asked for.
    pub fn lacks(&self, lang: &str) -> bool {
        !self.asked.iter().any(|l| l == lang) && !self.told.iter().any(|t| t.lang == lang && !t.text.is_empty())
    }
}

/// What a search brought, in a few words, for the log.
pub fn summary(found: &Found, pictured: bool) -> String {
    let mut said: Vec<String> = Vec::new();
    if !found.told.is_empty() {
        let langs: Vec<&str> = found.told.iter().map(|t| t.lang.as_str()).collect();
        said.push(tr!("text ({})", langs.join(", ")));
    } else if !found.about.is_empty() {
        said.push(tr!("text").to_string());
    }
    if pictured {
        said.push(tr!("bild").to_string());
    }
    if !found.members.is_empty() {
        said.push(tr!("{} mitglieder", found.members.len()));
    }
    if !found.groups.is_empty() {
        said.push(tr!("{} gruppen", found.groups.len()));
    }
    if !found.similar.is_empty() {
        said.push(tr!("{} ähnliche", found.similar.len()));
    }
    if said.is_empty() && !found.mbid.is_empty() {
        said.push(tr!("erkannt, sonst wenig").to_string());
    }
    said.join(" · ")
}

/// One similar artist and how similar, from 0 to 1 as last.fm says it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kin {
    pub name: String,
    pub weight: f32,
}

/// How many similar artists are asked for. Enough that a gap shared by a
/// few of the library's artists shows up, few enough to keep the files small.
const KIN_ASKED: usize = 30;

/// Somebody in a group, or a group somebody is in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tie {
    pub name: String,
    pub mbid: String,
    /// „1986–", „1995–2004", or nothing when MusicBrainz does not say.
    pub years: String,
    /// Still in it.
    pub current: bool,
    /// For a member: the other groups they are in.
    pub also: Vec<String>,
}

/// What the person wrote in themselves. Never touched by a search; shown in
/// place of what was found wherever it is filled in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub origin: String,
    pub active: String,
    pub style: String,
    pub note: String,
    pub link: String,
    /// The picture is one they chose, and a search leaves it alone.
    pub picture: bool,
}

impl Own {
    pub fn is_empty(&self) -> bool {
        self.origin.is_empty()
            && self.active.is_empty()
            && self.style.is_empty()
            && self.note.is_empty()
            && self.link.is_empty()
    }
}

/// Everything kept about one artist, as it is written to disk.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtistInfo {
    /// The name it was looked up by, as the library spells it.
    pub name: String,
    /// When the sources were last asked, `YYYY-MM-DD`; empty for never.
    pub looked_up: String,
    /// Whether they recognised the name at all.
    pub recognised: bool,
    /// Whether the words were asked for by a search that keeps asking until
    /// their source has answered. Older files may lack a paragraph only
    /// because a source was busy.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub words_sought: bool,
    pub found: Found,
    pub own: Own,
}

impl ArtistInfo {
    /// The person's word where there is one, what was found otherwise.
    pub fn origin(&self) -> &str {
        pick(&self.own.origin, &self.found.origin)
    }

    pub fn active(&self) -> &str {
        pick(&self.own.active, &self.found.active)
    }

    /// What they do, in the window's language: „pianistin". Nothing for a
    /// group, or where Wikidata names no occupation of music.
    pub fn jobs(&self) -> Vec<String> {
        if !self.found.kind.is_empty() && self.found.kind != "person" {
            return Vec::new();
        }
        let born = self.active().get(..4).and_then(|y| y.parse().ok());
        super::artistjob::said(self.found.jobs.as_deref().unwrap_or_default(), &self.found.form, born, crate::lang::current())
    }

    /// What they are, best said by what they do: „pianistin", else „person",
    /// „gruppe" — in the window's language.
    pub fn what(&self) -> String {
        let jobs = self.jobs();
        if jobs.is_empty() { crate::lang::t(&self.found.kind).to_string() } else { jobs.join(tr!(", ")) }
    }

    /// What the sources are still to be asked. Files from before occupations
    /// were asked for hold no word on them; of those, one MusicBrainz said
    /// nothing about may only have met it at a busy moment, and one whose
    /// picture names nobody is owed the credit.
    pub fn wants(&self) -> Wants {
        let found = &self.found;
        let words_lost = !self.words_sought && !found.mbid.is_empty() && found.about.is_empty();
        if self.looked_up.is_empty() || words_lost {
            Wants::All
        } else if found.jobs.is_some() {
            Wants::Nothing
        } else if found.mbid.is_empty() || (found.full_credit.from == "wikipedia" && found.full_credit.page.is_empty()) {
            Wants::All
        } else if found.kind == "person" {
            Wants::Jobs
        } else {
            Wants::Nothing
        }
    }

    /// Their own description of the style, else MusicBrainz's genres, else
    /// the first few tags that name a style.
    pub fn style(&self) -> String {
        if !self.own.style.is_empty() {
            return self.own.style.clone();
        }
        let from = if self.found.genres.is_empty() { &self.found.tags } else { &self.found.genres };
        from.iter().filter(|tag| names_a_style(tag)).take(4).cloned().collect::<Vec<_>>().join(", ")
    }
}

/// See [`ArtistInfo::wants`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wants {
    Nothing,
    /// Only what they do.
    Jobs,
    All,
}

/// Whether a tag names a style rather than something about the listener, the
/// voice or the country — the words people put on artists most that are not
/// a kind of music.
fn names_a_style(tag: &str) -> bool {
    const NOT_STYLES: [&str; 30] = [
        "seen live", "favorites", "favourites", "favorite", "favourite", "my favorite",
        "female vocalists", "female vocalist", "male vocalists", "male vocalist",
        "female vocals", "male vocals", "singer-songwriter-ish", "awesome", "love",
        "beautiful", "american", "british", "english", "german", "french", "canadian",
        "usa", "uk", "us", "check out", "to listen", "spotify", "under 2000 listeners", "all",
    ];
    let tag = tag.trim().to_lowercase();
    !tag.is_empty() && !NOT_STYLES.contains(&tag.as_str())
}

fn pick<'a>(own: &'a str, found: &'a str) -> &'a str {
    if own.trim().is_empty() {
        found
    } else {
        own
    }
}

/// Where everything about one artist is kept, by the folded name the library
/// groups them under.
pub fn key(artist_key: &str) -> u64 {
    super::artwork::key(artist_key, "\u{2}artist")
}

pub fn info_path(dir: &Path, key: u64) -> PathBuf {
    dir.join(format!("{key:016x}.toml"))
}

pub fn picture_path(dir: &Path, key: u64) -> PathBuf {
    dir.join(format!("{key:016x}.jpg"))
}

/// The same picture in its own shape, uncut — or another one that has a shape
/// of its own: Wikipedia's beside Deezer's square.
pub fn full_picture_path(dir: &Path, key: u64) -> PathBuf {
    dir.join(format!("{key:016x}-full.jpg"))
}

/// What is on disk about this artist, if anything.
pub fn load(dir: &Path, key: u64) -> Option<ArtistInfo> {
    let text = std::fs::read_to_string(info_path(dir, key)).ok()?;
    toml::from_str(&text).ok()
}

/// Write it down, whole, by way of a file beside it so a crash never leaves
/// half of one.
pub fn save(dir: &Path, key: u64, info: &ArtistInfo) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = toml::to_string_pretty(info)
        .map_err(|e| KesslerError::Metadata(format!("artist info: {e}")))?;
    let path = info_path(dir, key);
    let temp = path.with_extension("toml-tmp");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, &path)?;
    Ok(())
}

/// A picture of them, cut to a square from its middle and made small: the
/// panel shows a square, and a portrait squeezed into one is a face pulled
/// wide.
pub fn store_picture(dir: &Path, key: u64, raw: &[u8]) -> Result<bool> {
    let Ok(image) = image::load_from_memory(raw) else {
        return Ok(false);
    };
    let side = image.width().min(image.height());
    if side < 32 {
        return Ok(false);
    }
    let square = image.crop_imm(
        (image.width() - side) / 2,
        ((image.height() - side) / 3).min(image.height() - side),
        side,
        side,
    );
    let mut bytes = Vec::new();
    square
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
        .map_err(|e| KesslerError::Metadata(format!("artist picture: {e}")))?;
    let Some(jpeg) = super::artwork::shrink_to_jpeg(&bytes, 400, 85) else {
        return Ok(false);
    };
    std::fs::create_dir_all(dir)?;
    std::fs::write(picture_path(dir, key), jpeg)?;
    store_full_picture(dir, key, raw)?;
    Ok(true)
}

/// A picture as it is, uncut, made small on its longer side: for showing in
/// its own shape.
pub fn store_full_picture(dir: &Path, key: u64, raw: &[u8]) -> Result<bool> {
    let Some(jpeg) = super::artwork::shrink_to_jpeg(raw, FULL_PICTURE_LONGEST, 85) else {
        return Ok(false);
    };
    std::fs::create_dir_all(dir)?;
    std::fs::write(full_picture_path(dir, key), jpeg)?;
    Ok(true)
}

/// How big the uncut picture is kept on its longer side: twice the widest the
/// column shows it, for a Retina screen.
const FULL_PICTURE_LONGEST: u32 = 800;

/// Write down what a search found: in place of what was found before, beside
/// what the person wrote, with the picture unless theirs is one they chose.
/// Returns what is now on disk, and whether the picture changed. Not `whole`
/// — some of it is still out — it does not count as looked up, and is asked
/// for again another time.
pub fn take_in(
    dir: &Path,
    key: u64,
    name: &str,
    found: Found,
    recognised: bool,
    picture: Pictures,
    whole: bool,
) -> Result<(ArtistInfo, bool)> {
    let mut info = load(dir, key).unwrap_or_default();
    info.name = name.to_string();
    info.found = found;
    info.recognised = recognised;
    if whole {
        info.looked_up = chrono::Local::now().format("%Y-%m-%d").to_string();
        info.words_sought = true;
    }
    let mut pictured = false;
    if !info.own.picture {
        if let Some(bytes) = &picture.square {
            pictured = store_picture(dir, key, bytes)?;
        }
        if let Some(bytes) = &picture.full {
            pictured |= store_full_picture(dir, key, bytes)?;
        }
    }
    save(dir, key, &info)?;
    Ok((info, pictured))
}

/// What the sources are still to be asked about this artist.
pub fn wants(dir: &Path, key: u64) -> Wants {
    load(dir, key).map_or(Wants::All, |i| i.wants())
}

/// One artist as a Markdown page: the facts in front matter, so another
/// program — or a later Kessler, reading it back — can take them apart
/// again; then the same as a page to read, with the picture beside it.
pub fn to_markdown(info: &ArtistInfo, picture: Option<&str>) -> String {
    let mut out = String::new();
    let quoted = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    out.push_str("---\n");
    out.push_str(&format!("name: {}\n", quoted(&info.name)));
    for (key, value) in [
        ("kind", info.found.kind.as_str()),
        ("origin", info.origin()),
        ("active", info.active()),
        ("mbid", info.found.mbid.as_str()),
        ("looked_up", info.looked_up.as_str()),
    ] {
        if !value.is_empty() {
            out.push_str(&format!("{key}: {}\n", quoted(value)));
        }
    }
    let style = info.style();
    if !style.is_empty() {
        out.push_str(&format!("style: {}\n", quoted(&style)));
    }
    if !info.found.tags.is_empty() {
        let tags: Vec<String> = info.found.tags.iter().map(|t| quoted(t)).collect();
        out.push_str(&format!("tags: [{}]\n", tags.join(", ")));
    }
    out.push_str("---\n\n");
    out.push_str(&format!("# {}\n\n", info.name));
    if let Some(picture) = picture {
        out.push_str(&format!("![]({})\n\n", picture.replace(' ', "%20")));
    }
    let facts = [
        (crate::lang::t("art"), info.what()),
        (crate::lang::t("herkunft"), info.origin().to_string()),
        (crate::lang::t("aktiv"), info.active().to_string()),
        (crate::lang::t("stil"), style.clone()),
    ];
    let mut any = false;
    for (label, value) in facts {
        if !value.is_empty() {
            out.push_str(&format!("- **{label}:** {value}\n"));
            any = true;
        }
    }
    if any {
        out.push('\n');
    }
    let (about, from, _) = info.found.about_in(crate::lang::current().key());
    if !about.is_empty() {
        out.push_str(&format!("{about}\n\n"));
        if !from.is_empty() {
            out.push_str(&format!("_{}_\n\n", tr!("aus {}", from)));
        }
    }
    if !info.own.note.is_empty() {
        out.push_str(&format!("## {}\n\n{}\n\n", tr!("notiz"), info.own.note));
    }
    let ties = |out: &mut String, heading: &str, ties: &[Tie]| {
        if ties.is_empty() {
            return;
        }
        out.push_str(&format!("## {heading}\n\n"));
        for tie in ties {
            let mut line = format!("- {}", tie.name);
            if !tie.years.is_empty() {
                line.push_str(&format!(" ({})", tie.years));
            }
            if !tie.also.is_empty() {
                line.push_str(&format!(" — {} {}", tr!("auch in"), tie.also.join(", ")));
            }
            out.push_str(&line);
            out.push('\n');
        }
        out.push('\n');
    };
    ties(&mut out, tr!("mitglieder"), &info.found.members);
    ties(&mut out, tr!("in gruppen"), &info.found.groups);
    if !info.found.similar.is_empty() {
        out.push_str(&format!("## {}\n\n", tr!("ähnliche künstler:innen")));
        for name in &info.found.similar {
            out.push_str(&format!("- {name}\n"));
        }
        out.push('\n');
    }
    let mut links = info.found.links.clone();
    if !info.own.link.is_empty() {
        links.insert(0, Link { label: tr!("eigener link").to_string(), url: info.own.link.clone() });
    }
    if !links.is_empty() {
        out.push_str(&format!("## {}\n\n", tr!("mehr lesen")));
        for link in &links {
            out.push_str(&format!("- [{}]({})\n", link.label, link.url));
        }
        out.push('\n');
    }
    out.trim_end().to_string() + "\n"
}

/// A name as a file name: what a file system refuses, and what would make a
/// hidden file, taken out.
fn file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { ' ' } else { c })
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.').trim();
    if cleaned.is_empty() {
        "unbenannt".to_string()
    } else {
        cleaned.chars().take(90).collect()
    }
}

/// Every artist Kessler knows something about, as a Markdown page each in
/// `to`, with their picture beside it. Returns how many were written.
/// Nothing in `to` is overwritten but pages of the same name, which are
/// this export's own from an earlier time.
pub fn export_all(dir: &Path, to: &Path) -> Result<usize> {
    std::fs::create_dir_all(to)?;
    let mut written = 0;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(0);
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    paths.sort();
    for path in paths {
        let Some(info) = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| toml::from_str::<ArtistInfo>(&t).ok())
        else {
            continue;
        };
        if info.name.is_empty() {
            continue;
        }
        let base = file_name(&info.name);
        let picture = path.with_extension("jpg");
        let shown = if picture.is_file() {
            let name = format!("{base}.jpg");
            std::fs::copy(&picture, to.join(&name))?;
            Some(name)
        } else {
            None
        };
        std::fs::write(to.join(format!("{base}.md")), to_markdown(&info, shown.as_deref()))?;
        written += 1;
    }
    Ok(written)
}

fn musicbrainz_artist_endpoint() -> String {
    std::env::var("KESSLER_MB_ARTIST_ENDPOINT")
        .unwrap_or_else(|_| "https://musicbrainz.org/ws/2/artist".to_string())
}

fn wikidata_endpoint() -> String {
    std::env::var("KESSLER_WIKIDATA_ENDPOINT")
        .unwrap_or_else(|_| "https://www.wikidata.org/w/api.php".to_string())
}

/// Wikidata's SPARQL endpoint: what a radio station's page belongs to.
fn sparql_endpoint() -> String {
    std::env::var("KESSLER_WIKIDATA_SPARQL_ENDPOINT")
        .unwrap_or_else(|_| "https://query.wikidata.org/sparql".to_string())
}

/// With `{lang}` where the language goes.
fn wikipedia_endpoint() -> String {
    std::env::var("KESSLER_WIKIPEDIA_ENDPOINT")
        .unwrap_or_else(|_| "https://{lang}.wikipedia.org/api/rest_v1/page/summary/".to_string())
}

fn deezer_artist_endpoint() -> String {
    std::env::var("KESSLER_DEEZER_ARTIST_ENDPOINT")
        .unwrap_or_else(|_| "https://api.deezer.com/search/artist".to_string())
}

fn lastfm_endpoint() -> String {
    std::env::var("KESSLER_LASTFM_ENDPOINT")
        .unwrap_or_else(|_| "https://ws.audioscrobbler.com/2.0/".to_string())
}

/// Wikimedia names no number, but turns away who asks too much at once.
static WIKIMEDIA: Turns = Turns::new(120);

/// How long a busy MusicBrainz is waited for, in seconds. Longer than others:
/// it turns questions away for a moment even at one a second, and by then the
/// rest is shown already.
const MUSICBRAINZ_WAITS: [u64; 5] = [1, 2, 3, 5, 8];

fn musicbrainz(url: &str) -> Result<Json> {
    let text = fetch_waiting(url, &MUSICBRAINZ_WAITS)?;
    Json::parse(&String::from_utf8_lossy(&text)).ok_or_else(|| KesslerError::Metadata("musicbrainz: unreadable".into()))
}

/// An answer of Wikidata's, Wikipedia's or Commons'.
fn wikimedia(url: &str) -> Result<Json> {
    WIKIMEDIA.wait();
    Json::parse(&fetch_text(url)?).ok_or_else(|| KesslerError::Metadata("wikimedia: unreadable".into()))
}

/// A name as names are compared here, and on the iPhone: lower case and
/// without accents, letters and figures only, a leading „the" let go of. A
/// name of signs alone — „!!!" — is its signs, or every such name would be
/// the same one.
pub fn plain(name: &str) -> String {
    let folded = crate::db::sort_key(name);
    let words: String = folded.chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).collect();
    let words = words.trim();
    let words = words.strip_prefix("the ").unwrap_or(words);
    let bare: String = words.chars().filter(|c| c.is_alphanumeric()).collect();
    if bare.is_empty() { folded.chars().filter(|c| !c.is_whitespace()).collect() } else { bare }
}

/// Told what is known so far, as it comes in, before the search is done: the
/// facts and words put together, and the pictures where there are new ones.
pub type Early<'a> = &'a (dyn Fn(Found, Pictures) + Sync);

/// What a search brought.
pub struct Looked {
    pub found: Found,
    /// Whether any source knew the name.
    pub recognised: bool,
    pub pictures: Pictures,
    /// MusicBrainz, which decides who is meant, did not answer, and why:
    /// what is here is a part, to be asked for again.
    pub missing: Option<String>,
}

/// The answers as they come in, each in its place, until
/// [`Parts::together`] makes one of them.
#[derive(Default)]
struct Parts {
    /// MusicBrainz's facts, links and ties.
    facts: Option<Found>,
    words: Option<Words>,
    /// The square picture, and its page.
    square: Option<(Vec<u8>, String)>,
    lastfm: Option<LastfmInfo>,
    kin: Vec<Kin>,
}

/// What Wikidata and Wikipedia say about one item.
#[derive(Clone, Default)]
struct Words {
    item: String,
    /// By language, the window's first.
    told: Vec<(String, Summary)>,
    picture: Option<(Vec<u8>, Credit)>,
    /// `None` where Wikidata did not answer.
    claims: Option<Claims>,
    /// Why there are no words where a source did not answer: then they may
    /// be missing for that alone, and are asked for again.
    failed: Option<String>,
}

/// What Wikidata says of someone beyond the articles about them.
#[derive(Debug, Clone, Default, PartialEq)]
struct Claims {
    /// The file name of a picture at Wikimedia Commons, which takes only
    /// free ones.
    picture: String,
    jobs: Vec<String>,
    form: String,
    /// Who it is at MusicBrainz (P434).
    brainz: Vec<String>,
}

/// The languages asked in, the window's first.
fn languages(lang: &str) -> [&'static str; 3] {
    match lang {
        "de" => ["de", "en", "ja"],
        "ja" => ["ja", "en", "de"],
        _ => ["en", "de", "ja"],
    }
}

impl Parts {
    /// One answer out of what is there, for a window speaking `lang`.
    fn together(&self, name: &str, lang: &str) -> (Found, bool, Pictures) {
        let recognised = self.facts.is_some() || self.words.is_some() || self.square.is_some() || self.lastfm.is_some();
        let mut found = self.facts.clone().unwrap_or_default();
        found.asked = WIKIPEDIA_LANGS.iter().map(|l| l.to_string()).collect();
        let mut pictures = Pictures::default();

        if let Some(words) = &self.words {
            found.item = words.item.clone();
            if let Some(claims) = &words.claims {
                found.jobs = Some(claims.jobs.clone());
                found.form = claims.form.clone();
            }
            for (lang, summary) in &words.told {
                found.told.push(Told { lang: lang.clone(), text: summary.extract.clone(), from: "wikipedia".into() });
            }
            if let Some((_, first)) = words.told.first() {
                found.about = first.extract.clone();
                found.about_from = "wikipedia".into();
                found.links.retain(|l| l.label != "wikipedia");
                found.links.insert(0, Link { label: "wikipedia".into(), url: first.page.clone() });
            }
            if let Some((bytes, credit)) = &words.picture {
                pictures = Pictures { square: Some(bytes.clone()), full: Some(bytes.clone()) };
                found.picture_credit = credit.clone();
                found.full_credit = credit.clone();
            }
        }
        if let Some((bytes, page)) = &self.square {
            found.picture_credit = Credit { from: "deezer".into(), page: page.clone(), ..Credit::default() };
            pictures.square = Some(bytes.clone());
            if pictures.full.is_none() {
                pictures.full = Some(bytes.clone());
                found.full_credit = found.picture_credit.clone();
            }
        }
        if let Some(info) = &self.lastfm {
            if !info.bio.is_empty() && !found.told.iter().any(|t| t.lang == lang) {
                found.told.push(Told { lang: lang.to_string(), text: info.bio.clone(), from: "last.fm".into() });
            }
            if found.about.is_empty() && !info.bio.is_empty() {
                found.about = info.bio.clone();
                found.about_from = "last.fm".into();
            }
            for tag in &info.tags {
                if !found.tags.iter().any(|t| plain(t) == plain(tag)) {
                    found.tags.push(tag.clone());
                }
            }
            found.similar = info.similar.clone();
        }
        found.kin = self.kin.clone();
        found.tags.truncate(8);

        found.links.push(Link {
            label: "last.fm".into(),
            url: format!("https://www.last.fm/music/{}", encode(name).replace("%20", "+")),
        });
        if !found.mbid.is_empty() {
            found.links.push(Link {
                label: "musicbrainz".into(),
                url: format!("https://musicbrainz.org/artist/{}", found.mbid),
            });
        }
        (found, recognised, pictures)
    }
}

/// Where the threads of one search put their answers.
struct Board<'a> {
    name: &'a str,
    lang: &'a str,
    early: Option<Early<'a>>,
    parts: std::sync::Mutex<Parts>,
    trouble: std::sync::Mutex<Option<String>>,
}

impl Board<'_> {
    /// Put an answer in its place, and hand on what is known now — with the
    /// pictures only where this brought one (`pictured`). Told under the
    /// lock, so what was known later is never overtaken by what was known
    /// before.
    fn put(&self, pictured: bool, place: impl FnOnce(&mut Parts)) {
        let mut parts = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        place(&mut parts);
        if let Some(early) = self.early {
            let (found, recognised, pictures) = parts.together(self.name, self.lang);
            if recognised {
                early(found, if pictured { pictures } else { Pictures::default() });
            }
        }
    }

    /// Keep the first thing that went wrong, in its words alone: wrapped
    /// again later, the kind of error stood twice in front of them.
    fn note(&self, e: KesslerError) -> String {
        let said = match e {
            KesslerError::Metadata(said) => said,
            other => other.to_string(),
        };
        self.trouble.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(said.clone());
        said
    }

    /// Words that did not come never take the place of those already there
    /// about the same one.
    fn put_words(&self, words: Words) {
        self.put(words.picture.is_some(), |p| {
            let keeps = words.failed.is_some() && p.words.as_ref().is_some_and(|w| w.item == words.item && !w.told.is_empty());
            if !keeps {
                p.words = Some(words);
            }
        });
    }
}

/// Everything the sources say about `name`, and a picture if one turned up.
///
/// `lang` is the window's language; `lastfm_key` the key the program
/// scrobbles with, if it has one; `early` is told what is known before all
/// of it is. A source that fails or knows nothing adds nothing and stops
/// nothing; only when nobody knew the name and one failed is the answer an
/// error.
pub fn look_up(name: &str, lang: &str, lastfm_key: Option<&str>, early: Option<Early>) -> Result<Looked> {
    let board = &Board { name, lang, early, parts: Default::default(), trouble: Default::default() };
    let key = lastfm_key.filter(|k| !k.is_empty());
    let missing = std::thread::scope(|s| {
        s.spawn(|| match deezer_picture(name) {
            Ok(Some((url, page))) => {
                if let Ok(bytes) = fetch(&url) {
                    board.put(true, |p| p.square = Some((bytes, page)));
                }
            }
            Ok(None) => {}
            Err(e) => {
                board.note(e);
            }
        });
        if let Some(key) = key {
            s.spawn(move || {
                if let Ok(kin) = lastfm_similar(name, key) {
                    board.put(false, |p| p.kin = kin);
                }
            });
        }
        let mut guess = early.map(|_| {
            s.spawn(|| {
                let words = words(&guessed(name)?, board);
                board.put_words(words.clone());
                Some(words)
            })
        });

        let mut mbid = None;
        if let Some(key) = key {
            match lastfm_info(name, lang, key) {
                Ok(Some(info)) if is_named(&info, name) => {
                    mbid = Some(info.mbid.clone()).filter(|m| !m.is_empty());
                    board.put(false, |p| p.lastfm = Some(info));
                }
                Ok(_) => {}
                Err(e) => {
                    board.note(e);
                }
            }
        }
        let searched = match mbid {
            Some(mbid) => Ok(Searched::One(mbid)),
            None => musicbrainz_search(name),
        };
        let mut joined = None;
        let mbid = match searched {
            Ok(Searched::One(mbid)) => mbid,
            Ok(Searched::Several(alike)) => {
                let guessed = match guess.take() {
                    Some(g) => g.join().ok().flatten(),
                    None => guessed(name).map(|item| {
                        let words = words(&item, board);
                        board.put_words(words.clone());
                        words
                    }),
                };
                let named = guessed.as_ref().and_then(|g| g.claims.as_ref()).map(|c| c.brainz.as_slice()).unwrap_or_default();
                match meant(&alike, named) {
                    Some(mbid) => {
                        joined = Some(guessed);
                        mbid
                    }
                    None => {
                        board.put(false, |p| p.words = None);
                        return None;
                    }
                }
            }
            Err(e) => return Some(board.note(e)),
        };
        let guess = move || joined.unwrap_or_else(|| guess.and_then(|g| g.join().ok().flatten()));

        let direct = {
            let mbid = mbid.clone();
            s.spawn(move || {
                let item = item_of(&mbid);
                let guessed = guess();
                match item {
                    Ok(Some(item)) => {
                        if guessed.is_none_or(|g| g.item != item) {
                            board.put_words(words(&item, board));
                        }
                        Some(true)
                    }
                    Ok(None) => {
                        board.put(false, |p| p.words = None);
                        Some(false)
                    }
                    Err(e) => {
                        board.note(e);
                        None
                    }
                }
            })
        };
        let doc = musicbrainz(&format!(
            "{}/{}?inc=url-rels+genres+tags+artist-rels&fmt=json",
            musicbrainz_artist_endpoint(),
            mbid
        ));
        let doc = match doc {
            Ok(doc) => doc,
            Err(e) => return Some(board.note(e)),
        };
        let mut facts = Found { mbid: doc.text("id").unwrap_or(mbid.as_str()).to_string(), ..Found::default() };
        let linked = read_musicbrainz(&doc, &mut facts);
        let group = doc.text("type").is_some_and(|t| t != "Person");
        let mut ties = read_ties(&doc, group);
        if group {
            facts.members = ties.clone();
        } else {
            facts.groups = ties.clone();
        }
        board.put(false, |p| p.facts = Some(facts));
        let known = direct.join().ok().flatten();
        if known != Some(true) {
            match linked {
                Some(item) => board.put_words(words(&item, board)),
                None if known == Some(false) => board.put(false, |p| {
                    if let Some(facts) = &mut p.facts {
                        facts.jobs = Some(Vec::new());
                    }
                }),
                None => return Some(board.trouble.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()),
            }
        }
        let failed = board.parts.lock().unwrap_or_else(|e| e.into_inner()).words.as_ref().and_then(|w| w.failed.clone());
        if let Some(why) = failed {
            return Some(why);
        }

        if group {
            for member in ties.iter_mut().take(MEMBERS_FOLLOWED).filter(|m| !m.mbid.is_empty()) {
                let other = musicbrainz(&format!("{}/{}?inc=artist-rels&fmt=json", musicbrainz_artist_endpoint(), member.mbid));
                if let Ok(other) = other {
                    member.also = read_ties(&other, false)
                        .into_iter()
                        .filter(|g| g.mbid != mbid && plain(&g.name) != plain(name))
                        .map(|g| g.name)
                        .collect();
                }
            }
            board.put(false, |p| {
                if let Some(facts) = &mut p.facts {
                    facts.members = ties;
                }
            });
        }
        None
    });

    let (found, recognised, pictures) = board.parts.lock().unwrap_or_else(|e| e.into_inner()).together(name, lang);
    if !recognised {
        if let Some(e) = board.trouble.lock().unwrap_or_else(|e| e.into_inner()).take() {
            return Err(KesslerError::Metadata(e));
        }
    }
    Ok(Looked { found, recognised, pictures, missing })
}

/// Look an artist up and keep what is found: everything (`whole`), or only
/// what was never asked for — see [`ArtistInfo::wants`]. `shown` is told
/// what is known as it comes in, for somebody waiting to see it.
///
/// An artist known before keeps what is there until all of the new is;
/// one never seen is written down as it comes.
pub fn look_into(
    dir: &Path,
    key: u64,
    name: &str,
    lang: &str,
    lastfm_key: Option<&str>,
    whole: bool,
    shown: Option<&(dyn Fn(ArtistInfo, bool) + Sync)>,
) -> Result<Taken> {
    let before = load(dir, key).unwrap_or_default();
    if !whole && before.wants() == Wants::Jobs {
        let claims = match item_of(&before.found.mbid)? {
            Some(item) => (item.clone(), entity(&item)?.1),
            None => Default::default(),
        };
        let mut info = load(dir, key).unwrap_or(before);
        (info.found.item, info.found.jobs, info.found.form) = (claims.0, Some(claims.1.jobs), claims.1.form);
        save(dir, key, &info)?;
        return Ok(Taken { recognised: info.recognised, summary: info.jobs().join(", "), info, pictured: false, missing: None });
    }
    let first = before.looked_up.is_empty();
    let early = |found: Found, pictures: Pictures| {
        if let (Some(shown), Ok((info, pictured))) = (shown, take_in(dir, key, name, found, true, pictures, false)) {
            shown(info, pictured);
        }
    };
    let early: Option<Early> = if first && shown.is_some() { Some(&early) } else { None };
    let Looked { mut found, recognised, pictures, missing } = look_up(name, lang, lastfm_key, early)?;
    if let Some(why) = missing.as_ref().filter(|_| !first) {
        return Err(KesslerError::Metadata(why.clone()));
    }
    if missing.is_none() && found.mbid.is_empty() {
        found.jobs.get_or_insert_default();
    }
    let summary = summary(&found, pictures.is_some());
    let drop = early.is_some() && !pictures.is_some() && !load(dir, key).is_some_and(|i| i.own.picture);
    if drop {
        for path in [picture_path(dir, key), full_picture_path(dir, key)] {
            let _ = std::fs::remove_file(path);
        }
    }
    let (info, pictured) = take_in(dir, key, name, found, recognised, pictures, missing.is_none())?;
    Ok(Taken { info, pictured: pictured || drop, recognised, summary, missing })
}

/// A search's answer once it is on disk.
pub struct Taken {
    /// What is there now about the artist.
    pub info: ArtistInfo,
    /// Whether the picture changed.
    pub pictured: bool,
    /// Whether the sources knew them.
    pub recognised: bool,
    /// What was found in a few words, for the log.
    pub summary: String,
    /// Why some of it is still out — see [`Looked::missing`].
    pub missing: Option<String>,
}

/// The one musician Wikidata knows by exactly this name — none where it
/// knows several, or too many with the word in theirs to be sure.
fn guessed(name: &str) -> Option<String> {
    let words = name.replace(['"', '\\'], "");
    let search = format!("haswbstatement:P434 inlabel:\"{words}\"");
    let found = wikimedia(&format!(
        "{}?action=query&list=search&srsearch={}&srlimit={GUESSED_AMONG}&srprop=&format=json",
        wikidata_endpoint(),
        encode(&search)
    ))
    .ok()?;
    let query = found.get("query")?;
    let total = query.get("searchinfo").and_then(|i| i.get("totalhits")).and_then(Json::as_number)?;
    let items: Vec<&str> = query.list("search").iter().filter_map(|i| i.text("title")).collect();
    if items.is_empty() || total > GUESSED_AMONG as f64 {
        return None;
    }
    let named = wikimedia(&format!(
        "{}?action=wbgetentities&ids={}&props=labels&format=json",
        wikidata_endpoint(),
        encode(&items.join("|"))
    ))
    .ok()?;
    only(name, named.get("entities")?)
}

/// As many items as one question may name.
const GUESSED_AMONG: usize = 50;

/// The one of these items that bears the name in some language; nobody where
/// none does, or several.
fn only(name: &str, entities: &Json) -> Option<String> {
    let Json::Object(entities) = entities else { return None };
    let wanted = plain(name);
    let mut bearing = entities.iter().filter(|(_, entity)| match entity.get("labels") {
        Some(Json::Object(labels)) => labels.iter().any(|(_, l)| l.text("value").is_some_and(|v| plain(v) == wanted)),
        _ => false,
    });
    let one = bearing.next()?.0.clone();
    bearing.next().is_none().then_some(one)
}

/// The Wikidata item that names this MusicBrainz number, where exactly one
/// does.
fn item_of(mbid: &str) -> Result<Option<String>> {
    let doc = wikimedia(&format!(
        "{}?action=query&list=search&srsearch={}&srprop=&format=json",
        wikidata_endpoint(),
        encode(&format!("haswbstatement:P434={mbid}"))
    ))?;
    let query = doc.get("query").ok_or_else(|| KesslerError::Metadata("wikidata: unreadable".into()))?;
    Ok(match query.list("search") {
        [one] => one.text("title").map(str::to_string),
        _ => None,
    })
}

/// An item in one question: the articles about it, and what is claimed of it.
fn entity(item: &str) -> Result<(Vec<(String, String)>, Claims)> {
    let doc = wikimedia(&format!(
        "{}?action=wbgetentities&ids={}&props=sitelinks%7Cclaims&sitefilter=dewiki%7Cenwiki%7Cjawiki&format=json",
        wikidata_endpoint(),
        encode(item)
    ))?;
    let entity = doc
        .get("entities")
        .and_then(|e| e.get(item))
        .ok_or_else(|| KesslerError::Metadata("wikidata: unreadable".into()))?;
    Ok((read_sitelinks(&doc, item), entity.get("claims").map(read_claims).unwrap_or_default()))
}

fn read_claims(all: &Json) -> Claims {
    let value = |claim: &Json| claim.get("mainsnak").and_then(|s| s.get("datavalue")).and_then(|d| d.get("value")).cloned();
    let items = |property: &str| -> Vec<String> {
        all.list(property)
            .iter()
            .filter(|c| c.text("rank") != Some("deprecated"))
            .filter_map(|c| value(c)?.text("id").map(str::to_string))
            .collect()
    };
    let pictures = all.list("P18");
    let picture = pictures.iter().find(|c| c.text("rank") == Some("preferred")).or(pictures.first());
    Claims {
        picture: picture.and_then(value).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
        jobs: items("P106"),
        form: items("P21").first().map(|i| super::artistjob::form(i)).unwrap_or_default().to_string(),
        brainz: all
            .list("P434")
            .iter()
            .filter(|c| c.text("rank") != Some("deprecated"))
            .filter_map(|c| value(c)?.as_str().map(str::to_string))
            .collect(),
    }
}

/// The paragraphs about an item, and its picture: the article's, where it is
/// a free one, else the one Wikidata names.
fn words(item: &str, board: &Board) -> Words {
    let mut words = Words { item: item.to_string(), ..Words::default() };
    let (titles, claims) = match entity(item) {
        Ok(all) => all,
        Err(e) => {
            words.failed = Some(board.note(e));
            return words;
        }
    };
    let mut failed = None;
    words.told = std::thread::scope(|s| {
        let asked: Vec<_> = languages(board.lang)
            .into_iter()
            .filter_map(|lang| titles.iter().find(|(l, _)| l == lang))
            .map(|(lang, title)| (lang, s.spawn(move || wikipedia_summary(lang, title))))
            .collect();
        asked
            .into_iter()
            .filter_map(|(lang, answer)| match answer.join().ok()? {
                Ok(summary) => Some((lang.clone(), summary?)),
                Err(e) => {
                    failed.get_or_insert(board.note(e));
                    None
                }
            })
            .collect()
    });
    words.failed = failed.filter(|_| words.told.is_empty());
    words.claims = Some(claims.clone());
    if board.early.is_some() {
        board.put_words(words.clone());
    }
    let article = words.told.iter().filter_map(|(_, s)| s.picture.clone()).find(|url| is_free(url));
    let named = (!claims.picture.is_empty()).then(|| {
        let file = encode(&claims.picture.replace(' ', "_"));
        (format!("https://commons.wikimedia.org/wiki/Special:FilePath/{file}?width=500"), file)
    });
    let picture = article.map(|url| (url.clone(), wikimedia_file(&url).map(|(_, file)| file).unwrap_or_default())).or(named);
    if let Some((url, file)) = picture {
        WIKIMEDIA.wait();
        std::thread::scope(|s| {
            let credit = s.spawn(|| wikimedia_credit("commons", &file));
            if let (Ok(bytes), Ok(credit)) = (fetch(&url), credit.join()) {
                words.picture = Some((bytes, credit));
            }
        });
    }
    words
}

/// Whether a picture lies at Wikimedia Commons, which takes only free ones:
/// those a Wikipedia keeps for itself are mostly quoted there, and not free
/// to be shown elsewhere.
fn is_free(url: &str) -> bool {
    wikimedia_file(url).is_some_and(|(project, _)| project == "commons")
}

/// Who made this picture and under which licence, and the page it stands on
/// — asked of the wiki it is kept in, Commons or a Wikipedia of its own. What
/// cannot be asked leaves the source and the page.
fn wikimedia_credit(project: &str, file: &str) -> Credit {
    let (host, from) = if project == "commons" {
        ("commons.wikimedia.org".to_string(), "wikimedia commons")
    } else {
        (format!("{project}.wikipedia.org"), "wikipedia")
    };
    let mut credit = Credit { from: from.into(), page: format!("https://{host}/wiki/File:{file}"), ..Credit::default() };
    let api = std::env::var("KESSLER_WIKIMEDIA_API").unwrap_or_else(|_| format!("https://{host}/w/api.php"));
    let asked = format!("{api}?action=query&prop=imageinfo&iiprop=extmetadata&format=json&titles=File:{file}");
    if let Ok(doc) = wikimedia(&asked) {
        read_wikimedia(&doc, &mut credit);
    }
    credit
}

/// The wiki and the file name of a picture on one of Wikimedia's servers for
/// them: `…/wikipedia/commons/thumb/a/ab/Name.jpg/330px-Name.jpg` and
/// `…/wikipedia/en/a/ab/Name.jpg` alike.
fn wikimedia_file(url: &str) -> Option<(String, String)> {
    let (host, path) = url.split(['?', '#']).next()?.strip_prefix("https://")?.split_once('/')?;
    if !host.ends_with(".wikimedia.org") {
        return None;
    }
    let parts: Vec<&str> = path.strip_prefix("wikipedia/")?.split('/').collect();
    let project = parts.first()?.to_string();
    let file = if parts.get(1) == Some(&"thumb") { parts.get(4)? } else { parts.get(3)? };
    (!file.is_empty()).then(|| (project, file.to_string()))
}

/// The author and licence out of the wiki's answer about a file.
fn read_wikimedia(doc: &Json, credit: &mut Credit) {
    let Some(Json::Object(pages)) = doc.get("query").and_then(|q| q.get("pages")) else { return };
    let Some(meta) = pages.first().and_then(|(_, page)| page.list("imageinfo").first()).and_then(|info| info.get("extmetadata")) else {
        return;
    };
    let value = |key: &str| meta.get(key).and_then(|m| m.text("value")).map(no_markup).unwrap_or_default();
    credit.author = value("Artist");
    credit.license = value("LicenseShortName");
}

/// Text out of a little HTML, as the wikis write an author: the tags dropped,
/// the commonest entities read, the spaces made one.
fn no_markup(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    let out = out.replace("&amp;", "&").replace("&quot;", "\"").replace("&#039;", "'").replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What MusicBrainz's search says of a name.
#[derive(Debug, PartialEq)]
enum Searched {
    One(String),
    /// Nobody of the name, or several it cannot tell apart.
    Several(Vec<String>),
}

fn musicbrainz_search(name: &str) -> Result<Searched> {
    let quoted = name.replace('"', "");
    let query = format!("artist:\"{quoted}\" OR alias:\"{quoted}\"");
    let doc = musicbrainz(&format!("{}?query={}&fmt=json&limit=10", musicbrainz_artist_endpoint(), encode(&query)))?;
    Ok(match best_musicbrainz_match(&doc, name) {
        Some(one) => Searched::One(one),
        None => Searched::Several(alike_musicbrainz_matches(&doc, name)),
    })
}

/// Who is meant where MusicBrainz cannot tell: of several of the name, the
/// one Wikidata names; where it found none of the name, the one Wikidata
/// names, if only one. Never one beside those it found: another's facts are
/// worse than none.
fn meant(alike: &[String], named: &[String]) -> Option<String> {
    match (alike, named) {
        ([], [one]) => Some(one.clone()),
        _ => alike.iter().find(|a| named.contains(a)).cloned(),
    }
}

/// All of the name that score alike with the best of them.
fn alike_musicbrainz_matches(doc: &Json, name: &str) -> Vec<String> {
    let named = named_musicbrainz_matches(doc, name);
    let score = |a: &Json| a.get("score").and_then(Json::as_number).unwrap_or(0.0);
    let Some(best) = named.first() else { return Vec::new() };
    named
        .iter()
        .filter(|a| score(best) - score(a) < AMBIGUOUS_WITHIN)
        .filter_map(|a| a.text("id").map(str::to_string))
        .collect()
}

/// Those found by the name or one of their aliases, scored well.
fn named_musicbrainz_matches<'a>(doc: &'a Json, name: &str) -> Vec<&'a Json> {
    let wanted = plain(name);
    let score = |a: &Json| a.get("score").and_then(Json::as_number).unwrap_or(0.0);
    doc.list("artists")
        .iter()
        .filter(|a| {
            let named = a.text("name").is_some_and(|n| plain(n) == wanted)
                || a.list("aliases")
                    .iter()
                    .any(|alias| alias.text("name").is_some_and(|n| plain(n) == wanted));
            named && score(a) >= 80.0
        })
        .collect()
}

/// The id of the artist MusicBrainz means by `name`: the best-scored one
/// whose name, or one of whose aliases, is this one.
fn best_musicbrainz_match(doc: &Json, name: &str) -> Option<String> {
    let score = |a: &Json| a.get("score").and_then(Json::as_number).unwrap_or(0.0);
    let named = named_musicbrainz_matches(doc, name);
    let best = named.first()?;
    if named.get(1).is_some_and(|next| score(best) - score(next) < AMBIGUOUS_WITHIN) {
        return None;
    }
    best.text("id").map(str::to_string)
}

/// How close in MusicBrainz's score two artists of one name stand for the
/// search to be told apart by it no longer.
const AMBIGUOUS_WITHIN: f64 = 5.0;

/// The facts and links out of one MusicBrainz artist, into `found`; the
/// Wikidata item, if it links one.
fn read_musicbrainz(doc: &Json, found: &mut Found) -> Option<String> {
    found.kind = doc.text("type").map(kind_word).unwrap_or_default().to_string();
    found.disambiguation = doc.text("disambiguation").unwrap_or_default().to_string();
    let area = |key: &str| doc.get(key).and_then(|a| a.text("name")).map(str::to_string);
    found.origin = area("begin-area")
        .or_else(|| area("area"))
        .or_else(|| doc.text("country").map(str::to_string))
        .unwrap_or_default();
    if let Some(span) = doc.get("life-span") {
        let year = |key: &str| span.text(key).map(|d| d.chars().take(4).collect::<String>());
        let ended = span.get("ended") == Some(&Json::Bool(true));
        found.active = match (year("begin"), year("end")) {
            (Some(b), Some(e)) => format!("{b}–{e}"),
            (Some(b), None) if ended => format!("{b}–?"),
            (Some(b), None) => format!("{b}–"),
            (None, Some(e)) => format!("–{e}"),
            (None, None) => String::new(),
        };
    }

    let mut named: Vec<(String, f64)> = Vec::new();
    for key in ["genres", "tags"] {
        for tag in doc.list(key) {
            let Some(name) = tag.text("name") else { continue };
            let count = tag.get("count").and_then(Json::as_number).unwrap_or(0.0);
            if count > 0.0 && !named.iter().any(|(n, _)| n == name) {
                named.push((name.to_string(), count + if key == "genres" { 1000.0 } else { 0.0 }));
            }
        }
    }
    named.sort_by(|a, b| b.1.total_cmp(&a.1));
    found.genres = named.iter().filter(|(_, count)| *count >= 1000.0).map(|(n, _)| n.clone()).collect();
    found.tags = named.into_iter().map(|(n, _)| n).collect();

    let mut wikidata = None;
    for relation in doc.list("relations") {
        let Some(url) = relation.get("url").and_then(|u| u.text("resource")) else {
            continue;
        };
        let label = match relation.text("type").unwrap_or_default() {
            "wikidata" => {
                wikidata = url.rsplit('/').next().map(str::to_string);
                continue;
            }
            "official homepage" => "website",
            "discogs" => "discogs",
            "bandcamp" => "bandcamp",
            "soundcloud" => "soundcloud",
            "allmusic" => "allmusic",
            "youtube" => "youtube",
            "wikipedia" => "wikipedia",
            _ => continue,
        };
        if !found.links.iter().any(|l| l.label == label) {
            found.links.push(Link { label: label.into(), url: url.to_string() });
        }
    }
    wikidata
}

/// How many of a group's members are asked where else they play: each is a
/// question of its own, a second apart.
const MEMBERS_FOLLOWED: usize = 6;

/// The members of a group (`group`), or the groups a person is in, out of an
/// artist's MusicBrainz relations — the current ones first, then by when
/// they began, each name once.
fn read_ties(doc: &Json, group: bool) -> Vec<Tie> {
    let wanted = if group { "backward" } else { "forward" };
    let mut ties: Vec<(String, Tie)> = Vec::new();
    for relation in doc.list("relations") {
        let kind = relation.text("type").unwrap_or_default();
        if !matches!(kind, "member of band" | "collaboration") {
            continue;
        }
        if relation.text("direction") != Some(wanted) {
            continue;
        }
        let Some(other) = relation.get("artist") else { continue };
        let Some(name) = other.text("name") else { continue };
        let year = |key: &str| relation.text(key).map(|d| d.chars().take(4).collect::<String>());
        let ended = relation.get("ended") == Some(&Json::Bool(true));
        let years = match (year("begin"), year("end")) {
            (Some(b), Some(e)) if b == e => b,
            (Some(b), Some(e)) => format!("{b}–{e}"),
            (Some(b), None) if ended => format!("{b}–?"),
            (Some(b), None) => format!("{b}–"),
            (None, Some(e)) => format!("–{e}"),
            (None, None) => String::new(),
        };
        let begin = year("begin").unwrap_or_else(|| "9999".into());
        if let Some((_, known)) = ties.iter_mut().find(|(_, t)| plain(&t.name) == plain(name)) {
            known.current |= !ended;
            continue;
        }
        ties.push((
            begin,
            Tie {
                name: name.to_string(),
                mbid: other.text("id").unwrap_or_default().to_string(),
                years,
                current: !ended,
                also: Vec::new(),
            },
        ));
    }
    ties.sort_by(|(a, x), (b, y)| y.current.cmp(&x.current).then(a.cmp(b)));
    ties.into_iter().map(|(_, t)| t).collect()
}

/// MusicBrainz's type, in the window's words.
pub fn kind_word(kind: &str) -> &'static str {
    match kind.to_lowercase().as_str() {
        "person" => "person",
        "group" => "gruppe",
        "orchestra" => "orchester",
        "choir" => "chor",
        "character" => "figur",
        _ => "",
    }
}

/// The languages Wikipedia is asked in: the three the window speaks.
const WIKIPEDIA_LANGS: [&str; 3] = ["de", "en", "ja"];

/// The Wikipedia article titles a Wikidata item links, by language.
fn wikipedia_titles(item: &str) -> Result<Vec<(String, String)>> {
    let url = format!(
        "{}?action=wbgetentities&ids={}&props=sitelinks&sitefilter=dewiki%7Cenwiki%7Cjawiki&format=json",
        wikidata_endpoint(),
        encode(item)
    );
    Ok(read_sitelinks(&wikimedia(&url)?, item))
}

fn read_sitelinks(doc: &Json, item: &str) -> Vec<(String, String)> {
    let Some(links) = doc.get("entities").and_then(|e| e.get(item)).and_then(|i| i.get("sitelinks"))
    else {
        return Vec::new();
    };
    WIKIPEDIA_LANGS
        .into_iter()
        .filter_map(|lang| {
            links
                .get(&format!("{lang}wiki"))
                .and_then(|l| l.text("title"))
                .map(|t| (lang.to_string(), t.to_string()))
        })
        .collect()
}

#[derive(Clone)]
struct Summary {
    extract: String,
    page: String,
    picture: Option<String>,
}

fn wikipedia_summary(lang: &str, title: &str) -> Result<Option<Summary>> {
    let url = format!(
        "{}{}",
        wikipedia_endpoint().replace("{lang}", lang),
        encode(&title.replace(' ', "_"))
    );
    Ok(read_summary(&wikimedia(&url)?, lang, title))
}

fn read_summary(doc: &Json, lang: &str, title: &str) -> Option<Summary> {
    if doc.text("type") == Some("disambiguation") {
        return None;
    }
    let extract = doc.text("extract")?.trim().to_string();
    if extract.is_empty() {
        return None;
    }
    let page = doc
        .get("content_urls")
        .and_then(|c| c.get("desktop"))
        .and_then(|d| d.text("page"))
        .map(str::to_string)
        .unwrap_or_else(|| format!("https://{lang}.wikipedia.org/wiki/{}", title.replace(' ', "_")));
    let picture = doc.get("thumbnail").and_then(|t| t.text("source")).map(|url| {
        let url = url.split('?').next().unwrap_or(url);
        let wide = doc.get("originalimage").and_then(|o| o.get("width")).and_then(Json::as_number).unwrap_or(0.0);
        if wide > 500.0 { url.replace("/330px-", "/500px-") } else { url.to_string() }
    });
    Some(Summary { extract, page, picture })
}

/// A station's article in each language (language, text, page), and its
/// picture as fetched.
pub type StationArticle = (Vec<(String, String, String)>, Option<Vec<u8>>);

/// What Wikipedia says about the radio station whose page is `site`: the
/// article's summary in every language the window speaks that has one, as
/// (language, text, page).
///
/// Found by the page, not by the name: Wikidata keeps every station's
/// official website (P856), and „nts.live" names NTS Radio where „nts 1"
/// would name anything called NTS. Nothing found is an empty list, not an
/// error.
///
/// And the article's picture, as fetched: for a station whose directory entry
/// has no picture of its own, or one that cannot be shown.
pub fn station_wikipedia(site: &str) -> Result<StationArticle> {
    let Some(item) = station_item(site)? else { return Ok((Vec::new(), None)) };
    let titles = wikipedia_titles(&item)?;
    let mut told = Vec::new();
    let mut picture = None;
    for (lang, title) in titles {
        if let Some(summary) = wikipedia_summary(&lang, &title)? {
            if picture.is_none() {
                picture = summary.picture.as_deref().and_then(|url| fetch(url).ok());
            }
            told.push((lang, summary.extract, summary.page));
        }
    }
    Ok((told, picture))
}

/// The Wikidata item whose official website is `site`, written any of the
/// ways a site is written: with or without „www.", „https" or „http", the
/// slash at the end, and the path.
fn station_item(site: &str) -> Result<Option<String>> {
    let ways = site_ways(site);
    if ways.is_empty() {
        return Ok(None);
    }
    let values: String = ways.iter().map(|w| format!("<{w}>")).collect::<Vec<_>>().join(" ");
    let query = format!("SELECT ?item WHERE {{ VALUES ?site {{ {values} }} ?item wdt:P856 ?site . }} LIMIT 5");
    let url = format!("{}?format=json&query={}", sparql_endpoint(), encode(&query));
    let doc = Json::parse(&fetch_text(&url)?)
        .ok_or_else(|| KesslerError::Metadata("wikidata: unreadable".into()))?;
    Ok(read_station_item(&doc))
}

fn read_station_item(doc: &Json) -> Option<String> {
    doc.get("results")?
        .list("bindings")
        .iter()
        .filter_map(|b| b.get("item").and_then(|i| i.text("value")))
        .filter_map(|v| v.rsplit('/').next())
        .find(|q| q.starts_with('Q'))
        .map(str::to_string)
}

/// The ways a site may be written down in Wikidata. Only addresses with
/// nothing in them that would break the query.
fn site_ways(site: &str) -> Vec<String> {
    let site = site.trim();
    let rest = site.strip_prefix("https://").or_else(|| site.strip_prefix("http://")).unwrap_or(site);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let (host, path) = match rest.find('/') {
        Some(at) => (&rest[..at], rest[at..].trim_end_matches('/')),
        None => (rest, ""),
    };
    let clean = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-._~/%:".contains(c));
    if !clean(host) || !host.contains('.') || !(path.is_empty() || clean(path)) {
        return Vec::new();
    }
    let host = host.to_ascii_lowercase();
    let mut ways = Vec::new();
    for scheme in ["https", "http"] {
        for www in ["www.", ""] {
            let base = format!("{scheme}://{www}{host}");
            ways.push(format!("{base}/"));
            ways.push(base.clone());
            if !path.is_empty() {
                ways.push(format!("{base}{path}"));
                ways.push(format!("{base}{path}/"));
            }
        }
    }
    ways
}

/// Deezer's picture of the artist of exactly this name, if it has a real one.
fn deezer_picture(name: &str) -> Result<Option<(String, String)>> {
    let url = format!("{}?q={}&limit=5", deezer_artist_endpoint(), encode(name));
    let doc = Json::parse(&fetch_text(&url)?)
        .ok_or_else(|| KesslerError::Metadata("deezer: unreadable".into()))?;
    Ok(read_deezer(&doc, name))
}

/// The picture of the artist of exactly this name, and their page there.
fn read_deezer(doc: &Json, name: &str) -> Option<(String, String)> {
    let wanted = plain(name);
    doc.list("data")
        .iter()
        .filter(|a| a.text("name").is_some_and(|n| plain(n) == wanted))
        .filter_map(|a| a.text("picture_xl").or_else(|| a.text("picture_big")).map(|url| (url, a.text("link").unwrap_or_default())))
        .find(|(url, _)| !url.contains("/artist//"))
        .map(|(url, page)| (url.to_string(), page.to_string()))
}

struct LastfmInfo {
    /// The name its page is under: asked with autocorrect, it may be another's.
    name: String,
    /// The MusicBrainz artist its page is about, where it names one.
    mbid: String,
    bio: String,
    tags: Vec<String>,
    similar: Vec<String>,
}

fn lastfm_info(name: &str, lang: &str, key: &str) -> Result<Option<LastfmInfo>> {
    let url = format!(
        "{}?method=artist.getinfo&artist={}&api_key={}&format=json&autocorrect=1&lang={}",
        lastfm_endpoint(),
        encode(name),
        encode(key),
        encode(lang)
    );
    let doc = Json::parse(&fetch_text(&url)?)
        .ok_or_else(|| KesslerError::Metadata("last.fm: unreadable".into()))?;
    Ok(read_lastfm(&doc))
}

/// Whether last.fm's page is under the name asked about, as names are
/// compared here; a page that names nobody is taken as asked.
fn is_named(info: &LastfmInfo, name: &str) -> bool {
    info.name.is_empty() || plain(&info.name) == plain(name)
}

fn read_lastfm(doc: &Json) -> Option<LastfmInfo> {
    let artist = doc.get("artist")?;
    let names = |outer: &str, inner: &str| -> Vec<String> {
        let Some(holder) = artist.get(outer) else { return Vec::new() };
        let items: Vec<&Json> = match holder.get(inner) {
            Some(Json::Array(list)) => list.iter().collect(),
            Some(one @ Json::Object(_)) => vec![one],
            _ => Vec::new(),
        };
        items.iter().filter_map(|i| i.text("name")).map(str::to_string).collect()
    };
    let bio = artist
        .get("bio")
        .and_then(|b| b.text("summary"))
        .map(without_markup)
        .unwrap_or_default();
    Some(LastfmInfo {
        name: artist.text("name").unwrap_or_default().to_string(),
        mbid: artist.text("mbid").map(str::trim).unwrap_or_default().to_string(),
        bio,
        tags: names("tags", "tag"),
        similar: names("similar", "artist"),
    })
}

/// The artists last.fm finds most like `name`, the likest first.
fn lastfm_similar(name: &str, key: &str) -> Result<Vec<Kin>> {
    let url = format!(
        "{}?method=artist.getsimilar&artist={}&api_key={}&format=json&autocorrect=1&limit={}",
        lastfm_endpoint(),
        encode(name),
        encode(key),
        KIN_ASKED
    );
    let doc = Json::parse(&fetch_text(&url)?)
        .ok_or_else(|| KesslerError::Metadata("last.fm: unreadable".into()))?;
    Ok(read_kin(&doc))
}

fn read_kin(doc: &Json) -> Vec<Kin> {
    let items: Vec<&Json> = match doc.get("similarartists").and_then(|s| s.get("artist")) {
        Some(Json::Array(list)) => list.iter().collect(),
        Some(one @ Json::Object(_)) => vec![one],
        _ => Vec::new(),
    };
    items
        .iter()
        .filter_map(|item| {
            let name = item.text("name")?.trim();
            let weight = match item.get("match") {
                Some(Json::String(s)) => s.trim().parse::<f32>().ok(),
                Some(Json::Number(n)) => Some(*n as f32),
                _ => None,
            }
            .unwrap_or(0.0)
            .clamp(0.0, 1.0);
            (!name.is_empty()).then(|| Kin { name: name.to_string(), weight })
        })
        .collect()
}

/// last.fm's biography as plain text: its markup gone, and the it ends every
/// summary with — the link is in the panel already.
fn without_markup(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#039;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    let out = match out.rfind("Read more on Last.fm") {
        Some(at) => out[..at].to_string(),
        None => out,
    };
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod style_words {
    use super::*;

    /// The style is MusicBrainz's genres where it has them, else the tags
    /// that name a kind of music.
    #[test]
    fn the_style_is_genres_else_tags_that_name_one() {
        let mut info = ArtistInfo::default();
        info.found.tags = vec!["seen live".into(), "soul".into(), "american".into(), "r&b".into(), "Female Vocalists".into()];
        assert_eq!(info.style(), "soul, r&b");
        info.found.genres = vec!["quiet storm".into()];
        assert_eq!(info.style(), "quiet storm");
        info.own.style = "mein stil".into();
        assert_eq!(info.style(), "mein stil");
    }
}

#[cfg(test)]
mod lastfm_text {
    #[test]
    fn its_entities_and_spaces_are_read() {
        let said = super::without_markup("Al&nbsp;Green&#039;s  <b>soul</b>\n  &amp; more <a href=\"x\">Read more on Last.fm</a>");
        assert_eq!(said, "Al Green's soul & more");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(text: &str) -> Json {
        Json::parse(text).expect("test json")
    }

    #[test]
    fn names_are_compared_plainly() {
        assert_eq!(plain("The Knife"), plain("knife"));
        assert_eq!(plain("Boards of Canada"), plain("boards of canada"));
        assert_eq!(plain("Sigur Rós"), plain("sigur rós"));
        assert_ne!(plain("Coil"), plain("Coil (band)"));
        assert_eq!(plain("Motörhead"), plain("Motorhead"));
        assert_ne!(plain("!!!"), plain("+/-"));
        assert_eq!(plain("The The"), plain("the the"));
        assert_ne!(plain("The The"), plain("!!!"));
    }

    /// Several of one name scored all but alike — as „hiromi" is, a singer
    /// who died in 2010 at 100 and three others at 99 — is no answer: no
    /// facts rather than another's. One clearly ahead still is.
    #[test]
    fn several_of_one_name_alike_are_no_answer() {
        let doc = json(
            r#"{"artists":[
                {"id":"a","name":"Hiromi","score":100,"aliases":[{"name":"加藤博美"}]},
                {"id":"b","name":"HiroMi","score":99},
                {"id":"c","name":"HIROMI","score":99}]}"#,
        );
        assert_eq!(best_musicbrainz_match(&doc, "hiromi"), None);
        assert_eq!(alike_musicbrainz_matches(&doc, "hiromi"), ["a", "b", "c"]);
        let doc = json(r#"{"artists":[{"id":"a","name":"Coil","score":100},{"id":"b","name":"Coil","score":60}]}"#);
        assert_eq!(best_musicbrainz_match(&doc, "coil").as_deref(), Some("a"));
        assert!(alike_musicbrainz_matches(&doc, "nobody").is_empty());
    }

    /// Where MusicBrainz cannot tell who is meant, Wikidata's number decides:
    /// one of those of the name, or where it found nobody of the name the one
    /// Wikidata names, if only one — never somebody else.
    #[test]
    fn wikidata_says_who_is_meant_where_musicbrainz_cannot() {
        let ids = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(meant(&ids(&["a", "b"]), &ids(&["b"])).as_deref(), Some("b"));
        assert_eq!(meant(&ids(&[]), &ids(&["c"])).as_deref(), Some("c"));
        assert_eq!(meant(&ids(&["a", "b"]), &ids(&["c"])), None);
        assert_eq!(meant(&ids(&["a", "b"]), &ids(&["c", "d"])), None);
        assert_eq!(meant(&ids(&["a", "b"]), &[]), None);
    }

    /// last.fm's page names the MusicBrainz artist it is about.
    #[test]
    fn lastfm_names_its_musicbrainz_artist() {
        let doc = json(r#"{"artist":{"name":"Hiromi","mbid":" 0f2a6f8b-uehara ","bio":{"summary":"pianist"}}}"#);
        assert_eq!(read_lastfm(&doc).unwrap().mbid, "0f2a6f8b-uehara");
    }

    /// The artist whose name it is, not merely the best-scored one.
    #[test]
    fn musicbrainz_is_taken_at_its_word_only_when_the_name_is_the_same() {
        let doc = json(
            r#"{"artists":[
                {"id":"a","name":"Coil Spring","score":100},
                {"id":"b","name":"Coil","score":96,"aliases":[]},
                {"id":"c","name":"Coil","score":60}]}"#,
        );
        assert_eq!(best_musicbrainz_match(&doc, "Coil").as_deref(), Some("b"));
        assert_eq!(best_musicbrainz_match(&doc, "Nobody"), None);
    }

    #[test]
    fn a_musicbrainz_artist_gives_its_facts_links_and_wikidata() {
        let doc = json(
            r#"{"id":"69158f97","name":"Boards of Canada","type":"Group",
                "country":"GB","area":{"name":"United Kingdom"},
                "begin-area":{"name":"Edinburgh"},
                "life-span":{"begin":"1986","end":null,"ended":false},
                "disambiguation":"",
                "genres":[{"name":"idm","count":9},{"name":"ambient","count":4}],
                "tags":[{"name":"electronic","count":12},{"name":"idm","count":8},{"name":"zero","count":0}],
                "relations":[
                  {"type":"wikidata","url":{"resource":"https://www.wikidata.org/wiki/Q27902"}},
                  {"type":"discogs","url":{"resource":"https://www.discogs.com/artist/3207"}},
                  {"type":"official homepage","url":{"resource":"https://boardsofcanada.com"}},
                  {"type":"free streaming","url":{"resource":"https://x.test"}}]}"#,
        );
        let mut found = Found::default();
        let item = read_musicbrainz(&doc, &mut found);
        assert_eq!(item.as_deref(), Some("Q27902"));
        assert_eq!(found.kind, "gruppe");
        assert_eq!(found.origin, "Edinburgh");
        assert_eq!(found.active, "1986–");
        assert_eq!(found.tags, vec!["idm", "ambient", "electronic"]);
        let labels: Vec<&str> = found.links.iter().map(|l| l.label.as_str()).collect();
        assert_eq!(labels, vec!["discogs", "website"]);
    }

    /// A group's members, current first; a person's groups, seen from the
    /// other end.
    #[test]
    fn members_and_groups_are_read_from_either_end() {
        let group = json(
            r#"{"type":"Group","relations":[
                {"type":"member of band","direction":"backward","begin":"1995","end":"2004","ended":true,
                 "artist":{"id":"m1","name":"Left Early"}},
                {"type":"member of band","direction":"backward","begin":"1986","ended":false,
                 "artist":{"id":"m2","name":"Marcus Eoin"}},
                {"type":"member of band","direction":"forward","artist":{"id":"x","name":"Not A Member"}},
                {"type":"producer","direction":"backward","artist":{"id":"p","name":"Producer"}}]}"#,
        );
        let members = read_ties(&group, true);
        let names: Vec<&str> = members.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, vec!["Marcus Eoin", "Left Early"]);
        assert_eq!(members[0].years, "1986–");
        assert_eq!(members[1].years, "1995–2004");
        assert!(!members[1].current);

        let person = json(
            r#"{"type":"Person","relations":[
                {"type":"member of band","direction":"forward","begin":"1986","artist":{"id":"g","name":"Boards of Canada"}},
                {"type":"collaboration","direction":"forward","artist":{"id":"h","name":"Hell Interface"}}]}"#,
        );
        let groups = read_ties(&person, false);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].name, "Boards of Canada");
    }

    #[test]
    fn a_person_who_has_died_has_both_years() {
        let doc = json(r#"{"type":"Person","life-span":{"begin":"1946-03-01","end":"1994-11-02","ended":true}}"#);
        let mut found = Found::default();
        read_musicbrainz(&doc, &mut found);
        assert_eq!(found.kind, "person");
        assert_eq!(found.active, "1946–1994");
    }

    #[test]
    fn a_station_is_found_by_its_page_written_any_way() {
        let ways = site_ways("https://www.nts.live/radio/");
        assert!(ways.contains(&"https://www.nts.live/".to_string()));
        assert!(ways.contains(&"http://nts.live".to_string()));
        assert!(ways.contains(&"https://nts.live/radio".to_string()));
        assert_eq!(ways.len(), 16);
        assert_eq!(site_ways("kzsu.stanford.edu").len(), 8);
        assert!(site_ways("not a page").is_empty());
        assert!(site_ways("https://a.example/x>y").is_empty());
        let doc = Json::parse(
            r#"{"head":{"vars":["item"]},"results":{"bindings":[
                {"item":{"type":"uri","value":"http://www.wikidata.org/entity/Q6955034"}}]}}"#,
        )
        .unwrap();
        assert_eq!(read_station_item(&doc).as_deref(), Some("Q6955034"));
        let none = Json::parse(r#"{"results":{"bindings":[]}}"#).unwrap();
        assert_eq!(read_station_item(&none), None);
    }

    #[test]
    fn wikidata_names_the_articles_in_every_language() {
        let doc = json(
            r#"{"entities":{"Q27902":{"sitelinks":{
                "enwiki":{"site":"enwiki","title":"Boards of Canada"},
                "jawiki":{"site":"jawiki","title":"ボーズ・オブ・カナダ"},
                "dewiki":{"site":"dewiki","title":"Boards of Canada"}}}}}"#,
        );
        let titles = read_sitelinks(&doc, "Q27902");
        assert_eq!(titles.len(), 3);
        assert_eq!(titles[2], ("ja".to_string(), "ボーズ・オブ・カナダ".to_string()));
        assert_eq!(titles[0].0, "de");
    }

    #[test]
    fn a_disambiguation_page_is_no_summary() {
        let page = json(r#"{"type":"disambiguation","extract":"Coil may refer to"}"#);
        assert!(read_summary(&page, "en", "Coil").is_none());
        let page = json(
            r#"{"type":"standard","extract":"Boards of Canada ist ein Duo.",
                "thumbnail":{"source":"https://upload.test/boc.jpg"},
                "content_urls":{"desktop":{"page":"https://de.wikipedia.org/wiki/Boards_of_Canada"}}}"#,
        );
        let summary = read_summary(&page, "de", "Boards of Canada").unwrap();
        assert_eq!(summary.extract, "Boards of Canada ist ein Duo.");
        assert_eq!(summary.picture.as_deref(), Some("https://upload.test/boc.jpg"));
    }

    /// The next size where the original has it, and nothing that counts.
    #[test]
    fn the_article_s_picture_is_as_large_as_it_is_shown() {
        let page = |wide: u32| {
            let doc = json(&format!(
                r#"{{"extract":"x","originalimage":{{"width":{wide}}},
                    "thumbnail":{{"source":"https://thumb.wikimedia.org/wikipedia/commons/thumb/0/0f/B.png/330px-B.png?utm_source=x"}}}}"#
            ));
            read_summary(&doc, "de", "B").unwrap().picture.unwrap()
        };
        assert!(page(1047).ends_with("/B.png/500px-B.png"));
        assert!(page(400).ends_with("/B.png/330px-B.png"));
    }

    #[test]
    fn wikidata_says_what_somebody_does() {
        let claims = read_claims(&json(
            r#"{"P106":[
                {"rank":"normal","mainsnak":{"datavalue":{"value":{"id":"Q486748"}}}},
                {"rank":"deprecated","mainsnak":{"datavalue":{"value":{"id":"Q33999"}}}},
                {"rank":"normal","mainsnak":{"snaktype":"somevalue"}}],
              "P21":[{"rank":"normal","mainsnak":{"datavalue":{"value":{"id":"Q6581072"}}}}],
              "P18":[
                {"rank":"normal","mainsnak":{"datavalue":{"value":"Old one.jpg"}}},
                {"rank":"preferred","mainsnak":{"datavalue":{"value":"New one.jpg"}}}],
              "P434":[
                {"rank":"normal","mainsnak":{"datavalue":{"value":"mb-1"}}},
                {"rank":"deprecated","mainsnak":{"datavalue":{"value":"mb-0"}}}]}"#,
        ));
        let brainz = vec!["mb-1".to_string()];
        assert_eq!(claims, Claims { picture: "New one.jpg".into(), jobs: vec!["Q486748".into()], form: "f".into(), brainz });
        assert_eq!(read_claims(&json("{}")), Claims::default());
    }

    /// Guessed at only where one alone bears the name.
    #[test]
    fn only_one_of_the_name_is_guessed_at() {
        let doc = json(
            r#"{"Q1":{"labels":{"en":{"value":"Coil"}}},"Q2":{"labels":{"en":{"value":"Coil Spring"}}},"Q3":{"missing":""}}"#,
        );
        assert_eq!(only("coil", &doc).as_deref(), Some("Q1"));
        let two = json(r#"{"Q1":{"labels":{"en":{"value":"Coil"}}},"Q2":{"labels":{"de":{"value":"coil"}}}}"#);
        assert_eq!(only("Coil", &two), None);
    }

    /// Files from before are asked about again only for what they lack.
    #[test]
    fn what_is_still_to_be_asked() {
        let mut info = ArtistInfo::default();
        assert_eq!(info.wants(), Wants::All);
        info.looked_up = "2026-09-26".into();
        assert_eq!(info.wants(), Wants::All, "MusicBrainz may only have been busy");
        info.found.mbid = "x".into();
        info.found.kind = "person".into();
        assert_eq!(info.wants(), Wants::All, "the words may only have met a busy source");
        info.words_sought = true;
        assert_eq!(info.wants(), Wants::Jobs);
        info.found.full_credit = Credit { from: "wikipedia".into(), ..Credit::default() };
        assert_eq!(info.wants(), Wants::All, "a picture that names nobody");
        info.found.jobs = Some(Vec::new());
        assert_eq!(info.wants(), Wants::Nothing);
        info.found = Found { mbid: "x".into(), kind: "gruppe".into(), ..Found::default() };
        assert_eq!(info.wants(), Wants::Nothing);
    }

    /// Whatever is there makes an answer, and the square picture stands
    /// beside the article's own.
    #[test]
    fn the_answers_are_put_together_as_they_come() {
        let mut parts = Parts::default();
        assert!(!parts.together("Hania Rani", "de").1);
        let summary = |text: &str| Summary { extract: text.into(), page: "https://w.test".into(), picture: None };
        parts.words = Some(Words {
            item: "Q1".into(),
            told: vec![("de".into(), summary("Pianistin.")), ("en".into(), summary("Pianist."))],
            picture: Some((vec![1], Credit { from: "wikimedia commons".into(), ..Credit::default() })),
            claims: Some(Claims { jobs: vec!["Q486748".into()], form: "f".into(), ..Claims::default() }),
            ..Words::default()
        });
        let (found, known, pictures) = parts.together("Hania Rani", "de");
        assert!(known);
        assert_eq!((found.about.as_str(), found.told.len()), ("Pianistin.", 2));
        assert_eq!(pictures.square, Some(vec![1]));
        let info = ArtistInfo { found, ..ArtistInfo::default() };
        assert_eq!(info.jobs().len(), 1, "said before MusicBrainz calls them a person");
        parts.square = Some((vec![2], "https://d.test".into()));
        parts.facts = Some(Found { kind: "person".into(), mbid: "m".into(), ..Found::default() });
        let (found, _, pictures) = parts.together("Hania Rani", "de");
        assert_eq!((pictures.square, pictures.full), (Some(vec![2]), Some(vec![1])));
        assert_eq!((found.picture_credit.from.as_str(), found.full_credit.from.as_str()), ("deezer", "wikimedia commons"));
        assert_eq!(found.links.iter().map(|l| l.label.as_str()).collect::<Vec<_>>(), ["wikipedia", "last.fm", "musicbrainz"]);
    }

    /// Only a real picture of exactly this artist.
    #[test]
    fn deezer_gives_a_picture_only_of_the_same_name() {
        let doc = json(
            r#"{"data":[
                {"name":"Coil Spring","picture_xl":"https://e.test/artist/aa/1000.jpg"},
                {"name":"Coil","picture_xl":"https://e.test/images/artist//1000x1000.jpg"},
                {"name":"COIL","picture_xl":"https://e.test/images/artist/bb/1000x1000.jpg"}]}"#,
        );
        assert_eq!(
            read_deezer(&doc, "Coil").map(|(url, _)| url).as_deref(),
            Some("https://e.test/images/artist/bb/1000x1000.jpg")
        );
    }

    /// A Wikimedia picture's wiki and file are read off its address, a
    /// thumbnail's or the file's own; the author and licence off the wiki's
    /// answer, without their markup.
    #[test]
    fn wikimedia_says_who_made_a_picture() {
        assert_eq!(
            wikimedia_file("https://upload.wikimedia.org/wikipedia/commons/thumb/7/7f/Boards_of_Canada.jpg/320px-Boards_of_Canada.jpg"),
            Some(("commons".to_string(), "Boards_of_Canada.jpg".to_string()))
        );
        assert_eq!(
            wikimedia_file("https://upload.wikimedia.org/wikipedia/en/a/ab/Coil_logo.png"),
            Some(("en".to_string(), "Coil_logo.png".to_string()))
        );
        assert_eq!(
            wikimedia_file("https://thumb.wikimedia.org/wikipedia/commons/thumb/0/0f/B.png/330px-B.png?utm_source=x"),
            Some(("commons".to_string(), "B.png".to_string()))
        );
        assert_eq!(wikimedia_file("https://e.test/a.jpg"), None);
        assert!(!is_free("https://upload.wikimedia.org/wikipedia/en/a/ab/Coil_logo.png"));
        let doc = json(
            r#"{"query":{"pages":{"123":{"imageinfo":[{"extmetadata":{
                "Artist":{"value":"<a href=\"//commons.wikimedia.org/wiki/User:X\">Jane &amp; Co</a>"},
                "LicenseShortName":{"value":"CC BY-SA 4.0"}}}]}}}}"#,
        );
        let mut credit = Credit::default();
        read_wikimedia(&doc, &mut credit);
        assert_eq!(credit.author, "Jane & Co");
        assert_eq!(credit.license, "CC BY-SA 4.0");
    }

    #[test]
    fn lastfm_gives_tags_similar_and_a_plain_biography() {
        let doc = json(
            r#"{"artist":{"name":"Aphex Twin",
                "similar":{"artist":[{"name":"Autechre"},{"name":"Squarepusher"}]},
                "tags":{"tag":{"name":"idm","url":"x"}},
                "bio":{"summary":"Richard D. James &amp; friends. <a href=\"https://www.last.fm/music/Aphex+Twin\">Read more on Last.fm</a>"}}}"#,
        );
        let info = read_lastfm(&doc).unwrap();
        assert!(is_named(&info, "aphex twin"));
        assert!(!is_named(&info, "Aphex Twins Tribute"));
        assert_eq!(info.similar, vec!["Autechre", "Squarepusher"]);
        assert_eq!(info.tags, vec!["idm"]);
        assert_eq!(info.bio, "Richard D. James & friends.");
    }

    #[test]
    fn lastfm_gives_the_kin_with_their_measure() {
        let doc = json(
            r#"{"similarartists":{"artist":[
                {"name":"Slowdive","match":"0.92"},
                {"name":"Ride","match":1},
                {"name":"  ","match":"0.5"},
                {"name":"Lush","match":"viel"}],"@attr":{"artist":"My Bloody Valentine"}}}"#,
        );
        let kin = read_kin(&doc);
        assert_eq!(
            kin,
            vec![
                Kin { name: "Slowdive".into(), weight: 0.92 },
                Kin { name: "Ride".into(), weight: 1.0 },
                Kin { name: "Lush".into(), weight: 0.0 },
            ]
        );
        assert!(read_kin(&json(r#"{"error":6,"message":"not found"}"#)).is_empty());
    }

    /// The paragraph follows the window's language when both were found,
    /// and says which language it is in when only the other was.
    #[test]
    fn the_paragraph_is_in_the_window_s_language_when_there_is_one() {
        let told = |lang: &str, text: &str| Told { lang: lang.into(), text: text.into(), from: "wikipedia".into() };
        let found = Found {
            about: "Ein Duo.".into(),
            about_from: "wikipedia".into(),
            told: vec![told("de", "Ein Duo."), told("en", "A duo.")],
            ..Found::default()
        };
        assert_eq!(found.about_in("en"), ("A duo.", "wikipedia", None));
        assert_eq!(found.about_in("de"), ("Ein Duo.", "wikipedia", None));
        let only = Found { told: vec![told("de", "Ein Duo.")], ..found.clone() };
        assert_eq!(only.about_in("en"), ("Ein Duo.", "wikipedia", Some("de")));
        let asked = |langs: &[&str]| Found { asked: langs.iter().map(|l| l.to_string()).collect(), ..found.clone() };
        assert!(asked(&["de", "en"]).lacks("ja"));
        assert!(!asked(&["de", "en", "ja"]).lacks("ja"));
        assert!(!asked(&[]).lacks("de"), "it has the German");
        let old = Found { told: Vec::new(), ..found };
        assert_eq!(old.about_in("en"), ("Ein Duo.", "wikipedia", None));
    }

    /// The page says what the panel says, and its front matter is readable.
    #[test]
    fn an_artist_comes_out_as_a_page() {
        let mut info = ArtistInfo {
            name: "Boards of Canada".into(),
            looked_up: "2026-09-26".into(),
            found: Found {
                kind: "gruppe".into(),
                origin: "Edinburgh".into(),
                about: "Ein Duo.".into(),
                about_from: "wikipedia".into(),
                tags: vec!["idm".into()],
                similar: vec!["Aphex Twin".into()],
                links: vec![Link { label: "bandcamp".into(), url: "https://boc.bandcamp.com".into() }],
                ..Found::default()
            },
            ..ArtistInfo::default()
        };
        info.own.note = "Geogaddi zuerst.".into();
        let page = to_markdown(&info, Some("Boards of Canada.jpg"));
        assert!(page.starts_with("---\nname: \"Boards of Canada\"\n"), "{page}");
        assert!(page.contains("tags: [\"idm\"]"));
        assert!(page.contains("# Boards of Canada"));
        assert!(page.contains("![](Boards%20of%20Canada.jpg)"));
        assert!(page.contains("Ein Duo."));
        assert!(page.contains("Geogaddi zuerst."));
        assert!(page.contains("- Aphex Twin"));
        assert!(page.contains("- [bandcamp](https://boc.bandcamp.com)"));
        assert_eq!(file_name("AC/DC: live?"), "AC DC  live");
        assert_eq!(file_name(".hidden"), "hidden");
    }

    /// Every artist on disk becomes a page, with the picture beside it.
    #[test]
    fn everything_gathered_is_exported() {
        let base = std::env::temp_dir().join(format!("kessler-export-{}", std::process::id()));
        let dir = base.join("artists");
        let to = base.join("out");
        let info = ArtistInfo { name: "Coil".into(), ..ArtistInfo::default() };
        save(&dir, 1, &info).unwrap();
        std::fs::write(picture_path(&dir, 1), b"jpeg").unwrap();
        save(&dir, 2, &ArtistInfo { name: "AC/DC".into(), ..ArtistInfo::default() }).unwrap();
        assert_eq!(export_all(&dir, &to).unwrap(), 2);
        assert!(to.join("Coil.md").is_file());
        assert!(to.join("Coil.jpg").is_file());
        assert!(to.join("AC DC.md").is_file());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// What the person wrote survives on disk, and wins over what was found.
    #[test]
    fn their_own_words_are_kept_and_come_first() {
        let dir = std::env::temp_dir().join(format!("kessler-artist-{}", std::process::id()));
        let mut info = ArtistInfo {
            name: "Coil".into(),
            found: Found { origin: "London".into(), tags: vec!["industrial".into()], ..Found::default() },
            ..ArtistInfo::default()
        };
        info.own.origin = "Weston-super-Mare".into();
        info.own.note = "zwei zeilen\nnotiz".into();
        save(&dir, 7, &info).unwrap();
        let back = load(&dir, 7).unwrap();
        assert_eq!(back, info);
        assert_eq!(back.origin(), "Weston-super-Mare");
        assert_eq!(back.style(), "industrial");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod timing {
    /// How long the real sources take, and what comes when:
    /// `WHO="Hania Rani" cargo test how_long -- --ignored --nocapture`.
    #[test]
    #[ignore = "asks the real sources"]
    fn how_long() {
        for name in std::env::var("WHO").unwrap_or("Hania Rani".into()).split(',') {
            let began = std::time::Instant::now();
            let told = |f: &super::Found, p: &super::Pictures| {
                let info = super::ArtistInfo { found: f.clone(), ..Default::default() };
                println!(
                    "{name} {:.1} s: {} | {} | {} | text {} | mitglieder {} | bild {} {:?}",
                    began.elapsed().as_secs_f32(), info.what(), f.origin, f.active, f.told.len(), f.members.len(), p.is_some(), f.full_credit
                );
            };
            let early = |f: super::Found, p: super::Pictures| told(&f, &p);
            match super::look_up(name, "de", None, Some(&early)) {
                Ok(all) => {
                    println!("= {name}: missing {:?}", all.missing);
                    told(&all.found, &all.pictures);
                }
                Err(e) => println!("= {name}: {e}"),
            }
        }
    }
}
