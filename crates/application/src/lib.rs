//! The browser as a state machine.
//!
//! [`core::Core`] receives events (a command from the user, a fact reported by Chromium, a tick)
//! and answers with effects to perform. It never performs them: the runtime does, through the
//! traits in [`ports`]. The whole behaviour of the browser can thus be tested by feeding events
//! and looking at the resulting state and effects, with no engine and no window.

pub mod ports;
