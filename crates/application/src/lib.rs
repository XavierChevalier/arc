//! The browser as a state machine.
//!
//! [`Core`](core::Core) receives events (a command from the user, a fact reported by Chromium, a
//! tick) and answers with effects to perform. It never performs them: the runtime does, through
//! the traits in [`ports`]. The whole behaviour of the browser can thus be tested by feeding
//! events and looking at the resulting state and effects, with no engine and no window.

#![allow(dead_code, unused_imports)] // Until every feature is written.

mod asks;
pub mod command;
pub mod core;
pub mod effect;
pub mod event;
pub mod features;
pub mod internal_page;
pub mod ports;
mod reply;
pub mod state;
pub mod tracked;

pub use command::Command;
pub use core::{Boot, Core, Documents};
pub use effect::Effect;
pub use event::Event;
pub use ports::system::AskId;
pub use state::State;
