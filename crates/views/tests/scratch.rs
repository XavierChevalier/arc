//! NOT FOR COMMIT: draws situations to look at.
#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    dead_code,
    unused_imports
)]
#[path = "screens/support.rs"]
mod support;

use solstice_application::effect::*;
use solstice_application::event::StorageEvent;
use solstice_application::features::command_bar::*;
use solstice_application::features::settings::*;
use solstice_application::features::windows::WindowCommand;
use solstice_application::internal_page::*;
use solstice_application::ports::system::*;
use solstice_application::{Effect, State};
use solstice_domain::ids::*;
use solstice_domain::library::HistoryEntry;
use solstice_domain::omnibox::*;
use solstice_domain::page::Disposition;
use solstice_domain::settings::*;
use solstice_domain::theme::*;
use solstice_domain::workspace::*;
use solstice_testkit::browser::{Browser, START};
use support::*;

const OUT: &str = "/tmp/claude-0/s/204572816370/scratchpad/command-settings/pictures";

fn save(name: &str, browser: Browser, scale: f32) {
    std::fs::create_dir_all(OUT).unwrap();
    picture(browser, scale)
        .save(format!("{OUT}/{name}.png"))
        .unwrap();
}

fn wanted(name: &str) -> bool {
    std::env::var("LOOK").map_or(true, |w| w.split(',').any(|w| name.contains(w)))
}

fn tab(b: &mut Browser, url: &str, title: &str) -> TabId {
    let tab = b.open(url);
    b.advance(1000);
    b.arrange(|s| s.workspace.set_title(tab, title).unwrap());
    tab
}

fn set(b: &mut Browser, f: impl FnOnce(&mut Settings)) {
    let mut s = (*b.state().settings).clone();
    f(&mut s);
    b.send(SettingsCommand::Replace(Box::new(s)));
}

fn world() -> Browser {
    let mut b = Browser::new();
    let _p = b.state().workspace.profiles()[0].id;
    tab(
        &mut b,
        "https://www.rust-lang.org/learn",
        "Learn Rust - Rust Programming Language",
    );
    tab(
        &mut b,
        "https://en.wikipedia.org/wiki/Solstice",
        "Solstice - Wikipedia",
    );
    tab(
        &mut b,
        "https://docs.example.com/a/very/long/path/that/goes/on?and=on&with=parameters&that=never&seem=to&end=really",
        "The surprisingly complete and unabridged reference manual of everything that can be known about sundials, volume two",
    );
    tab(&mut b, "https://news.example/", "News");
    b
}

fn entry(id: i64, url: &str, title: &str, count: u32) -> HistoryEntry {
    HistoryEntry {
        id,
        url: url.into(),
        title: title.into(),
        favicon: None,
        profile: ProfileId(1),
        visited_at: START,
        visit_count: count,
    }
}

fn typed(b: &mut Browser, text: &str) {
    b.take_effects();
    b.send(CommandBarCommand::SetText(text.into()));
    let mut asks = (None, None);
    for e in b.take_effects() {
        match e {
            Effect::History(HistoryRequest::Suggest { ask, .. }) => asks.0 = Some(ask),
            Effect::System(SystemRequest::Fetch { ask, .. }) => asks.1 = Some(ask),
            _ => {}
        }
    }
    let entries = vec![
        entry(1, "https://solar.example/", "Solar times and tables", 40),
        entry(
            2,
            "https://solar.example/eclipse/2026",
            "Eclipse of August 2026 — where to stand",
            4,
        ),
        entry(
            3,
            "https://photos.example/album/solstice",
            "Solstice morning at the lake",
            3,
        ),
    ];
    if let Some(ask) = asks.0 {
        b.storage(StorageEvent::HistorySuggested { ask, entries });
    }
    if let Some(ask) = asks.1 {
        b.system(SystemEvent::Fetched {
            ask,
            result: Ok(Fetched {
                url: "x".into(),
                mime_type: "a".into(),
                bytes: br#"["sol", ["solstice 2026", "solar panels", "solfege"]]"#.to_vec(),
            }),
        });
    }
}

#[test]
fn bar() {
    for (dark, french) in [(false, false), (true, true)] {
        let suffix = if dark { "-dark-fr" } else { "" };
        let base = |b: &mut Browser| {
            set(b, |s| {
                if dark {
                    s.appearance = Appearance::Dark;
                }
                if french {
                    s.language = LanguagePreference::French;
                }
            })
        };
        for (name, mode, text) in [
            ("bar-empty", CommandBarMode::NewTab, None),
            ("bar-sol", CommandBarMode::NewTab, Some("sol")),
            ("bar-ref", CommandBarMode::NewTab, Some("ref")),
            ("bar-w", CommandBarMode::NewTab, Some("w")),
            ("bar-calc", CommandBarMode::NewTab, Some("12*7.5")),
            ("bar-edit", CommandBarMode::EditAddress, None),
            ("bar-split", CommandBarMode::AddSplit, None),
            ("bar-actions", CommandBarMode::Actions, None),
            ("bar-noaction", CommandBarMode::Actions, Some("zzzzq")),
        ] {
            let name = format!("{name}{suffix}");
            if !wanted(&name) {
                continue;
            }
            let mut b = world();
            base(&mut b);
            b.send(CommandBarCommand::Open(mode));
            if let Some(text) = text {
                typed(&mut b, text);
            }
            if name.contains("bar-w") {
                b.send(CommandBarCommand::PickEngine);
                b.send(CommandBarCommand::SetText("sunrise".into()));
            }
            save(&name, b, 1.0);
        }
    }
}
