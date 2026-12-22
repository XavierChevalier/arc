//! Chromium, through CEF, behind the [`WebEngine`] port.
//!
//! Pages are painted off screen and handed over as pictures. Nothing of CEF is visible from
//! outside of this crate.
//!
//! [`WebEngine`]: solstice_application::ports::engine::WebEngine

#![expect(
    clippy::transmute_ptr_to_ptr,
    reason = "written by the `wrap_*!` macros of the `cef` crate"
)]

mod access;
mod devtools;
mod engine;
mod filter;
mod handlers;
mod locks;
mod mapping;
mod outbox;
mod page;
mod process;
mod questions;
mod strings;
mod tasks;

pub use access::{PageDescription, Telling};
pub use engine::CefEngine;
pub use engine::options::{Display, EngineOptions, Graphics, Sandbox, Wake};
pub use filter::{
    AdblockFilter, Cosmetics, FilterCacheError, FilterRequest, Judgement, RequestFilter,
    ResourceKind,
};
#[cfg(target_os = "macos")]
pub use process::prepare_application;
pub use process::{StartError, chromium_version, run_subprocess_if_needed};
