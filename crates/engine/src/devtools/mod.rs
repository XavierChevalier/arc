//! Our side of the `DevTools` protocol: scripts kept apart from pages, captures, playback, logins,
//! colour scheme, links out of a site.
//!
//! Chromium offers the protocol in memory; no port is opened.

mod actions;
mod appearance;
mod capture;
mod departures;
mod documents;
mod files;
mod finding;
mod folder;
mod inspection;
mod media;
mod mosaic;
mod names;
mod pointing;
mod protocol;
mod scripts;
mod scrolls;
mod session;
mod signal;
mod theatre;
mod worlds;

pub(crate) use files::{Field, INTERCEPTED};
pub(crate) use inspection::{FRONT_END, FRONT_END_ORIGIN};
pub(crate) use names::Names;
pub(crate) use protocol::Command;
pub(crate) use session::{DevTools, Slot};
pub(crate) use worlds::{Session, Worlds};

pub(crate) use scripts::tweaks as tweaks_script;
