//! The rows over the artists that are not in the database's own order: the
//! records by when they were heard, and the genres, in the column theirs opens.

use crate::db::filters::RecordKey;
use crate::db::models::Album;
use crate::db::sort_key;
use crate::error::Result;
use crate::gui::app::opens_on::OpensOn;
use crate::gui::{ArtistRow, Column, GuiApp, SortField, SortOrder};

/// How long a record has to have been left alone to stand under „lange nicht
/// gehört", in days.
const LONG_AGO: i64 = 30;

/// The records of „zuletzt gehört" or „lange nicht gehört" as they stood when
/// the row was chosen. Kept, because playing one from the list would else pull
/// it to the top, or out of the list, from under the hand.
pub struct ByHearing {
    row: ArtistRow,
    records: Vec<(RecordKey, String)>,
}

fn key_of(album: &Album) -> RecordKey {
    (sort_key(&album.artist), sort_key(&album.name))
}

impl GuiApp {
    /// Whether the genres have their column beside the names: while their row
    /// among those is the one chosen, and there are any.
    pub(in crate::gui) fn genres_open(&self) -> bool {
        ArtistRow::at(self.artist_index) == ArtistRow::Genres && !self.genres.is_empty()
    }

    /// Put the genres' column away: the first column is back where it opens.
    pub(in crate::gui) fn close_the_genres(&mut self) -> Result<()> {
        let home = Some(self.home()).filter(|home| *home != OpensOn::Genres).unwrap_or(OpensOn::Albums);
        self.select(Column::Artists, home.row().index())?;
        self.names_open = home == OpensOn::Names;
        Ok(())
    }

    /// Whether one of the two rows by hearing is the one selected.
    pub fn showing_by_hearing(&self) -> bool {
        matches!(ArtistRow::at(self.artist_index), ArtistRow::Heard | ArtistRow::Unheard)
    }

    /// The genre chosen in their column; none on „alle" there, or without it.
    pub(in crate::gui) fn chosen_genre(&self) -> Option<&crate::db::filters::Genre> {
        self.genre_index.checked_sub(1).filter(|_| self.genres_open()).and_then(|at| self.genres.get(at))
    }

    /// Read the genres anew, the one chosen staying chosen by its name. With
    /// none left their column is gone, and the first is back where it opens.
    pub(in crate::gui) fn reload_genres(&mut self, query: Option<&str>) -> Result<()> {
        let on_genres = ArtistRow::at(self.artist_index) == ArtistRow::Genres;
        let kept = self.chosen_genre().map(|g| g.name.clone());
        self.genres = if self.config.ui.show_genres && !self.showing_ipod() {
            self.db.genres(query)?
        } else {
            Vec::new()
        };
        self.genre_index = self.genres.iter().position(|g| Some(&g.name) == kept.as_ref()).map_or(0, |at| at + 1);
        if on_genres && self.genres.is_empty() {
            self.go_home();
            if self.home() == OpensOn::Genres {
                self.artist_index = ArtistRow::All.index();
            }
        }
        Ok(())
    }

    /// The columns read anew after rows over the artists were switched on or
    /// off, from home where the row shown is one that went — they would go on
    /// showing a row nobody can see.
    pub(in crate::gui) fn leave_hidden_music_row(&mut self) -> Result<()> {
        let ui = &self.config.ui;
        let gone = match ArtistRow::at(self.artist_index) {
            ArtistRow::Recent => !ui.show_recent,
            ArtistRow::Heard => !ui.show_heard,
            ArtistRow::Unheard => !ui.show_unheard,
            ArtistRow::Compilations => !ui.show_compilations,
            ArtistRow::Genres => !ui.show_genres,
            ArtistRow::All | ArtistRow::Named(_) => false,
        };
        if gone {
            self.go_home();
            self.album_index = 0;
            self.track_index = 0;
        }
        self.reload_all()
    }

    /// Forget how the rows by hearing stood, so choosing one asks again.
    pub(in crate::gui) fn forget_hearing(&mut self) {
        self.by_hearing = None;
    }

    /// „zuletzt gehört" and „lange nicht gehört": their records in the album
    /// column, and in the track list each of them whole — or the one picked.
    pub(in crate::gui) fn reload_by_hearing(&mut self, query: Option<&str>) -> Result<()> {
        let row = ArtistRow::at(self.artist_index);
        if self.by_hearing.as_ref().is_none_or(|stood| stood.row != row) {
            let most = crate::config::RECENT_SHOWN;
            let records = if row == ArtistRow::Heard {
                self.db.records_heard(most)?
            } else {
                let before = chrono::Local::now().naive_local() - chrono::Duration::days(LONG_AGO);
                self.db.records_unheard(before, most)?
            };
            self.by_hearing = Some(ByHearing { row, records });
        }

        let mut shelf: std::collections::HashMap<RecordKey, Album> =
            self.db.get_albums(None, query)?.into_iter().map(|album| (key_of(&album), album)).collect();
        self.albums = self
            .by_hearing
            .iter()
            .flat_map(|stood| &stood.records)
            .filter_map(|(key, heard)| {
                let mut album = shelf.remove(key)?;
                album.added = heard.clone();
                Some(album)
            })
            .collect();
        if self.album_index > self.albums.len() {
            self.album_index = 0;
        }

        self.tracks = match self.album_index.checked_sub(1).and_then(|at| self.albums.get(at)) {
            Some(album) => {
                let (sort, order) = self.track_order();
                self.db.get_tracks(Some(&album.artist), Some(&album.name), sort, order, query)?
            }
            None => {
                let mut tracks = Vec::new();
                for album in &self.albums {
                    tracks.extend(self.db.get_tracks(
                        Some(&album.artist),
                        Some(&album.name),
                        SortField::Artist,
                        SortOrder::Ascending,
                        query,
                    )?);
                }
                tracks
            }
        };
        self.compiled.clear();
        self.guests.clear();
        if self.track_index >= self.tracks.len() {
            self.track_index = 0;
        }
        self.reset_track_selection();
        Ok(())
    }

    /// Only the records of the genre chosen, where one is.
    pub(in crate::gui) fn keep_genre_albums(&self, albums: &mut Vec<Album>) {
        if let Some(genre) = self.chosen_genre() {
            albums.retain(|album| genre.records.contains(&key_of(album)));
        }
    }

    /// The same for their tracks.
    pub(in crate::gui) fn keep_genre_tracks(&self, tracks: &mut Vec<crate::db::models::Track>) {
        if let Some(genre) = self.chosen_genre() {
            tracks.retain(|t| {
                genre.records.contains(&(sort_key(crate::db::grouping_artist(t)), sort_key(&t.album)))
            });
        }
    }
}
