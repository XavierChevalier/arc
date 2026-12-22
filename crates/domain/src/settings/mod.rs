//! User preferences.

mod search;

pub use search::{EngineDraft, EngineError, SuggestionsError, TemplateError, parse_suggestions};

use crate::ids::ProfileId;
use crate::theme::Appearance;
use crate::workspace::ArchiveAfter;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchEngine {
    pub id: String,
    pub name: String,
    /// Typing the keyword then Tab searches this engine from the command bar.
    pub keyword: String,
    /// `%s` stands for the encoded query.
    pub search_url: String,
    /// Endpoint speaking the `OpenSearch` suggestion format.
    pub suggest_url: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExternalLinkTarget {
    #[default]
    MiniWindow,
    ActiveSpace,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LanguagePreference {
    #[default]
    System,
    English,
    French,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SidebarSide {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each switch is an independent preference"
)]
pub struct Settings {
    pub language: LanguagePreference,
    pub appearance: Appearance,
    pub sidebar_side: SidebarSide,
    pub reduce_motion: bool,
    /// Show the full address in a bar above the page.
    pub show_toolbar: bool,
    pub search_engines: Vec<SearchEngine>,
    pub default_search_engine: String,
    pub search_suggestions: bool,
    pub default_archive_after: ArchiveAfter,
    pub external_links: ExternalLinkTarget,
    /// Links leaving the site of a pinned tab open in a preview instead of replacing it.
    pub preview_from_pinned: bool,
    /// Keep a playing video visible in a corner when its tab goes to the background.
    pub auto_mini_player: bool,
    pub block_trackers: bool,
    /// Hosts where the user turned tracker blocking off.
    pub tracker_exceptions: Vec<String>,
    pub block_third_party_cookies: bool,
    pub https_first: bool,
    pub global_privacy_control: bool,
    pub offer_to_save_passwords: bool,
    pub download_directory: Option<PathBuf>,
    pub ask_where_to_save: bool,
    /// Minutes without use before a background page is unloaded; 0 disables.
    pub discard_after_minutes: u32,
    pub restore_session: bool,
    pub default_profile: Option<ProfileId>,
    /// Action id → shortcut; only the entries the user changed. An empty string unbinds.
    pub shortcut_overrides: BTreeMap<String, String>,
    pub tidy_tab_titles: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: LanguagePreference::default(),
            appearance: Appearance::default(),
            sidebar_side: SidebarSide::default(),
            reduce_motion: false,
            show_toolbar: false,
            search_engines: default_search_engines(),
            default_search_engine: DEFAULT_ENGINE.into(),
            search_suggestions: true,
            default_archive_after: ArchiveAfter::default(),
            external_links: ExternalLinkTarget::default(),
            preview_from_pinned: true,
            auto_mini_player: true,
            block_trackers: true,
            tracker_exceptions: Vec::new(),
            block_third_party_cookies: true,
            https_first: true,
            global_privacy_control: true,
            offer_to_save_passwords: true,
            download_directory: None,
            ask_where_to_save: false,
            discard_after_minutes: 60,
            restore_session: true,
            default_profile: None,
            shortcut_overrides: BTreeMap::new(),
            tidy_tab_titles: true,
        }
    }
}

const DEFAULT_ENGINE: &str = "duckduckgo";

fn default_search_engines() -> Vec<SearchEngine> {
    let engine =
        |id: &str, name: &str, keyword: &str, search: &str, suggest: Option<&str>| SearchEngine {
            id: id.into(),
            name: name.into(),
            keyword: keyword.into(),
            search_url: search.into(),
            suggest_url: suggest.map(Into::into),
        };
    vec![
        engine(
            DEFAULT_ENGINE,
            "DuckDuckGo",
            "ddg",
            "https://duckduckgo.com/?q=%s",
            Some("https://duckduckgo.com/ac/?q=%s&type=list"),
        ),
        engine(
            "google",
            "Google",
            "g",
            "https://www.google.com/search?q=%s",
            Some("https://suggestqueries.google.com/complete/search?client=firefox&q=%s"),
        ),
        engine(
            "bing",
            "Bing",
            "b",
            "https://www.bing.com/search?q=%s",
            Some("https://api.bing.com/osjson.aspx?query=%s"),
        ),
        engine(
            "wikipedia",
            "Wikipedia",
            "w",
            "https://en.wikipedia.org/w/index.php?search=%s",
            None,
        ),
        engine(
            "youtube",
            "YouTube",
            "yt",
            "https://www.youtube.com/results?search_query=%s",
            None,
        ),
        engine(
            "github",
            "GitHub",
            "gh",
            "https://github.com/search?q=%s",
            None,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_engine_is_one_of_the_engines() {
        let settings = Settings::default();
        assert!(
            settings
                .search_engines
                .iter()
                .any(|e| e.id == settings.default_search_engine)
        );
    }

    #[test]
    fn settings_written_by_an_older_version_get_defaults_for_what_is_missing() {
        let settings: Settings = serde_json::from_str(r#"{"show_toolbar": true}"#).unwrap();
        assert_eq!(
            settings,
            Settings {
                show_toolbar: true,
                ..Settings::default()
            }
        );
    }
}
