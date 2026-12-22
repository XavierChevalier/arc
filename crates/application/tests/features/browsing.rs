//! What happens inside a page, and what the browser remembers of it.

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod commands;
mod facts;
mod history;
mod links;

use solstice_application::Effect;
use solstice_application::ports::engine::EngineRequest;
use solstice_testkit::browser::Browser;

const PAGE: &str = "https://example.com/";

/// What the engine was asked since the last call.
fn engine_requests(browser: &mut Browser) -> Vec<EngineRequest> {
    let effects = browser.take_effects().into_iter();
    effects
        .filter_map(|effect| match effect {
            Effect::Engine(request) => Some(request),
            _ => None,
        })
        .collect()
}
