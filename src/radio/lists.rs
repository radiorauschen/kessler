//! The lists over the stations: those heard last, the kept ones by land and by
//! genre, and the directory to look through for new ones. One list stands in
//! the stations' column at a time; from a land or a genre a step back leads to
//! the list it was opened from.

use std::collections::HashMap;
use std::sync::mpsc;

use super::{lands, Standing, Station};

/// One of the lists.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum List {
    Heard,
    Lands,
    Genres,
    Land(String),
    Genre(&'static str),
    /// The way into the directory: its lands, and the genres.
    Discover,
    FoundLands,
    FoundLand(String),
    FoundGenre(&'static str),
}

impl List {
    /// The list a step back leads to; none for the stations themselves.
    pub fn behind(&self) -> Option<List> {
        match self {
            List::Land(_) => Some(List::Lands),
            List::Genre(_) => Some(List::Genres),
            List::FoundLand(_) => Some(List::FoundLands),
            List::FoundLands | List::FoundGenre(_) => Some(List::Discover),
            List::Heard | List::Lands | List::Genres | List::Discover => None,
        }
    }

    /// The row over the stations this list was come to by.
    pub fn first(&self) -> List {
        let mut list = self.clone();
        while let Some(behind) = list.behind() {
            list = behind;
        }
        list
    }

    /// Whether its stations are the directory's.
    pub fn found(&self) -> bool {
        matches!(self, List::FoundLand(_) | List::FoundGenre(_))
    }

    /// What it is called, in the language spoken.
    pub fn title(&self) -> String {
        match self {
            List::Heard => tr!("zuletzt gehört").to_string(),
            List::Lands | List::FoundLands => tr!("länder").to_string(),
            List::Genres => tr!("genres").to_string(),
            List::Discover => tr!("entdecken").to_string(),
            List::Land(code) | List::FoundLand(code) => lands::name(code),
            List::Genre(name) | List::FoundGenre(name) => crate::lang::t(name).to_string(),
        }
    }
}

/// The directory's tags are free words — „electronic", „electronica", towns,
/// frequencies —, so they are gathered into a few genres; a station may belong
/// to several.
struct StationGenre {
    name: &'static str,
    /// Words a tag must hold, each as a whole word or words.
    words: &'static [&'static str],
    /// The tags the directory is asked for.
    asked: &'static [&'static str],
}

/// Where a station's tags name no genre.
const OTHER: &str = "andere";

const GENRES: &[StationGenre] = &[
    StationGenre { name: "ambient", words: &["ambient", "chillout", "chill out", "chill", "downtempo", "drone", "meditation"], asked: &["ambient", "chillout"] },
    StationGenre { name: "country & folk", words: &["country", "folk", "americana", "bluegrass", "singer songwriter"], asked: &["country", "folk"] },
    StationGenre {
        name: "elektronisch",
        words: &[
            "electronic", "electronica", "elektronisch", "elektro", "electro", "techno", "house", "trance", "dance", "club", "edm", "dnb",
            "drum and bass", "dubstep", "minimal", "idm",
        ],
        asked: &["electronic", "techno", "house"],
    },
    StationGenre {
        name: "freies radio",
        words: &[
            "community radio", "community", "freies radio", "free radio", "college radio", "campus radio", "university radio", "student radio",
            "independent radio", "non commercial",
        ],
        asked: &["community radio", "freies radio", "college radio"],
    },
    StationGenre { name: "hiphop", words: &["hiphop", "hip hop", "rap"], asked: &["hip hop", "hiphop"] },
    StationGenre { name: "jazz", words: &["jazz", "smoothjazz", "swing", "bebop"], asked: &["jazz"] },
    StationGenre {
        name: "klassik",
        words: &["classical", "klassik", "classique", "clasica", "classica", "opera", "oper", "baroque"],
        asked: &["classical", "klassik"],
    },
    StationGenre { name: "kultur", words: &["culture", "kultur", "cultura", "arts", "literature"], asked: &["culture", "kultur"] },
    StationGenre {
        name: "nachrichten",
        words: &["news", "nachrichten", "noticias", "talk", "information", "info", "informationen", "actualites"],
        asked: &["news", "nachrichten"],
    },
    StationGenre { name: "pop", words: &["pop", "hits", "hit music", "top 40", "chart", "charts", "schlager"], asked: &["pop"] },
    StationGenre { name: "reggae", words: &["reggae", "dub", "ska", "dancehall", "roots"], asked: &["reggae"] },
    StationGenre { name: "rock", words: &["rock", "metal", "punk", "indie", "alternative", "grunge"], asked: &["rock", "indie"] },
    StationGenre { name: "soul & funk", words: &["soul", "funk", "rnb", "r b", "disco", "motown"], asked: &["soul", "funk"] },
    StationGenre {
        name: "weltmusik",
        words: &["world music", "world", "weltmusik", "latin", "salsa", "cumbia", "african", "afrobeat", "ethnic"],
        asked: &["world music", "afrobeat"],
    },
];

