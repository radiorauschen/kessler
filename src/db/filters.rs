//! What the filters over the artists ask of the library: the records in the
//! order they were heard, and the genres with the records in each.
//!
//! All of them speak of whole records, by the two keys a record is grouped
//! under — see [`RecordKey`].

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::params;

use super::{filter_conditions, filter_patterns, shelf_key, Database};
use crate::error::Result;

/// A record as the queries group it: the artist's key and the title's, as
/// [`super::sort_key`] makes them.
pub type RecordKey = (String, String);

/// One genre, and the records it is said of.
#[derive(Debug, Clone, PartialEq)]
pub struct Genre {
    /// In small letters, so that spellings differing only in case are one.
    pub name: String,
    pub records: HashSet<RecordKey>,
    pub track_count: u32,
}

/// What taggers write where they know no genre: it says nothing.
const NO_GENRE: [&str; 6] = ["andere", "anderes", "other", "unbekannt", "unknown", "misc"];

/// A genre as the list names it, or `None` where the tag says nothing: empty,
/// one of [`NO_GENRE`], or one of ID3's old numbers, „(17)".
fn genre_said(tag: &str) -> Option<String> {
    let said = tag.trim().to_lowercase();
    let numbered = said.strip_prefix('(').is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    (!said.is_empty() && !numbered && !NO_GENRE.contains(&said.as_str())).then_some(said)
}

