//! The stations tuned in to, kept or not, the last first: what „zuletzt
//! gehört" over the stations lists. Beside the settings in `radio-tuned.toml`,
//! read as the radio opens and written once a station has answered.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::Station;

/// How many are kept; those heard longest ago go first.
const KEPT: usize = 100;

/// A station and when it was last tuned in to (`YYYY-MM-DD HH:MM`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tuned {
    pub at: String,
    pub station: Station,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    tuned: Vec<Tuned>,
}

fn path() -> PathBuf {
    crate::config::Config::config_dir().join("radio-tuned.toml")
}

/// What was kept, or nothing.
pub fn read() -> Vec<Tuned> {
    std::fs::read_to_string(path()).ok().and_then(|text| toml::from_str::<File>(&text).ok()).unwrap_or_default().tuned
}

/// `station` tuned in to now: put first, and the list as it stands then.
pub fn note(station: &Station) -> Vec<Tuned> {
    let tuned = put_first(read(), station, chrono::Local::now().format("%Y-%m-%d %H:%M").to_string());
    let file = File { tuned };
    if let Ok(text) = toml::to_string(&file) {
        let _ = std::fs::create_dir_all(crate::config::Config::config_dir());
        let _ = std::fs::write(path(), text);
    }
    file.tuned
}

fn put_first(mut tuned: Vec<Tuned>, station: &Station, at: String) -> Vec<Tuned> {
    tuned.retain(|t| t.station.url != station.url);
    tuned.insert(0, Tuned { at, station: station.clone() });
    tuned.truncate(KEPT);
    tuned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_station_tuned_in_to_again_stands_first_once() {
        let mut tuned = Vec::new();
        for (url, at) in [("http://a", "2026-10-20 09:00"), ("http://b", "2026-10-20 10:00"), ("http://a", "2026-10-21 08:00")] {
            tuned = put_first(tuned, &Station::by_address(url), at.to_string());
        }
        let said: Vec<(&str, &str)> = tuned.iter().map(|t| (t.station.url.as_str(), t.at.as_str())).collect();
        assert_eq!(said, [("http://a", "2026-10-21 08:00"), ("http://b", "2026-10-20 10:00")]);
        let text = toml::to_string(&File { tuned: tuned.clone() }).unwrap();
        assert_eq!(toml::from_str::<File>(&text).unwrap().tuned, tuned);
    }
}
