//! Everything the bar may propose, taken from the state.

use super::CommandBar;
use crate::features::actions;
use crate::ports::vocabulary::Vocabulary;
use crate::state::{State, Window};
use solstice_domain::ids::{SpaceId, TabId};
use solstice_domain::omnibox::{
    self, ActionCandidate, ArchivedCandidate, Candidates, CommandBarMode, OmniboxRequest,
    RemoteQuery, SpaceCandidate, Suggestion, TabCandidate,
};
use solstice_domain::shortcuts::{ActionDefinition, catalogue};
use solstice_domain::time::Timestamp;
use solstice_domain::titles::tidy_title;
use solstice_domain::workspace::{Tab, Workspace};
use std::borrow::Cow;

/// Rows that can be read at a glance.
const ROWS: usize = 8;

/// The list of actions is there to be explored: it scrolls.
const ALL: usize = 200;

pub(super) fn limit(bar: &CommandBar) -> usize {
    if bar.mode == CommandBarMode::Actions && bar.text.trim().is_empty() {
        ALL
    } else {
        ROWS
    }
}

fn request<'a>(state: &'a State, bar: &'a CommandBar) -> OmniboxRequest<'a> {
    OmniboxRequest {
        text: &bar.text,
        mode: bar.mode,
        engine: bar.engine.as_deref(),
        complete_inline: bar.complete_inline,
        https_first: state.settings.https_first,
        home: state
            .environment
            .home
            .as_deref()
            .and_then(|home| home.to_str()),
        limit: limit(bar),
    }
}

/// What may be asked to a search engine about the text, if anything.
pub(super) fn remote_query<'a>(state: &'a State, bar: &CommandBar) -> Option<RemoteQuery<'a>> {
    let engines = Candidates {
        engines: &state.settings.search_engines,
        default_engine: &state.settings.default_search_engine,
        ..Candidates::default()
    };
    omnibox::remote_query(&request(state, bar), &engines)
}

pub(super) fn suggestions(
    state: &State,
    words: &dyn Vocabulary,
    window: &Window,
    bar: &CommandBar,
    now: Timestamp,
) -> Vec<Suggestion> {
    let workspace = state.workspace_of(window);
    let open = open_tabs(state, window, bar);
    let tabs: Vec<_> = open.iter().map(OpenTab::candidate).collect();
    let possible = possible_actions(state, words, window);
    let actions: Vec<_> = possible.iter().map(PossibleAction::candidate).collect();
    let candidates = Candidates {
        tabs: &tabs,
        spaces: &other_spaces(workspace, window.space),
        archived: &archived_tabs(workspace),
        history: &bar.history,
        actions: &actions,
        engines: &state.settings.search_engines,
        default_engine: &state.settings.default_search_engine,
        remote: &bar.remote,
        now,
    };
    omnibox::suggest(&request(state, bar), &candidates)
}

struct OpenTab<'a> {
    tab: &'a Tab,
    space: Option<SpaceId>,
    title: Cow<'a, str>,
}

impl OpenTab<'_> {
    fn candidate(&self) -> TabCandidate<'_> {
        TabCandidate {
            tab: self.tab.id,
            space: self.space,
            title: &self.title,
            url: &self.tab.url,
            favicon: self.tab.favicon.as_deref(),
            last_active_at: self.tab.last_active_at,
        }
    }
}

/// The tabs to go to: not the one on screen, nor those it is already split with when another is
/// to be added.
fn open_tabs<'a>(state: &'a State, window: &Window, bar: &CommandBar) -> Vec<OpenTab<'a>> {
    let on_screen: Vec<TabId> = if bar.mode == CommandBarMode::AddSplit {
        state.active_panes(window)
    } else {
        state.active_tab(window).into_iter().collect()
    };
    let workspace = state.workspace_of(window);
    let locations = workspace.locations();
    let others = workspace.tabs().filter(|tab| !on_screen.contains(&tab.id));
    others
        .map(|tab| OpenTab {
            tab,
            space: locations.get(&tab.id).and_then(|place| place.space),
            title: sidebar_title(tab, state.settings.tidy_tab_titles),
        })
        .collect()
}

/// The title as the sidebar writes it, so that the eye finds the same words in both places.
fn sidebar_title(tab: &Tab, is_tidy: bool) -> Cow<'_, str> {
    if is_tidy && tab.custom_title.is_none() && !tab.title.trim().is_empty() {
        tidy_title(&tab.title, &tab.url).into()
    } else {
        tab.display_title().into()
    }
}

fn other_spaces(workspace: &Workspace, on_screen: SpaceId) -> Vec<SpaceCandidate<'_>> {
    let others = workspace.spaces().iter().filter(|it| it.id != on_screen);
    others
        .map(|space| SpaceCandidate {
            space: space.id,
            name: &space.name,
            icon: &space.icon,
        })
        .collect()
}

fn archived_tabs(workspace: &Workspace) -> Vec<ArchivedCandidate<'_>> {
    let archive = workspace.archive().iter();
    archive
        .map(|entry| ArchivedCandidate {
            tab: entry.tab.id,
            title: entry.tab.display_title(),
            url: &entry.tab.url,
            favicon: entry.tab.favicon.as_deref(),
            archived_at: entry.archived_at,
        })
        .collect()
}

struct PossibleAction {
    definition: &'static ActionDefinition,
    label: String,
    shortcut: String,
}

impl PossibleAction {
    fn candidate(&self) -> ActionCandidate<'_> {
        ActionCandidate {
            id: self.definition.id,
            label: &self.label,
            keywords: self.definition.keywords,
            shortcut: &self.shortcut,
        }
    }
}

fn possible_actions(state: &State, words: &dyn Vocabulary, window: &Window) -> Vec<PossibleAction> {
    let possible = catalogue()
        .filter(|action| action.listed && actions::is_available(state, window, action.id));
    possible
        .map(|definition| {
            let shortcut = state.keymap.shortcuts_of(definition.id).first();
            PossibleAction {
                definition,
                label: words.action(state.language(), definition.label_key, definition.number),
                shortcut: shortcut
                    .map(|keys| words.keys(state.language(), *keys, state.environment.platform))
                    .unwrap_or_default(),
            }
        })
        .collect()
}
