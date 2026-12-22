//! The rules of the browser, free of any I/O.
//!
//! Nothing here reads a clock, draws randomness, touches a file or knows about Chromium: time and
//! identifiers are always passed in. That makes every rule testable as a plain function.

pub mod canvas;
pub mod credentials;
pub mod feeds;
pub mod geometry;
pub mod ids;
pub mod importing;
pub mod layout;
pub mod library;
mod markup;
pub mod omnibox;
pub mod page;
pub mod permissions;
pub mod routing;
pub mod settings;
pub mod shortcuts;
pub mod theme;
pub mod time;
pub mod titles;
pub mod tweaks;
pub mod web_address;
pub mod workspace;
