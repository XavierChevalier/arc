//! How long the core takes to answer, in a browser with many tabs. Nothing is checked: run it
//! before and after a change.
//!
//! ```sh
//! cargo run -p solstice-application --example timing --release -- 1000
//! ```

#![allow(
    clippy::unwrap_used,
    clippy::print_stdout,
    reason = "a tool for developers"
)]

use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::switcher::SwitcherCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::EngineEvent;

use solstice_domain::ids::TabId;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::page::Disposition;
use solstice_domain::time::{DAY, MINUTE};
use solstice_testkit::browser::Browser;
use std::time::{Duration, Instant};

/// Enough to forget the first ones, which warm the caches up.
const TIMES: u32 = 30;

fn main() {
    let count = std::env::args().nth(1).and_then(|it| it.parse().ok());
    let count: usize = count.unwrap_or(1_000);
    for loaded in [0, count] {
        let mut browser = filled(count, loaded);
        println!("{count} tabs, {loaded} loaded");
        for (name, act) in EVENTS {
            println!("{:>10.3} ms  {name}", millis(measure(&mut browser, *act)));
        }
        for (name, act) in LABOURS {
            let start = Instant::now();
            act(&mut browser, 0);
            println!("{:>10.3} ms  {name}", millis(start.elapsed()));
        }
    }
}

type Act = fn(&mut Browser, u32);

const EVENTS: &[(&str, Act)] = &[
    ("a link is hovered", |browser, turn| {
        let tab = browser.active_tab().unwrap();
        let url = Some(format!("https://example.com/{turn}"));
        browser.report(EngineEvent::LinkHovered { tab, url });
    }),
    ("a page changes its title", |browser, turn| {
        let tab = browser.active_tab().unwrap();
        let title = format!("Title {turn}");
        browser.report(EngineEvent::TitleChanged { tab, title });
    }),
    ("another tab is chosen", |browser, turn| {
        browser.activate(nth(browser, turn));
    }),
    ("a tab is opened", |browser, turn| {
        let url = format!("https://new.example/{turn}");
        let disposition = Disposition::NewTab;
        browser.send(TabCommand::Open { url, disposition });
    }),
    ("a tab is closed", |browser, _| {
        let tab = browser.active_tab().unwrap();
        browser.send(TabCommand::Close(tab.into()));
    }),
    ("a tab is pinned", |browser, turn| {
        browser.send(TabCommand::TogglePin(nth(browser, turn).into()));
    }),
    ("a row is selected", |browser, turn| {
        browser.send(SidebarCommand::ToggleSelected(nth(browser, turn).into()));
    }),
    ("the sidebar hides", |browser, _| {
        browser.send(SidebarCommand::Toggle);
    }),
    ("the switcher opens", |browser, _| {
        browser.send(SwitcherCommand::Next);
        browser.send(SwitcherCommand::Cancel);
    }),
    ("the space changes", |browser, _| {
        browser.send(SpaceCommand::Next);
    }),
    ("a window opens and closes", |browser, _| {
        browser.send(WindowCommand::New);
        browser.send(WindowCommand::Close);
    }),
    ("a word is typed", |browser, turn| {
        browser.send(CommandBarCommand::Open(CommandBarMode::NewTab));
        browser.send(CommandBarCommand::SetText(format!("site{turn}")));
        browser.send(CommandBarCommand::Close);
    }),
    ("time passes", |browser, _| browser.advance(MINUTE)),
];

/// These concern all the tabs at once, and are done one time.
const LABOURS: &[(&str, Act)] = &[
    ("many rows are selected", |browser, _| {
        let space = browser.state().workspace.space(browser.window().space);
        let last = space.unwrap().today.last().copied().unwrap();
        browser.send(SidebarCommand::SelectTo(last));
    }),
    ("they move to another space", |browser, _| {
        let items = browser.window().sidebar.selection.iter().copied();
        let items: Vec<_> = items.collect();
        let space = browser.state().workspace.spaces()[1].id;
        browser.send(TabCommand::MoveToSpace { items, space });
        browser.send(SpaceCommand::Switch(space));
    }),
    ("tabs are sorted", |browser, _| {
        browser.send(TabCommand::SortBySite);
    }),
    ("the day is cleared", |browser, _| {
        browser.send(TabCommand::ClearToday);
    }),
    ("that is undone", |browser, _| {
        let archive = browser.state().workspace.archive().iter();
        let tabs = archive.map(|entry| entry.tab.id).collect();
        browser.send(TabCommand::UndoClose(tabs));
    }),
    ("everything expires", |browser, _| browser.advance(30 * DAY)),
];

fn nth(browser: &Browser, turn: u32) -> TabId {
    let turn = usize::try_from(turn).unwrap();
    let mut tabs = browser.state().workspace.tabs();
    tabs.nth(turn * 7 + 1).unwrap().id
}

fn measure(browser: &mut Browser, act: Act) -> Duration {
    let mut times: Vec<_> = (0..TIMES)
        .map(|turn| {
            let start = Instant::now();
            act(browser, turn);
            let time = start.elapsed();
            browser.take_effects();
            time
        })
        .collect();
    times.sort_unstable();
    times[times.len() / 2]
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1_000.0
}

/// Two spaces that share the tabs, some of them alive.
fn filled(count: usize, loaded: usize) -> Browser {
    let mut browser = Browser::new();
    for half in 0..2 {
        for index in 0..count / 2 {
            let url = format!("https://site{index}.example/{half}");
            let disposition = Disposition::BackgroundTab;
            browser.send(TabCommand::Open { url, disposition });
        }
        if half == 0 {
            browser.send(SpaceCommand::StartCreating);
            browser.send(SpaceCommand::SaveDraft);
        }
    }
    let first = nth(&browser, 0);
    browser.activate(first);
    browser.arrange(|state| {
        let idle: Vec<_> = state.pages.keys().copied().skip(loaded.max(1)).collect();
        for tab in idle {
            state.pages.remove(&tab);
        }
    });
    browser.take_effects();
    browser
}
