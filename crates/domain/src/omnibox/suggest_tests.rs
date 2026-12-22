use super::*;
use crate::ids::TabId;
use crate::omnibox::remote_query;
use crate::omnibox::test_world::{World, visit};
use crate::settings::Settings;
use SuggestionTarget::{Action, Archived, Calculation, History, Navigate, Search, Space, Tab};
use proptest::prelude::*;

fn navigate(url: &str) -> SuggestionTarget {
    Navigate { url: url.into() }
}

fn searched(row: &Suggestion) -> Option<(&str, &str)> {
    match &row.target {
        Search { query, engine, .. } => Some((engine, query)),
        _ => None,
    }
}

#[test]
fn enter_searches_words() {
    let rows = World::typical().typed("rust");
    assert_eq!(searched(&rows[0]), Some(("duckduckgo", "rust")));
    assert_eq!(rows[0].subtitle, "DuckDuckGo");
    assert_eq!(rows[0].completion, None);
}

#[test]
fn enter_goes_to_an_address_and_searching_it_stays_possible() {
    let rows = World::typical().typed("example.com/a");
    assert_eq!(rows[0].target, navigate("https://example.com/a"));
    assert_eq!(rows[0].title, "example.com/a");
    assert!(rows[1..].iter().any(|row| searched(row).is_some()));
    let full = "https://example.com/a";
    let rows = World::typical().typed(full);
    assert!(
        !rows
            .iter()
            .any(|row| searched(row) == Some(("duckduckgo", full)))
    );
}

#[test]
fn a_frequent_site_is_completed_and_the_literal_search_comes_next() {
    let rows = World::typical().typed("git");
    assert_eq!(rows[0].target, navigate("https://github.com/"));
    assert_eq!(rows[0].completion.as_deref(), Some("hub.com"));
    assert_eq!(rows[0].subtitle, "Repositories");
    assert_eq!(searched(&rows[1]), Some(("duckduckgo", "git")));
    assert!(rows[1..].iter().all(|row| row.completion.is_none()));
}

#[test]
fn nothing_is_completed_after_a_deletion() {
    let rows = World::typical().suggest(&OmniboxRequest {
        text: "git",
        complete_inline: false,
        ..OmniboxRequest::default()
    });
    assert_eq!(searched(&rows[0]), Some(("duckduckgo", "git")));
}

#[test]
fn every_kind_of_match_is_proposed() {
    let rows = World::typical().typed("rust");
    let has = |wanted: fn(&SuggestionTarget) -> bool| rows.iter().any(|row| wanted(&row.target));
    assert!(has(|target| matches!(target, Tab { tab: TabId(1), .. })));
    assert!(has(|target| matches!(target, Space { .. })));
    assert!(has(|target| matches!(target, Archived { .. })));
    assert!(has(|target| matches!(target, History { .. })));
    assert!(rows.iter().any(|row| row.title == "rust language"));
    assert!(!rows.iter().any(|row| row.title == "Weather in Lyon"));
}

#[test]
fn a_page_already_open_is_proposed_as_a_tab_only() {
    let rows = World::typical().typed("example rust");
    let about: Vec<&SuggestionTarget> = rows
        .iter()
        .filter(|row| row.title == "Rust by Example")
        .map(|row| &row.target)
        .collect();
    assert!(
        matches!(about[..], [Tab { tab: TabId(1), .. }]),
        "{about:?}"
    );
}

#[test]
fn the_matched_letters_are_exposed_in_both_texts() {
    let rows = World::typical().typed("rust lang");
    let row = rows
        .iter()
        .find(|row| row.title == "rust-lang/rust")
        .unwrap();
    assert_eq!(row.subtitle, "github.com/rust-lang/rust");
    assert_eq!(&row.title[row.title_matches[0].clone()], "rust");
    assert_eq!(&row.subtitle[row.subtitle_matches[0].clone()], "rust");
}

#[test]
fn a_page_visited_often_comes_before_one_seen_once() {
    let mut world = World::empty();
    world.history = vec![
        visit("Garden plan", "https://a.example/garden-1", 1, 0),
        visit("Garden plan", "https://a.example/garden-2", 30, 0),
    ];
    let rows = world.typed("garden plan");
    assert_eq!(rows[1].subtitle, "a.example/garden-2");
}

