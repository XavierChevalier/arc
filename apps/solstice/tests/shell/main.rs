//! The loop, without a screen: a scripted engine in place of Chromium, a desk in place of the
//! system, and a clock that only moves when told to.

#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod areas;
mod assistance;
mod data;
mod drawing;
mod input;
mod keyboard;
mod support;
