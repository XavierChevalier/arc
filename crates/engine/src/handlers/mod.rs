//! Chromium's callbacks, one module per concern. They translate, and leave decisions to others.

mod access;
mod client;
mod content;
mod dialogs;
mod display;
pub(crate) mod download;
mod find;
#[cfg(target_os = "macos")]
mod keyboard;
mod life_span;
mod load;
mod menu;
mod navigation;
pub(crate) mod network;
mod permission;
pub(crate) mod view;
mod wish;

pub(crate) use client::PageClient;
