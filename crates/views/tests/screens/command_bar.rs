//! The command bar.

#![expect(
    clippy::expect_used,
    reason = "a test that goes wrong should stop at once"
)]

mod keyboard;
mod pictures;
mod pointer;
mod shown;

use crate::support::Screen;
use solstice_application::effect::{HistoryRequest, SystemRequest};
use solstice_application::event::StorageEvent;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::ports::system::{Fetched, SystemEvent};
use solstice_application::{Command, Effect};
use solstice_domain::ids::{ProfileId, TabId};
use solstice_domain::library::HistoryEntry;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::page::Disposition;
use solstice_testkit::browser::{Browser, START};
use solstice_ui::prelude::Role;
use solstice_ui::testing::{Query, role};

/// Three tabs with a title; the last one is active.
fn browser() -> Browser {
    let mut browser = Browser::new();
    open(
        &mut browser,
        "https://www.rust-lang.org/learn",
        "Learn Rust",
    );
    open(
        &mut browser,
        "https://en.wikipedia.org/wiki/Solstice",
        "Solstice",
    );
    open(&mut browser, "https://news.example/", "News");
    browser
}

fn open(browser: &mut Browser, url: &str, title: &str) -> TabId {
    let tab = browser.open(url);
    browser.advance(1_000);
    browser.arrange(|state| {
        let renamed = state.workspace.set_title(tab, title);
        renamed.expect("the tab exists");
    });
    tab
}

fn bar(mode: CommandBarMode) -> Browser {
    let mut browser = browser();
    browser.send(CommandBarCommand::Open(mode));
    browser
}

/// The bar once this is typed, with what the history and the search engine answered.
fn typed(mut browser: Browser, text: &str) -> Browser {
    browser.send(CommandBarCommand::SetText(text.to_owned()));
    answer(&mut browser);
    browser
}

fn answer(browser: &mut Browser) {
    for effect in browser.take_effects() {
        match effect {
            Effect::History(HistoryRequest::Suggest { ask, .. }) => {
                let entries = vec![
                    visit("https://solar.example/", "Solar times and tables", 40),
                    visit("https://photos.example/solstice", "Solstice at the lake", 3),
                ];
                browser.storage(StorageEvent::HistorySuggested { ask, entries });
            }
            Effect::System(SystemRequest::Fetch { ask, .. }) => {
                let answer = r#"["sol", ["solstice 2026", "solar panels", "solfege"]]"#;
                let fetched = Fetched {
                    url: String::new(),
                    mime_type: "application/json".to_owned(),
                    bytes: answer.into(),
                };
                let result = Ok(fetched);
                browser.system(SystemEvent::Fetched { ask, result });
            }
            _ => {}
        }
    }
}

fn visit(url: &str, title: &str, visit_count: u32) -> HistoryEntry {
    HistoryEntry {
        id: i64::from(visit_count),
        url: url.to_owned(),
        title: title.to_owned(),
        favicon: None,
        profile: ProfileId(1),
        visited_at: START,
        visit_count,
    }
}

fn field() -> Query {
    role(Role::TextInput)
}

fn option(title: &str) -> Query {
    role(Role::ListBoxOption).named(title)
}

fn submit(index: Option<usize>, disposition: Disposition) -> Command {
    CommandBarCommand::Submit { index, disposition }.into()
}

/// The title of the highlighted row.
fn highlighted(screen: &Screen) -> Option<String> {
    let rows = screen.find_all(role(Role::ListBoxOption));
    let row = rows.into_iter().find(|row| row.selected)?;
    Some(row.name)
}