#[test]
fn an_untitled_page_is_named_by_its_address() {
    let mut world = World::empty();
    world.history = vec![visit(" ", "https://www.untitled.example/page", 1, 0)];
    let rows = world.typed("untitled");
    assert_eq!(rows[1].title, "untitled.example/page");
    assert_eq!(rows[1].subtitle, "");
    assert_eq!(&rows[1].title[rows[1].title_matches[0].clone()], "untitled");
}

#[test]
fn a_keyword_sends_the_rest_to_its_engine() {
    let rows = World::typical().typed("w rust");
    assert_eq!(searched(&rows[0]), Some(("wikipedia", "rust")));
    assert!(
        rows[1..]
            .iter()
            .any(|row| searched(row) == Some(("duckduckgo", "w rust")))
    );
    let completions = rows.iter().find(|row| row.title == "rust book").unwrap();
    assert_eq!(searched(completions), Some(("wikipedia", "rust book")));
}

#[test]
fn an_engine_picked_with_tab_receives_the_whole_text() {
    let request = |text| OmniboxRequest {
        text,
        engine: Some("wikipedia"),
        ..OmniboxRequest::default()
    };
    let world = World::typical();
    let rows = world.suggest(&request("github.com"));
    assert_eq!(searched(&rows[0]), Some(("wikipedia", "github.com")));
    assert!(rows.iter().all(|row| searched(row).is_some()));
    assert_eq!(world.suggest(&request(" ")), []);
}

#[test]
fn a_completion_identical_to_the_text_is_not_repeated() {
    let mut world = World::empty();
    world.remote = vec!["rust".into(), "rust".into(), "rust book".into(), " ".into()];
    let titles: Vec<String> = world
        .typed("rust")
        .into_iter()
        .map(|row| row.title)
        .collect();
    assert_eq!(titles, ["rust", "rust book"]);
}

#[test]
fn completions_stay_in_the_order_of_the_engine() {
    let mut world = World::empty();
    let order = ["rust zebra", "rust apple", "rust mango"];
    world.remote = order.map(Into::into).into();
    let titles: Vec<String> = world
        .typed("rust")
        .into_iter()
        .map(|row| row.title)
        .collect();
    assert_eq!(titles[1..], order);
}

#[test]
fn the_engine_is_only_told_what_is_a_search() {
    let engines = Settings::default().search_engines;
    let asked = |text: &str, engine: Option<&str>, mode| {
        let request = OmniboxRequest {
            text,
            mode,
            engine,
            ..OmniboxRequest::default()
        };
        let candidates = Candidates {
            engines: &engines,
            default_engine: "google",
            ..Candidates::default()
        };
        remote_query(&request, &candidates).map(|asked| (asked.engine.id.clone(), asked.query))
    };
    let in_new_tab = |text| asked(text, None, CommandBarMode::NewTab);
    let expected = |engine: &str, query: &str| Some((engine.to_owned(), query.to_owned()));
    assert_eq!(in_new_tab(" rust  book"), expected("google", "rust book"));
    assert_eq!(in_new_tab("w rust"), expected("wikipedia", "rust"));
    for private in [
        "",
        "example.com/private?token=1",
        "https://example.com/",
        "/home/ada/secret.txt",
        "ada:secret@example.com",
    ] {
        assert_eq!(in_new_tab(private), None, "{private}");
    }
    assert_eq!(in_new_tab(&"long paste ".repeat(40)), None);
    assert_eq!(asked("rust", None, CommandBarMode::Actions), None);
    assert_eq!(
        asked("example.com", Some("bing"), CommandBarMode::NewTab),
        expected("bing", "example.com")
    );
}

#[test]
fn a_calculation_shows_its_result() {
    let rows = World::typical().typed("12 * (3 + 4)");
    assert_eq!(searched(&rows[0]), Some(("duckduckgo", "12 * (3 + 4)")));
    let result = "84".to_owned();
    assert_eq!(rows[1].target, Calculation { result });
    assert_eq!(rows[1].title, "84");
}

#[test]
fn a_dangerous_address_is_only_searched() {
    for text in ["javascript:alert(1)", "data:text/html,hi"] {
        let rows = World::typical().typed(text);
        assert_eq!(searched(&rows[0]), Some(("duckduckgo", text)));
        assert!(!rows.iter().any(|row| matches!(row.target, Navigate { .. })));
    }
}

