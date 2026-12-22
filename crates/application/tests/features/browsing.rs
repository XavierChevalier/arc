//! What happens inside a page, and what the browser remembers of it.

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod commands;
mod covering;
mod facts;
mod history;
mod links;
mod zoom;

use solstice_application::ports::engine::EngineRequest;
use solstice_testkit::browser::Browser;

const PAGE: &str = "https://example.com/";

/// What the engine was asked since the last call.
fn engine_requests(browser: &mut Browser) -> Vec<EngineRequest> {
    browser.take_engine_requests()
}
