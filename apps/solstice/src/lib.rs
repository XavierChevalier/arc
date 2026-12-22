//! The program itself: it runs the state machine of `solstice-application` in the real world.
//!
//! [`Shell`] is the loop. It gives events to the core and performs the effects that come back,
//! lets Chromium work, routes input, and draws windows when something changed. It reaches windows,
//! clocks and system services through a [`Host`]: the desktop one for users, and
//! [`headless::HeadlessHost`] for tests, where the very same loop runs without a screen.
//!
//! What is slow happens elsewhere: `workers` owns the threads of history, passwords and files,
//! `pictures` decodes images, `filters` compiles the lists of trackers. They answer with messages
//! that wake the loop up.

mod desktop;
mod filters;
pub mod headless;
mod host;
pub mod launch;
mod pictures;
mod shell;
mod workers;

pub use host::{Engine, Host, HostError, Painted, Printer, System, WindowInput};
pub use shell::{Outfit, Shell};
