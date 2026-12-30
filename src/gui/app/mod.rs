//! The window's own behaviour, in the order a reader might want it: each
//! file is one more `impl GuiApp`, grouped by what it is about. The state
//! itself — [`crate::gui::GuiApp`] and its types — is in [`crate::gui`].

mod lists;
mod device;
pub(in crate::gui) mod doorstep;
mod filters;
mod nav_column;
mod navigation;
pub(in crate::gui) mod opens_on;
mod tags;
mod playback;
mod look;
mod music;
mod panels;
mod artists;
mod lyrics;
mod eq;
mod radio;
mod radio_lists;
mod scrobbling;
mod side_choice;
mod side_keys;
#[cfg(test)]
mod side_walk;
mod keys;
mod podcast_keys;
mod reel;
mod data;
pub mod podcasts;
pub mod sync;
pub mod phone;
pub mod phone_wlan;

pub(in crate::gui) use filters::ByHearing;
pub(in crate::gui) use look::ZoomDip;
pub(in crate::gui) use podcast_keys::ShowRow;
pub(in crate::gui) use radio_lists::Opens;
pub(in crate::gui) use side_choice::{Beside, SideChoice};
pub(in crate::gui) use nav_column::{NavHand, NavRow};
pub(in crate::gui) use side_keys::{EPISODE_PAGE, STATION_PAGE};
pub(in crate::gui) use reel::{Film, Reel, Written};
