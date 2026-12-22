//! Linux: freedesktop.org conventions, over D-Bus and with the `xdg` tools.

mod alert;
mod bus;
mod desktop;
mod desktop_entry;
mod locale;
mod notifications;
mod preferences;
mod printing;
mod programs;
mod proxies;

pub use alert::show_alert;
pub use desktop::SystemDesktop;
pub use notifications::SystemNotifier;
pub use preferences::PreferencesWatcher;
pub use printing::SystemPrinter;
pub(crate) use proxies::DesktopProxies;
