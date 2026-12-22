//! Settings that make sense, whatever was asked.

use crate::state::State;
use solstice_domain::settings::Settings;
use solstice_domain::web_address::host_of;
use std::collections::BTreeSet;

/// Less, and going back to a tab would nearly always reload it.
const SHORTEST_REST: u32 = 5;
const LONGEST_REST: u32 = 24 * 60;

pub(super) fn in_range(mut wanted: Settings, state: &State) -> Settings {
    if wanted.search_engines.is_empty() {
        // Without an engine, words typed in the command bar would lead nowhere.
        let last = state.settings.default_engine().cloned();
        wanted.search_engines.extend(last);
    }
    if let Some(engine) = wanted.default_engine().map(|engine| engine.id.clone()) {
        wanted.default_search_engine = engine;
    }
    if wanted.discard_after_minutes > 0 {
        wanted.discard_after_minutes = wanted
            .discard_after_minutes
            .clamp(SHORTEST_REST, LONGEST_REST);
    }
    let sites: BTreeSet<String> = wanted
        .tracker_exceptions
        .iter()
        .filter_map(|text| site(text))
        .collect();
    wanted.tracker_exceptions = sites.into_iter().collect();
    wanted.download_directory = wanted
        .download_directory
        .filter(|chosen| chosen.is_absolute() && *chosen != state.environment.downloads);
    wanted.default_profile = wanted
        .default_profile
        .filter(|profile| state.workspace.profile(*profile).is_some());
    wanted
}

/// The host in what the user typed: a name, or a whole address.
fn site(text: &str) -> Option<String> {
    let text = text.trim();
    let address = if text.contains("://") {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    host_of(&address)
}
