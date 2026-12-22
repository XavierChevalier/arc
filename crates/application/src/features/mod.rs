//! One module per feature. Each owns its commands and its slice of the state, and exposes
//! functions that take a [`Context`](crate::core::Context).

#![allow(
    clippy::needless_pass_by_value,
    reason = "handlers consume the command or the fact they are about"
)]

pub mod actions;
pub mod boards;
pub mod browsing;
pub mod capture;
pub mod command_bar;
mod documents;
pub mod downloads;
pub mod find;
pub mod folders;
pub mod import;
pub mod library;
pub mod media;
pub mod notes;
pub mod passwords;
pub mod permissions;
pub mod preview;
pub mod prompts;
pub mod routing;
pub mod settings;
pub mod sidebar;
pub mod spaces;
pub mod splits;
pub mod switcher;
pub mod tabs;
pub mod toasts;
pub mod tweaks;
pub mod windows;