/// By name in the language spoken, „andere" last.
fn genre_key(name: &str) -> (bool, String) {
    (name == OTHER, crate::db::sort_key(crate::lang::t(name)))
}

/// Every genre there is, by name.
pub fn genres() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = GENRES.iter().map(|g| g.name).collect();
    names.sort_by_cached_key(|name| genre_key(name));
    names
}

/// The genres a station's tags name; „andere" where they name none.
pub(super) fn genres_of(tags: &str) -> Vec<&'static str> {
    let tags: Vec<String> = tags
        .split(',')
        .map(|tag| {
            let folded = crate::db::sort_key(tag);
            let words: Vec<&str> = folded.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
            format!(" {} ", words.join(" "))
        })
        .collect();
    let holds = |word: &str| {
        let whole = format!(" {word} ");
        tags.iter().any(|tag| tag.contains(&whole))
    };
    let found: Vec<&'static str> = GENRES.iter().filter(|genre| genre.words.iter().any(|word| holds(word))).map(|genre| genre.name).collect();
    if found.is_empty() { vec![OTHER] } else { found }
}

/// The kept stations by land and by genre, each group with its stations'
/// addresses. Gathered anew only when a station came, went or changed.
#[derive(Debug, Default)]
pub struct Shelves {
    stamp: Option<u64>,
    pub lands: Vec<(String, Vec<String>)>,
    pub genres: Vec<(&'static str, Vec<String>)>,
}

impl Shelves {
    pub fn gather(&mut self, kept: &[Station]) {
        use std::hash::{Hash, Hasher};
        let mut stamp = std::collections::hash_map::DefaultHasher::new();
        crate::lang::current().key().hash(&mut stamp);
        for station in kept {
            (&station.url, &station.tags, &station.country, &station.countrycode).hash(&mut stamp);
        }
        let stamp = Some(stamp.finish());
        if self.stamp == stamp {
            return;
        }
        let mut by_land: HashMap<String, Vec<String>> = HashMap::new();
        let mut by_genre: HashMap<&'static str, Vec<String>> = HashMap::new();
        for station in kept {
            by_land.entry(lands::of(station)).or_default().push(station.url.clone());
            for genre in genres_of(&station.tags) {
                by_genre.entry(genre).or_default().push(station.url.clone());
            }
        }
        let mut by_land: Vec<_> = by_land.into_iter().collect();
        by_land.sort_by_cached_key(|(code, _)| lands::key(code));
        let mut by_genre: Vec<_> = by_genre.into_iter().collect();
        by_genre.sort_by_cached_key(|(name, _)| genre_key(name));
        *self = Shelves { stamp, lands: by_land, genres: by_genre };
    }
}

/// What the directory brings for one list: its lands with how many stations
/// each has, or stations.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Brought {
    pub lands: Vec<(String, u64)>,
    pub stations: Vec<Station>,
}

/// One list asked for.
#[derive(Debug)]
pub enum Find {
    Asking(mpsc::Receiver<Result<Brought, String>>),
    Here(Brought),
    Failed,
}

/// What the directory was asked for under „entdecken": each list only as it
/// opens, and kept while the radio is open, so a step back finds its rows at
/// once.
#[derive(Debug, Default)]
pub struct Finds {
    asked: HashMap<List, Find>,
}

impl Finds {
    pub fn of(&self, list: &List) -> Option<&Find> {
        self.asked.get(list)
    }

