//! The rows over the stations and the lists they open: which of them stand
//! there, going into one and a step back out.

use crate::gui::*;
use crate::radio::lists::{Find, List};

/// A row in the stations' column that opens something.
pub struct Door {
    pub name: String,
    /// How many are behind it, where that is known.
    pub count: Option<u64>,
    pub opens: Opens,
    /// The head it stands under; empty under none.
    pub head: String,
}

/// What it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opens {
    /// A list in the stations' place.
    List(List),
    /// The songs kept, beside the stations.
    Songs,
    /// Every station kept again: the first of the rows where they have a
    /// column of their own.
    All,
}

impl Door {
    fn to(list: List, count: Option<usize>) -> Door {
        Door { name: list.title(), count: count.map(|n| n as u64), opens: Opens::List(list), head: String::new() }
    }
}

impl GuiApp {
    /// The rows over the stations: the lists switched on in the menu that hold
    /// something, or what the list open holds, where that is lands or genres.
    /// None under a search or the like stations.
    pub(in crate::gui) fn radio_doors(&self) -> Vec<Door> {
        let Some(radio) = self.radio.as_ref().filter(|r| r.similar.is_none()) else { return Vec::new() };
        if self.query().is_some() {
            return Vec::new();
        }
        let Some(list) = &radio.list else { return self.radio_filters() };
        self.doors_of(list)
    }

    /// The rows `list` holds: lands, genres, or what the directory brought.
    pub(in crate::gui) fn doors_of(&self, list: &List) -> Vec<Door> {
        let Some(radio) = self.radio.as_ref() else { return Vec::new() };
        match list {
            List::Lands => radio.shelves.lands.iter().map(|(code, urls)| Door::to(List::Land(code.clone()), Some(urls.len()))).collect(),
            List::Genres => radio.shelves.genres.iter().map(|(name, urls)| Door::to(List::Genre(name), Some(urls.len()))).collect(),
            List::Discover => {
                let genres = crate::radio::lists::genres().into_iter().map(|name| Door {
                    head: tr!("genres").to_string(),
                    ..Door::to(List::FoundGenre(name), None)
                });
                std::iter::once(Door::to(List::FoundLands, None)).chain(genres).collect()
            }
            List::FoundLands | List::FoundLand(_) | List::FoundGenre(_) => match radio.finds.of(list) {
                Some(Find::Failed) => vec![Door { name: tr!("noch einmal").to_string(), ..Door::to(list.clone(), None) }],
                Some(Find::Here(brought)) => {
                    let mut doors: Vec<Door> = brought
                        .lands
                        .iter()
                        .map(|(code, count)| {
                            let door = Door::to(List::FoundLand(code.clone()), Some(*count as usize));
                            Door { head: library::plain_letter(&crate::db::sort_key(&door.name)), ..door }
                        })
                        .collect();
                    if doors.first().is_some_and(|first| doors.iter().all(|door| door.head == first.head)) {
                        doors.iter_mut().for_each(|door| door.head.clear());
                    }
                    doors
                }
                _ => Vec::new(),
            },
            List::Heard | List::Land(_) | List::Genre(_) => Vec::new(),
        }
    }

    /// The lists switched on in the menu that hold something, as rows over the
    /// stations; in a column of their own the stations as they are first, the
    /// way back out of a list.
    pub(in crate::gui) fn radio_filters(&self) -> Vec<Door> {
        let Some(radio) = self.radio.as_ref() else { return Vec::new() };
        let ui = &self.config.ui;
        let mut doors = Vec::new();
        if self.filters_at.is_some() && !radio.kept.is_empty() {
            doors.push(Door { name: tr!("alle").to_string(), count: None, opens: Opens::All, head: String::new() });
        }
        if ui.radio_heard && !radio.tuned.is_empty() {
            doors.push(Door::to(List::Heard, None));
        }
        if ui.radio_lands && !radio.kept.is_empty() {
            doors.push(Door::to(List::Lands, Some(radio.shelves.lands.len())));
        }
        if ui.radio_genres && !radio.kept.is_empty() {
            doors.push(Door::to(List::Genres, Some(radio.shelves.genres.len())));
        }
        if ui.radio_songs && !radio.songs.is_empty() {
            let count = Some(radio.songs.len() as u64);
            doors.push(Door { name: tr!("gemerkte lieder").to_string(), count, opens: Opens::Songs, head: String::new() });
        }
        if ui.radio_discover || radio.kept.is_empty() {
            doors.push(Door::to(List::Discover, None));
        }
        doors
    }

