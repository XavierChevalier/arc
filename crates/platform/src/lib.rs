//! Operating system adapters: windows, clipboard, dialogs, network fetches.
//!
//! Adapters answer through a [`Reporter`]: a channel read by the main loop, and a function that
//! wakes it up.

mod accessibility;
mod addresses;
mod clipboard;
mod dialogs;
mod fetch;
mod folders;
mod input;
mod installed_browsers;
mod invitation;
#[cfg(target_os = "linux")]
mod linux;
mod local_time;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", test))]
mod menu_keys;
mod preferences;
mod reporter;
mod single_instance;
mod termination;
mod window;

pub use accessibility::{AccessibilityBridge, AccessibilityRequest};
pub use addresses::command_line_addresses;
pub use clipboard::SystemClipboard;
pub use dialogs::SystemDialogs;
pub use fetch::WebFetcher;
pub use folders::UserFolders;
pub use input::{
    ClickCounter, InputTranslator, page_button, page_cursor, page_key, page_modifiers,
    shortcut_press, swipes_turn_pages,
};
pub use installed_browsers::installed_browsers;
pub use invitation::{Invitation, invitation_of_the_launch};
#[cfg(target_os = "linux")]
pub use linux::{
    DroppedFiles, PreferencesWatcher, SystemDesktop, SystemNotifier, SystemPrinter, WaylandGuest,
    has_x11, show_alert,
};
pub use local_time::utc_offset_minutes;
#[cfg(target_os = "macos")]
pub use macos::{
    AddressReceiver, PreferencesWatcher, SystemDesktop, SystemMenuBar, SystemNotifier,
    SystemPrinter, show_alert,
};
pub use reporter::Reporter;
pub use single_instance::{InstanceListener, hand_over};
pub use termination::TerminationWatcher;
pub use window::{PlacementTracker, WindowControls, WindowEdge, WindowOptions, create_window};

/// Name of the desktop entry, of the class of the windows and of the icon.
#[cfg(target_os = "linux")]
const APPLICATION_NAME: &str = "solstice";