    /// Ask for `list`, unless it is here or being asked for.
    pub fn ask(&mut self, list: &List) {
        if !matches!(list, List::FoundLands | List::FoundLand(_) | List::FoundGenre(_)) || matches!(self.of(list), Some(Find::Asking(_) | Find::Here(_))) {
            return;
        }
        let (tell, answer) = mpsc::channel();
        let wanted = list.clone();
        std::thread::Builder::new()
            .name("kessler-radio-lists".into())
            .spawn(move || {
                let _ = tell.send(bring(&wanted));
            })
            .ok();
        self.asked.insert(list.clone(), Find::Asking(answer));
    }

    /// Take in what came back: whether anything did, and what went wrong.
    pub fn take(&mut self) -> (bool, Vec<String>) {
        let mut changed = false;
        let mut trouble = Vec::new();
        for find in self.asked.values_mut() {
            let Find::Asking(answer) = find else { continue };
            *find = match answer.try_recv() {
                Ok(Ok(brought)) => Find::Here(brought),
                Ok(Err(why)) => {
                    trouble.push(why);
                    Find::Failed
                }
                Err(mpsc::TryRecvError::Disconnected) => Find::Failed,
                Err(mpsc::TryRecvError::Empty) => continue,
            };
            changed = true;
        }
        (changed, trouble)
    }

    pub fn waiting(&self) -> bool {
        self.asked.values().any(|find| matches!(find, Find::Asking(_)))
    }
}

/// How many stations a land or a genre shows, the most liked.
const MOST: usize = 100;

/// Ask the directory for one list.
fn bring(list: &List) -> Result<Brought, String> {
    match list {
        List::FoundLands => Ok(Brought { lands: lands_in(&super::ask_at("countries", &[("hidebroken", "true".into())])?), ..Brought::default() }),
        List::FoundLand(code) => {
            let answer = super::ask_by(&[("countrycode", code.clone())], MOST * 3 / 2)?;
            Ok(Brought { stations: gathered(super::entries_in(&answer), Vec::new()), ..Brought::default() })
        }
        List::FoundGenre(name) => {
            let asked = GENRES.iter().find(|g| g.name == *name).map_or(&[][..], |g| g.asked);
            let answers: Vec<Result<String, String>> = std::thread::scope(|threads| {
                let asking: Vec<_> = asked.iter().map(|tag| threads.spawn(move || super::ask_by(&[("tag", tag.to_string())], MOST))).collect();
                asking.into_iter().map(|a| a.join().unwrap_or_else(|_| Err("abgebrochen".into()))).collect()
            });
            if let Some(why) = answers.iter().all(Result::is_err).then(|| answers.iter().find_map(|a| a.as_ref().err())).flatten() {
                return Err(why.clone());
            }
            let of_it = answers.iter().flatten().flat_map(|answer| super::entries_in(answer)).filter(|(_, standing)| standing.genres.contains(name));
            let (meant, rest) = of_it.partition(|(_, standing)| standing.genres.len() <= 3);
            Ok(Brought { stations: gathered(meant, rest), ..Brought::default() })
        }
        _ => Ok(Brought::default()),
    }
}

/// The lands in a directory answer, one it lists twice counted together, by
/// name.
fn lands_in(answer: &str) -> Vec<(String, u64)> {
    let Some(json) = crate::json::Json::parse(answer) else { return Vec::new() };
    let mut counted: HashMap<String, u64> = HashMap::new();
    for entry in json.as_array().unwrap_or(&[]) {
        let code = entry.text("iso_3166_1").unwrap_or("").trim().to_uppercase();
        let count = entry.get("stationcount").and_then(|n| n.as_number()).unwrap_or(0.0);
        if code.len() == 2 && count > 0.0 {
            *counted.entry(code).or_default() += count as u64;
        }
    }
    let mut lands: Vec<_> = counted.into_iter().collect();
    lands.sort_by_cached_key(|(code, _)| lands::key(code));
    lands
}

