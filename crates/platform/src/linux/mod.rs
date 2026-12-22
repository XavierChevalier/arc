//! Linux: freedesktop.org conventions, over D-Bus and with the `xdg` tools.

mod alert;
mod bus;
mod desktop;
mod desktop_entry;
mod locale;
mod notifications;
pub(crate) mod page_clipboard;
mod pipes;
mod preferences;
mod printing;
mod programs;
mod proxies;
mod wayland;

pub use alert::show_alert;
pub use desktop::SystemDesktop;
pub use notifications::SystemNotifier;
pub use preferences::PreferencesWatcher;
pub use printing::SystemPrinter;
pub(crate) use proxies::DesktopProxies;
pub use wayland::{DroppedFiles, WaylandGuest};

/// Whether a display server of X11 answers. Wayland sessions usually start one when asked.
pub fn has_x11() -> bool {
    x11rb::connect(None)
        .inspect_err(|error| tracing::debug!(%error, "no display of X11"))
        .is_ok()
}
