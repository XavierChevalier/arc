//! The command bar: what it proposes, what it asks outside, and what Enter does.

#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod asking;
mod choosing;
mod opening;
mod steadiness;

use solstice_application::effect::{Effect, HistoryRequest, SystemRequest};
use solstice_application::event::StorageEvent;
use solstice_application::features::command_bar::{CommandBar, CommandBarCommand};
use solstice_application::ports::system::{FetchPurpose, Fetched, SystemEvent};
use solstice_application::{AskId, Command};
use solstice_domain::ids::{ProfileId, TabId};
use solstice_domain::library::HistoryEntry;
use solstice_domain::omnibox::{CommandBarMode, SuggestionTarget};
use solstice_domain::page::Disposition;
use solstice_testkit::browser::{Browser, START};

fn open_bar(browser: &mut Browser, mode: CommandBarMode) {
    browser.send(CommandBarCommand::Open(mode));
}

/// A new browser with the bar open to open a tab.
fn ready() -> Browser {
    let mut browser = Browser::new();
    open_bar(&mut browser, CommandBarMode::NewTab);
    browser
}

/// Opens a page that already told its title.
fn open_named(browser: &mut Browser, url: &str, title: &str) -> TabId {
    let tab = browser.open(url);
    browser.arrange(|state| {
        state
            .workspace
            .set_title(tab, title)
            .expect("the tab is open");
    });
    tab
}

fn bar(browser: &Browser) -> &CommandBar {
    browser.window().command_bar().expect("the bar is open")
}

fn is_open(browser: &Browser) -> bool {
    browser.window().command_bar().is_some()
}

fn type_text(browser: &mut Browser, text: &str) {
    browser.send(CommandBarCommand::SetText(text.into()));
}

fn submit(browser: &mut Browser, disposition: Disposition) {
    browser.send(CommandBarCommand::Submit {
        index: None,
        disposition,
    });
}

/// Chooses the first row that `wanted` accepts, as a click would.
fn choose(
    browser: &mut Browser,
    disposition: Disposition,
    wanted: impl Fn(&SuggestionTarget) -> bool,
) {
    let index = position(browser, wanted).expect("the row is proposed");
    browser.send(CommandBarCommand::Submit {
        index: Some(index),
        disposition,
    });
}

fn position(browser: &Browser, wanted: impl Fn(&SuggestionTarget) -> bool) -> Option<usize> {
    let rows = &bar(browser).suggestions;
    rows.iter().position(|row| wanted(&row.target))
}

fn titles(browser: &Browser) -> Vec<&str> {
    let rows = bar(browser).suggestions.iter();
    rows.map(|row| row.title.as_str()).collect()
}

/// A page visited often enough to be completed.
fn visited(id: i64, url: &str, title: &str) -> HistoryEntry {
    HistoryEntry {
        id,
        url: url.into(),
        title: title.into(),
        favicon: None,
        profile: ProfileId(1),
        visited_at: START,
        visit_count: 20,
    }
}

/// The questions to the history since the last look: the text, and the id to answer with.
fn history_questions(browser: &mut Browser) -> Vec<(String, AskId)> {
    let effects = browser.take_effects().into_iter();
    effects
        .filter_map(|effect| match effect {
            Effect::History(HistoryRequest::Suggest { ask, text, .. }) => Some((text, ask)),
            _ => None,
        })
        .collect()
}

fn answer_history(browser: &mut Browser, ask: AskId, entries: &[HistoryEntry]) {
    browser.storage(StorageEvent::HistorySuggested {
        ask,
        entries: entries.to_vec(),
    });
}

/// Types a text and has the history answer at once.
fn type_with_history(browser: &mut Browser, text: &str, entries: &[HistoryEntry]) {
    browser.take_effects();
    type_text(browser, text);
    let (_, ask) = history_questions(browser)
        .pop()
        .expect("the history is asked");
    answer_history(browser, ask, entries);
}

/// The addresses fetched and the requests cancelled since the last look.
fn network(browser: &mut Browser) -> (Vec<(String, AskId)>, Vec<AskId>) {
    let (mut fetched, mut cancelled) = (Vec::new(), Vec::new());
    for request in browser.take_system_requests() {
        match request {
            SystemRequest::Fetch { ask, request } => {
                assert_eq!(request.purpose, FetchPurpose::SearchSuggestions);
                fetched.push((request.url, ask));
            }
            SystemRequest::CancelFetch(ask) => cancelled.push(ask),
            _ => {}
        }
    }
    (fetched, cancelled)
}

fn answer_search(browser: &mut Browser, ask: AskId, json: &str) {
    browser.system(SystemEvent::Fetched {
        ask,
        result: Ok(Fetched {
            url: "https://duckduckgo.com/ac/".into(),
            mime_type: "application/json".into(),
            bytes: json.as_bytes().to_vec(),
        }),
    });
}

fn is_tab(target: &SuggestionTarget) -> bool {
    matches!(target, SuggestionTarget::Tab { .. })
}

fn command(command: CommandBarCommand) -> Command {
    Command::CommandBar(command)
}
