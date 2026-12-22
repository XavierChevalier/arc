//! macOS: what the frameworks of the system offer, called from Rust.
//!
//! Kept as thin as possible: these files are checked on macOS only. Except where noted, use them
//! from the main thread.
#![allow(
    unsafe_code,
    reason = "Objective-C methods are declared and called without the compiler checking them"
)]

mod application;
mod desktop;
mod menu_bar;
mod notifications;
mod preferences;
mod window;

pub use application::AddressReceiver;
pub use desktop::SystemDesktop;
pub use menu_bar::SystemMenuBar;
pub use notifications::SystemNotifier;
pub use preferences::PreferencesWatcher;
pub(crate) use window::place_traffic_lights;