impl Database {
    /// The records heard last, the latest first, each with when that was.
    pub fn records_heard(&self, most: usize) -> Result<Vec<(RecordKey, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT artist_key, album_key, MAX(last_played) AS heard FROM tracks
             WHERE last_played IS NOT NULL AND last_played != ''
             GROUP BY artist_key, album_key
             ORDER BY heard DESC, album_key, artist_key LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![most as i64], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// The records not heard since `before`, the longest ago first, each with
    /// when it was last heard — empty for never. One never heard counts from
    /// the day it came into the library, so what has only just arrived is not
    /// among them.
    pub fn records_unheard(&self, before: chrono::NaiveDateTime, most: usize) -> Result<Vec<(RecordKey, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT artist_key, album_key, COALESCE(MAX(NULLIF(last_played, '')), '') AS heard,
                    COALESCE(MAX(NULLIF(last_played, '')), MAX(date_added)) AS since
             FROM tracks
             GROUP BY artist_key, album_key HAVING since < ?1
             ORDER BY since, album_key, artist_key LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![before.to_string(), most as i64], |r| {
            Ok(((r.get(0)?, r.get(1)?), r.get(2)?))
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// The genres, in the shelf's order. A record is in one: the one most of
    /// its tracks name, so that it stays whole. With a `filter`, only the
    /// records with a track matching it.
    pub fn genres(&self, filter: Option<&str>) -> Result<Vec<Genre>> {
        let patterns = filter_patterns(filter);
        let matching = match filter_conditions(&patterns, 1) {
            conditions if conditions.is_empty() => "1".to_string(),
            conditions => format!("({conditions})"),
        };
        let mut stmt = self.conn.prepare(&format!(
            "SELECT artist_key, album_key, genre, COUNT(*), SUM({matching}) FROM tracks
             GROUP BY artist_key, album_key, genre"
        ))?;
        let rows = stmt.query_map(rusqlite::params_from_iter(patterns.iter()), |r| {
            Ok(((r.get(0)?, r.get(1)?), r.get::<_, String>(2)?, r.get::<_, u32>(3)?, r.get::<_, u32>(4)?))
        })?;

        #[derive(Default)]
        struct Record {
            named: BTreeMap<String, u32>,
            matching: u32,
        }
        let mut records: HashMap<RecordKey, Record> = HashMap::new();
        for row in rows {
            let (key, tag, tracks, matching) = row?;
            let record = records.entry(key).or_default();
            record.matching += matching;
            if let Some(said) = genre_said(&tag) {
                *record.named.entry(said).or_default() += tracks;
            }
        }

        let mut genres: HashMap<String, Genre> = HashMap::new();
        for (key, record) in records {
            if record.matching == 0 {
                continue;
            }
            let most = record.named.values().max().copied();
            let Some(name) = record.named.into_iter().find(|(_, n)| Some(*n) == most).map(|(name, _)| name) else {
                continue;
            };
            let genre = genres.entry(name.clone()).or_insert_with(|| Genre { name, records: HashSet::new(), track_count: 0 });
            genre.track_count += record.matching;
            genre.records.insert(key);
        }
        let mut genres: Vec<Genre> = genres.into_values().collect();
        genres.sort_by_cached_key(|g| (shelf_key(&g.name), g.name.clone()));
        Ok(genres)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::models::Track;

    fn at(day: &str) -> chrono::NaiveDateTime {
        chrono::NaiveDateTime::parse_from_str(&format!("{day} 10:00:00"), "%Y-%m-%d %H:%M:%S").unwrap()
    }

    fn put(db: &Database, artist: &str, album: &str, title: &str, genre: &str, added: &str, heard: Option<&str>) {
        db.upsert_track(&Track {
            id: 0,
            path: format!("/m/{artist}/{album}/{title}.mp3").into(),
            title: title.into(),
            artist: artist.into(),
            album_artist: String::new(),
            album: album.into(),
            genre: genre.into(),
            year: None,
            track_number: None,
            disc_number: None,
            duration_secs: 100.0,
            bitrate: None,
            sample_rate: None,
            file_size: 1,
            format: "mp3".into(),
            rating: 0,
            play_count: 0,
            last_played: heard.map(at),
            date_added: at(added),
            date_modified: at(added),
            file_hash: None,
            has_artwork: false,
        })
        .unwrap();
    }

    fn albums(rows: Vec<(RecordKey, String)>) -> Vec<String> {
        rows.into_iter().map(|((_, album), _)| album).collect()
    }

    #[test]
    fn records_run_in_the_order_they_were_heard() {
        let db = Database::open_memory().unwrap();
        put(&db, "a", "one", "1", "", "2026-01-01", Some("2026-02-01"));
        put(&db, "a", "one", "2", "", "2026-01-01", Some("2026-09-20"));
        put(&db, "b", "two", "1", "", "2026-01-01", Some("2026-05-01"));
        put(&db, "c", "never", "1", "", "2026-03-01", None);
        put(&db, "d", "just in", "1", "", "2026-09-28", None);

        assert_eq!(albums(db.records_heard(80).unwrap()), ["one", "two"]);
        assert_eq!(albums(db.records_heard(1).unwrap()), ["one"]);
        let unheard = db.records_unheard(at("2026-09-01"), 80).unwrap();
        assert_eq!(unheard[0].1, "");
        assert!(unheard[1].1.starts_with("2026-05-01"));
        assert_eq!(albums(unheard), ["never", "two"]);
    }

    #[test]
    fn a_record_is_in_the_genre_most_of_it_names() {
        let db = Database::open_memory().unwrap();
        put(&db, "a", "one", "1", "Techno", "2026-01-01", None);
        put(&db, "a", "one", "2", " techno", "2026-01-01", None);
        put(&db, "a", "one", "3", "House", "2026-01-01", None);
        put(&db, "b", "two", "1", "Ambient", "2026-01-01", None);
        put(&db, "c", "three", "1", "Other", "2026-01-01", None);
        put(&db, "d", "four", "1", "(17)", "2026-01-01", None);
        put(&db, "e", "five", "1", "", "2026-01-01", None);

        let said = |filter| -> Vec<(String, u32)> {
            db.genres(filter).unwrap().into_iter().map(|g| (g.name, g.track_count)).collect()
        };
        assert_eq!(said(None), [("ambient".to_string(), 1), ("techno".to_string(), 3)]);
        assert_eq!(said(Some("two")), [("ambient".to_string(), 1)]);
        assert!(said(Some("five")).is_empty());
    }
}