    /// A row of the filters' column clicked: its list in the stations' place,
    /// the songs kept there too, or the stations again.
    pub(in crate::gui) fn open_radio_filter(&mut self, opens: Opens) {
        if let Some(radio) = self.radio.as_mut().filter(|_| opens != Opens::Songs || self.filters_at.is_some()) {
            radio.similar = None;
        }
        match opens {
            Opens::Songs if self.filters_at.is_some() => self.songs_in_the_stations_place(false),
            Opens::Songs => self.toggle_radio_songs(),
            Opens::List(list) => self.open_radio_list(list, false),
            Opens::All => {
                self.radio_songs_here = false;
                self.radio_on_the_list = false;
                if let Some(radio) = self.radio.as_mut() {
                    if radio.list.take().is_some() {
                        radio.cursor = 0;
                    }
                    radio.door = None;
                    radio.resting = true;
                }
            }
        }
    }

    /// The row over the stations the keyboard stands on, if it is there: put
    /// there, or because there is no station to stand on.
    pub(in crate::gui) fn radio_door(&self) -> Option<usize> {
        let doors = self.radio_doors().len();
        let door = self.radio.as_ref()?.door.filter(|at| *at < doors);
        door.or_else(|| (doors > 0 && self.radio_rows() == 0).then_some(0))
    }

    /// Beside the filters' own column, the lands or the genres of the stations
    /// kept, where one of them is chosen: they stand in a column before its
    /// stations, the one chosen marked, as the music's genres stand before the
    /// records of the genre chosen.
    pub(in crate::gui) fn radio_list_before(&self) -> Option<List> {
        if self.filters_at.is_none() || self.query().is_some() || self.songs_in_place() {
            return None;
        }
        let radio = self.radio.as_ref().filter(|r| r.similar.is_none())?;
        radio.list.as_ref()?.behind().filter(|behind| matches!(behind, List::Lands | List::Genres))
    }

    /// A land or genre chosen in the column before the stations, the keyboard
    /// staying there.
    pub(in crate::gui) fn choose_on_the_list(&mut self, list: List) {
        self.open_radio_list(list, false);
        self.radio_on_the_list = true;
        self.radio_follow = true;
    }

    /// `↑` `↓` in that column: the land or genre before or after the one
    /// chosen.
    pub(in crate::gui) fn step_on_the_list(&mut self, before: &List, by: i32) {
        let doors = self.doors_of(before);
        let now = self.radio.as_ref().and_then(|r| r.list.clone());
        let at = doors.iter().position(|door| Some(&door.opens) == now.as_ref().map(|l| Opens::List(l.clone())).as_ref()).unwrap_or(0);
        let to = super::doorstep::stepped(at, by, doors.len());
        if let Some(Opens::List(list)) = doors.into_iter().nth(to).map(|door| door.opens) {
            self.choose_on_the_list(list);
        }
    }

    /// „zurück" over that column: out of it, the keyboard on its filter.
    pub(in crate::gui) fn leave_the_list_before(&mut self, before: List) {
        self.radio_on_the_list = false;
        if let Some(radio) = self.radio.as_mut() {
            radio.list = Some(before);
        }
        self.step_back_in_radio();
    }

    /// Whether the songs kept stand in the stations' place: their filter
    /// chosen in the filters' own column, and something kept. A search and
    /// the like stations take the place over, as they do from a list.
    pub(in crate::gui) fn songs_in_place(&self) -> bool {
        self.radio_songs_here
            && self.filters_at.is_some()
            && self.query().is_none()
            && self.radio.as_ref().is_some_and(|radio| radio.similar.is_none() && !radio.songs.is_empty())
    }