#[test]
fn the_actions_mode_proposes_only_actions_and_spaces() {
    let world = World::typical();
    let rows = world.in_mode(CommandBarMode::Actions, "tab");
    assert_eq!(rows[0].target, Action { id: "new-tab" });
    let rows = world.in_mode(CommandBarMode::Actions, "rust");
    assert!(matches!(rows[0].target, Space { .. }));
    assert_eq!(
        rows[1].target,
        Action { id: "settings" },
        "found by a keyword"
    );
    assert!(rows[1].title_matches.is_empty());
    let all = world.in_mode(CommandBarMode::Actions, "");
    assert_eq!(all.len(), 4);
    assert_eq!(all[0].target, Action { id: "new-tab" });
}

#[test]
fn actions_and_spaces_are_kept_out_of_the_other_modes() {
    for mode in [CommandBarMode::EditAddress, CommandBarMode::AddSplit] {
        for text in ["rust", ""] {
            let rows = World::typical().in_mode(mode, text);
            assert!(!rows.is_empty());
            let is_foreign = |row: &Suggestion| {
                matches!(row.target, Action { .. } | Space { .. } | Archived { .. })
            };
            assert!(!rows.iter().any(is_foreign), "{mode:?} {text}");
        }
    }
}

#[test]
fn recent_tabs_come_first_when_nothing_is_typed() {
    let rows = World::typical().typed("  ");
    assert_eq!(rows[0].title, "Weather in Lyon");
    assert_eq!(rows[1].title, "Rust by Example");
    assert_eq!(rows[2].title, "Repositories");
}

#[test]
fn a_new_user_is_shown_what_can_be_done() {
    let mut world = World::empty();
    world.actions = World::typical().actions;
    assert_eq!(world.typed("")[0].target, Action { id: "new-tab" });
}

#[test]
fn one_kind_never_fills_the_list_while_another_has_something() {
    let mut world = World::empty();
    let urls: Vec<String> = (0..30)
        .map(|n| format!("https://a.example/rust{n}"))
        .collect();
    world.history = urls.iter().map(|url| visit("Rust", url, 30, 0)).collect();
    world.remote = vec!["rust book".into(), "rust language".into()];
    let rows = world.typed("rust");
    assert_eq!(rows.len(), 8);
    assert!(rows.iter().any(|row| row.title == "rust language"));
    world.remote.clear();
    assert_eq!(world.typed("rust").len(), 8, "no row is wasted");
}

#[test]
fn matches_are_still_proposed_without_any_engine() {
    let mut world = World::typical();
    world.engines.clear();
    let rows = world.typed("rust");
    assert!(matches!(rows[0].target, Tab { .. }));
    assert_eq!(
        world.typed("example.com")[0].target,
        navigate("https://example.com/")
    );
}

fn address_of(row: &Suggestion) -> Option<String> {
    match &row.target {
        Navigate { url } | History { url } | Search { url, .. } | Archived { url, .. } => {
            Some(url.clone())
        }
        _ => None,
    }
}

proptest! {
    #[test]
    fn whatever_is_typed_the_list_is_short_ordered_and_without_duplicates(
        text in "(git|rust|w |ex|example\\.org|12|\\+| |/|doc|é|https://){0,4}",
        limit in 0_usize..12,
        mode in prop::sample::select(vec![
            CommandBarMode::NewTab,
            CommandBarMode::EditAddress,
            CommandBarMode::AddSplit,
            CommandBarMode::Actions,
        ]),
    ) {
        let request = OmniboxRequest { text: &text, mode, limit, ..OmniboxRequest::default() };
        let rows = World::typical().suggest(&request);
        prop_assert!(rows.len() <= limit);
        for pair in rows.windows(2) {
            prop_assert!(pair[0].score >= pair[1].score);
        }
        let mut addresses: Vec<String> = rows.iter().filter_map(address_of).collect();
        addresses.sort();
        let count = addresses.len();
        addresses.dedup();
        prop_assert_eq!(addresses.len(), count);
        for row in &rows {
            for range in &row.title_matches {
                prop_assert!(row.title.get(range.clone()).is_some());
            }
            for range in &row.subtitle_matches {
                prop_assert!(row.subtitle.get(range.clone()).is_some());
            }
        }
        if mode != CommandBarMode::Actions && !text.trim().is_empty() && limit > 0 {
            let is_primary = matches!(rows[0].target, Navigate { .. } | Search { .. });
            prop_assert!(is_primary);
        }
    }
}