/// The most liked first, `rest` after them, each station once: listed again in
/// another quality it has the same name, or the same stream. One without a
/// picture takes that of its twin.
fn gathered(mut found: Vec<(Station, Standing)>, mut rest: Vec<(Station, Standing)>) -> Vec<Station> {
    for part in [&mut found, &mut rest] {
        part.sort_by(|a, b| b.1.votes.total_cmp(&a.1.votes));
    }
    let mut stations: Vec<Station> = Vec::new();
    let mut at_name: HashMap<String, usize> = HashMap::new();
    let mut streams: std::collections::HashSet<String> = std::collections::HashSet::new();
    for (station, _) in found.into_iter().chain(rest) {
        let name = station.name.to_lowercase();
        let stream = match station.url.split_once('?') {
            Some((stream, asked)) if !asked.contains("id=") => stream.to_string(),
            _ => station.url.clone(),
        };
        if let Some(twin) = at_name.get(&name).map(|at| &mut stations[*at]) {
            if twin.favicon.is_empty() {
                twin.favicon = station.favicon;
            }
            continue;
        }
        if !streams.insert(stream) {
            continue;
        }
        at_name.insert(name, stations.len());
        stations.push(station);
    }
    stations.truncate(MOST);
    stations
}

#[cfg(test)]
mod tests {
    use super::*;

    fn station(name: &str, url: &str) -> Station {
        Station { name: name.into(), ..Station::by_address(url) }
    }

    #[test]
    fn a_step_back_leads_where_it_was_come_from() {
        assert_eq!(List::FoundLand("JP".into()).behind(), Some(List::FoundLands));
        assert_eq!(List::FoundLand("JP".into()).first(), List::Discover);
        assert_eq!(List::Genre("jazz").first(), List::Genres);
        assert_eq!(List::Heard.behind(), None);
    }

    #[test]
    fn tags_are_gathered_into_genres() {
        assert_eq!(genres_of("Hip-Hop, rap"), ["hiphop"]);
        assert_eq!(genres_of("smooth jazz, soul"), ["jazz", "soul & funk"]);
        assert_eq!(genres_of("popular, berlin"), [OTHER]);
        assert_eq!(genres_of(""), [OTHER]);
        assert_eq!(genres_of("música clásica"), ["klassik"]);
    }

    #[test]
    fn the_kept_stand_by_land_and_by_genre() {
        let a = Station { countrycode: "jp".into(), tags: "jazz, soul".into(), ..station("a", "http://a") };
        let b = Station { countrycode: "de".into(), tags: "jazz".into(), ..station("b", "http://b") };
        let c = station("c", "http://c");
        let mut shelves = Shelves::default();
        shelves.gather(&[c, a, b.clone()]);
        let codes: Vec<&str> = shelves.lands.iter().map(|(code, _)| code.as_str()).collect();
        assert_eq!(codes, ["DE", "JP", lands::NONE]);
        let genres: Vec<(&str, usize)> = shelves.genres.iter().map(|(name, urls)| (*name, urls.len())).collect();
        assert_eq!(genres, [("jazz", 2), ("soul & funk", 1), (OTHER, 1)]);
        shelves.gather(&[b]);
        assert_eq!(shelves.lands.len(), 1);
    }

    #[test]
    fn a_station_listed_twice_is_shown_once_with_its_picture() {
        let liked = |votes: f64| Standing { votes, ..Standing::default() };
        let pictured = Station { favicon: "http://pic".into(), ..station("FIP", "http://fip/low") };
        let found = vec![
            (station("nts", "http://nts/1?a=1"), liked(5.0)),
            (station("fip", "http://fip/high"), liked(9.0)),
            (pictured, liked(2.0)),
            (station("nts again", "http://nts/1?a=2"), liked(1.0)),
        ];
        let shown = gathered(found, vec![(station("everything", "http://all"), liked(900.0))]);
        let names: Vec<&str> = shown.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["fip", "nts", "everything"]);
        assert_eq!(shown[0].favicon, "http://pic");
    }

    #[test]
    fn a_land_listed_twice_is_counted_together() {
        let lands = lands_in(r#"[{"iso_3166_1":"JP","stationcount":3},{"iso_3166_1":"jp","stationcount":2},{"iso_3166_1":"DE","stationcount":7},{"iso_3166_1":"","stationcount":9}]"#);
        assert_eq!(lands, [("DE".to_string(), 7), ("JP".to_string(), 5)]);
    }
}