    /// How many rows the stations' column has for the keyboard: the songs
    /// kept where they stand there, else the stations.
    pub(in crate::gui) fn radio_rows(&self) -> usize {
        if self.songs_in_place() {
            self.radio.as_ref().map_or(0, |radio| radio.songs.len())
        } else {
            self.radio_listed().len()
        }
    }

    /// The songs kept in the stations' place, as every other filter opens in
    /// the column beside the filters'; the songs out of the side, which would
    /// show them twice. `by_key`: the keyboard goes along to the first.
    pub(in crate::gui) fn songs_in_the_stations_place(&mut self, by_key: bool) {
        if self.radio_songs_open {
            self.toggle_radio_songs();
        }
        self.radio_songs_here = true;
        self.radio_heard_keys = None;
        self.radio_page_keys = false;
        self.nav_hand = None;
        self.naming_station = None;
        self.focus = Column::Artists;
        if let Some(radio) = self.radio.as_mut() {
            radio.list = None;
            radio.cursor = 0;
            radio.door = None;
            radio.resting = !by_key;
        }
    }

    /// Open `list` in the stations' place, the keyboard's row marked only
    /// where it was opened `by_key`.
    pub(in crate::gui) fn open_radio_list(&mut self, list: List, by_key: bool) {
        let Some(radio) = self.radio.as_mut() else { return };
        if list == List::Heard {
            let named = |t: &crate::radio::tuned::Tuned| crate::radio::tuned::Tuned {
                station: radio.kept.iter().find(|k| k.url == t.station.url).unwrap_or(&t.station).clone(),
                at: t.at.clone(),
            };
            radio.stood = radio.tuned.iter().map(named).collect();
        }
        radio.finds.ask(&list);
        radio.list = Some(list);
        self.radio_songs_here = false;
        self.radio_on_the_list = false;
        radio.cursor = 0;
        radio.door = None;
        radio.resting = !by_key;
        self.naming_station = None;
        self.radio_heard_keys = None;
        self.radio_page_keys = false;
        self.nav_hand = None;
        self.focus = Column::Artists;
    }

    /// A step back in the stations' column: out of the like stations, or out of
    /// a list to where it was opened, the keyboard on its row there. Whether
    /// there was one to take.
    pub(in crate::gui) fn step_back_in_radio(&mut self) -> bool {
        let songs = self.songs_in_place();
        let Some(radio) = self.radio.as_mut() else { return false };
        radio.cursor = if radio.similar.is_some() || radio.list.is_some() || songs { 0 } else { radio.cursor };
        if radio.similar.take().is_some() {
            radio.door = None;
            return true;
        }
        if songs {
            self.radio_songs_here = false;
            let door = self.radio_doors().iter().position(|door| door.opens == Opens::Songs);
            if let Some(radio) = self.radio.as_mut() {
                radio.door = door;
            }
            return true;
        }
        let Some(left) = radio.list.take() else { return false };
        radio.list = left.behind();
        let door = self.radio_doors().iter().position(|door| door.opens == Opens::List(left.clone()));
        if let Some(radio) = self.radio.as_mut() {
            radio.door = door;
        }
        true
    }

    /// Out of the list open where its row over the stations was switched off.
    pub(in crate::gui) fn leave_hidden_radio_list(&mut self) {
        let ui = &self.config.ui;
        let Some(radio) = self.radio.as_mut() else { return };
        let gone = radio.list.as_ref().is_some_and(|list| match list.first() {
            List::Heard => !ui.radio_heard,
            List::Lands => !ui.radio_lands,
            List::Genres => !ui.radio_genres,
            _ => !ui.radio_discover,
        });
        if gone {
            radio.list = None;
        }
        radio.door = None;
        if !ui.radio_songs {
            self.radio_songs_here = false;
        }
    }
}
