//! What Enter does, row by row.

use super::*;
use solstice_application::effect::WindowRequest;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::EngineRequest;
use solstice_application::ports::system::ClipboardContent;

fn address(browser: &Browser, tab: Option<TabId>) -> &str {
    browser
        .state()
        .address(tab.expect("a tab is on screen"))
        .unwrap()
}

#[test]
fn an_address_opens_in_a_tab() {
    let mut browser = ready();
    type_text(&mut browser, "example.com/docs");
    submit(&mut browser, Disposition::NewTab);
    assert!(!is_open(&browser));
    let tab = browser.active_tab();
    assert_eq!(address(&browser, tab), "https://example.com/docs");
}

#[test]
fn a_page_of_the_browser_opens_by_its_address() {
    let mut browser = ready();
    type_text(&mut browser, "solstice://settings/passwords");
    submit(&mut browser, Disposition::NewTab);
    let tab = browser.active_tab();
    assert_eq!(address(&browser, tab), "solstice://settings/passwords");
}

#[test]
fn a_page_the_browser_does_not_have_is_refused_and_never_searched() {
    let mut browser = ready();
    let before = browser.active_tab();
    type_text(&mut browser, "solstice://teleportation");
    submit(&mut browser, Disposition::NewTab);
    assert_eq!(browser.active_tab(), before);
    let refused = Message::Problem(Problem::AddressRefused);
    let toasts = &browser.window().toasts;
    assert!(toasts.iter().any(|toast| toast.message == refused));
}

#[test]
fn words_are_searched_with_the_default_engine() {
    let mut browser = ready();
    type_text(&mut browser, "red sky at night");
    submit(&mut browser, Disposition::NewTab);
    let tab = browser.active_tab();
    let expected = browser.state().settings.default_engine().unwrap();
    assert_eq!(
        address(&browser, tab),
        expected.search_address("red sky at night")
    );
}

#[test]
fn a_tab_opened_in_the_background_leaves_the_page_on_screen() {
    let mut browser = Browser::new();
    let shown = browser.open("https://example.org/");
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "example.com");
    submit(&mut browser, Disposition::BackgroundTab);
    assert_eq!(browser.active_tab(), Some(shown));
    assert_eq!(browser.state().workspace.tabs().count(), 2);
    assert!(!is_open(&browser));
}

#[test]
fn the_edited_address_is_loaded() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    open_bar(&mut browser, CommandBarMode::EditAddress);
    type_text(&mut browser, "https://example.com/other");
    browser.take_effects();
    submit(&mut browser, Disposition::Current);
    let url = "https://example.com/other".to_owned();
    let navigate = Effect::Engine(EngineRequest::Navigate { tab, url });
    assert!(browser.take_effects().contains(&navigate));
    assert_eq!(browser.active_tab(), Some(tab));
}

#[test]
fn the_highlighted_row_is_the_one_enter_chooses() {
    let mut browser = Browser::new();
    let sunset = open_named(&mut browser, "https://example.com/", "Sunset");
    browser.open("https://example.org/");
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "sunset");
    let row = position(&browser, is_tab).unwrap();
    for _ in 0..row {
        browser.send(CommandBarCommand::SelectNext);
    }
    submit(&mut browser, Disposition::NewTab);
    assert_eq!(browser.active_tab(), Some(sunset));
    assert_eq!(browser.state().workspace.tabs().count(), 2);
}

#[test]
fn a_tab_shown_by_another_window_is_reached_there() {
    let mut browser = Browser::new();
    let first = browser.window_id();
    let sunset = open_named(&mut browser, "https://example.com/", "Sunset");
    browser.send(WindowCommand::New);
    let second = browser.window_id();
    assert_ne!(first, second);
    browser.open("https://example.org/");
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "sunset");
    browser.take_effects();
    choose(&mut browser, Disposition::NewTab, is_tab);

    let effects = browser.take_effects();
    assert!(effects.contains(&Effect::Window(first, WindowRequest::Focus)));
    let state = browser.state();
    assert_eq!(state.active_tab(&state.windows[&first]), Some(sunset));
    assert_ne!(state.active_tab(&state.windows[&second]), Some(sunset));
    assert_eq!(state.windows[&second].command_bar(), None);
}

#[test]
fn a_tab_chosen_in_a_mini_window_is_shown_by_a_main_one() {
    let mut browser = Browser::new();
    let main = browser.window_id();
    let sunset = open_named(&mut browser, "https://example.com/", "Sunset");
    browser.open("https://example.org/");
    browser.send(WindowCommand::NewMini);
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "sunset");
    choose(&mut browser, Disposition::NewTab, is_tab);
    assert_eq!(browser.window_id(), main);
    assert_eq!(browser.active_tab(), Some(sunset));
    assert_eq!(browser.state().windows.len(), 1, "the empty window left");
}

#[test]
fn the_result_of_a_calculation_is_copied() {
    let mut browser = ready();
    type_text(&mut browser, "6*7");
    browser.take_effects();
    choose(&mut browser, Disposition::NewTab, |target| {
        matches!(target, SuggestionTarget::Calculation { .. })
    });
    let copied = SystemRequest::Copy(ClipboardContent::Text("42".into()));
    assert!(browser.take_system_requests().contains(&copied));
    assert_eq!(browser.window().toasts[0].message, Message::TextCopied);
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn an_address_for_another_application_goes_to_it() {
    let mut browser = ready();
    type_text(&mut browser, "mailto:ada@example.com");
    submit(&mut browser, Disposition::NewTab);
    let opened = SystemRequest::OpenAddress("mailto:ada@example.com".into());
    assert!(browser.take_system_requests().contains(&opened));
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn a_page_of_the_history_opens_again() {
    let mut browser = ready();
    let page = visited(1, "https://example.com/sunset", "Sunset photos");
    type_with_history(&mut browser, "suns", &[page]);
    choose(&mut browser, Disposition::NewTab, |target| {
        matches!(target, SuggestionTarget::History { .. })
    });
    let tab = browser.active_tab();
    assert_eq!(address(&browser, tab), "https://example.com/sunset");
}

#[test]
fn enter_does_nothing_when_there_is_nothing_to_choose() {
    let mut browser = ready();
    type_text(&mut browser, "wikipedia");
    browser.send(CommandBarCommand::PickEngine);
    assert_eq!(bar(&browser).text, "");
    submit(&mut browser, Disposition::NewTab);
    assert!(is_open(&browser));
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn the_keyword_of_an_engine_picks_it() {
    let mut browser = ready();
    type_text(&mut browser, "w sunset");
    browser.send(CommandBarCommand::PickEngine);
    let picked = bar(&browser);
    assert_eq!(picked.text, "sunset");
    let engine = picked.engine.clone().unwrap();
    submit(&mut browser, Disposition::NewTab);
    let expected = browser.state().settings.engine(&engine).unwrap();
    let tab = browser.active_tab();
    assert_eq!(address(&browser, tab), expected.search_address("sunset"));
}

#[test]
fn a_text_that_names_no_engine_picks_none() {
    let mut browser = ready();
    type_text(&mut browser, "sunset");
    browser.send(CommandBarCommand::PickEngine);
    assert_eq!(bar(&browser).engine, None);
    assert_eq!(bar(&browser).text, "sunset");
}

#[test]
fn a_dropped_engine_leaves_the_field_empty_for_anything() {
    let mut browser = Browser::new();
    open_named(&mut browser, "https://example.com/", "Sunset");
    browser.open("https://example.org/");
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "wikipedia");
    browser.send(CommandBarCommand::PickEngine);
    assert!(bar(&browser).suggestions.is_empty());
    browser.send(CommandBarCommand::DropEngine);
    assert_eq!(bar(&browser).engine, None);
    assert!(titles(&browser).contains(&"Sunset"));
}

#[test]
fn a_tab_added_next_to_another_keeps_both() {
    let mut browser = Browser::new();
    let left = browser.open("https://example.com/");
    open_bar(&mut browser, CommandBarMode::AddSplit);
    type_text(&mut browser, "example.org");
    submit(&mut browser, Disposition::Split);
    assert!(!is_open(&browser));
    let right = browser.active_tab();
    assert_ne!(right, Some(left));
    assert_eq!(address(&browser, right), "https://example.org/");
    assert!(browser.state().workspace.tab(left).is_some());
}

/// The commands of other features do nothing yet: these say what the bar expects from them.
mod with_other_features {
    use super::*;
    use solstice_domain::workspace::ArchiveReason;

    #[test]
    fn a_new_page_is_shown_next_to_the_remembered_tab() {
        let mut browser = Browser::new();
        let left = browser.open("https://example.com/");
        open_bar(&mut browser, CommandBarMode::AddSplit);
        type_text(&mut browser, "example.org");
        submit(&mut browser, Disposition::Split);
        let right = browser.active_tab().unwrap();
        assert_eq!(
            browser.state().active_panes(browser.window()),
            [left, right]
        );
    }

    #[test]
    fn an_open_tab_is_shown_next_to_the_remembered_one() {
        let mut browser = Browser::new();
        let sunset = open_named(&mut browser, "https://example.com/", "Sunset");
        let shown = browser.open("https://example.org/");
        open_bar(&mut browser, CommandBarMode::AddSplit);
        type_text(&mut browser, "sunset");
        choose(&mut browser, Disposition::Split, is_tab);
        assert_eq!(
            browser.state().active_panes(browser.window()),
            [shown, sunset]
        );
    }

    #[test]
    fn an_action_runs() {
        let mut browser = Browser::new();
        open_bar(&mut browser, CommandBarMode::Actions);
        type_text(&mut browser, "new window");
        submit(&mut browser, Disposition::NewTab);
        assert_eq!(browser.state().windows.len(), 2);
    }

    #[test]
    fn an_archived_tab_comes_back() {
        let mut browser = Browser::new();
        let tab = open_named(&mut browser, "https://example.com/", "Sunset");
        let now = browser.now();
        browser.arrange(|state| {
            let reason = ArchiveReason::Closed;
            state.workspace.archive_item(tab, reason, now).unwrap();
        });
        open_bar(&mut browser, CommandBarMode::NewTab);
        type_text(&mut browser, "sunset");
        choose(&mut browser, Disposition::NewTab, |target| {
            matches!(target, SuggestionTarget::Archived { .. })
        });
        assert_eq!(browser.active_tab(), Some(tab));
    }
}

#[test]
fn a_space_is_entered_from_the_bar() {
    let mut browser = Browser::new();
    let home = browser.window().space;
    let work = crate::tabs::add_space(&mut browser, "Workshop", true);
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "workshop");
    choose(&mut browser, Disposition::NewTab, |target| {
        *target == SuggestionTarget::Space { space: work }
    });
    assert_ne!(home, work);
    assert_eq!(browser.window().space, work);
}

#[test]
fn a_tab_chosen_for_a_split_stands_beside_the_page_on_screen() {
    let mut browser = Browser::new();
    let other = open_named(&mut browser, "https://example.org/", "Sunset");
    let shown = browser.open("https://example.com/");
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "sunset");
    choose(&mut browser, Disposition::Split, is_tab);
    let split = browser.state().workspace.split_of(shown).unwrap();
    assert_eq!(split.panes, [shown, other]);
}

/// Every space of the profile has it: a split takes a copy.
#[test]
fn a_favourite_chosen_for_a_split_stays_beside_the_page_on_screen() {
    let mut browser = Browser::new();
    let favourite = open_named(&mut browser, "https://example.org/", "Sunset");
    browser.send(TabCommand::ToggleFavorite(favourite));
    let shown = browser.open("https://example.com/");
    open_bar(&mut browser, CommandBarMode::AddSplit);
    type_text(&mut browser, "sunset");
    choose(&mut browser, Disposition::Split, is_tab);
    let panes = browser.state().active_panes(browser.window());
    assert_eq!((panes.len(), panes[0]), (2, shown));
    assert_eq!(address(&browser, Some(panes[1])), "https://example.org/");
}

#[test]
fn the_keyword_of_an_engine_offers_it() {
    let mut browser = ready();
    let engine = browser.state().settings.search_engines[1].clone();
    let offered = |browser: &Browser| {
        let engine = bar(browser).offered_engine(browser.state());
        engine.map(|engine| engine.id.clone())
    };
    assert_eq!(offered(&browser), None);
    type_text(&mut browser, &engine.keyword);
    assert_eq!(offered(&browser), Some(engine.id));
}

#[test]
fn an_address_typed_in_a_mini_window_that_waits_for_one_opens_there() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewMini);
    let mini = browser.window_id();
    type_text(&mut browser, "example.com");
    submit(&mut browser, Disposition::NewTab);
    assert_eq!(browser.window_id(), mini);
    let page = browser.window().mini_tab;
    assert_eq!(address(&browser, page), "https://example.com/");
}

#[test]
fn a_space_chosen_from_a_mini_window_shows_in_the_main_one() {
    let mut browser = Browser::new();
    let main = browser.window_id();
    let work = crate::tabs::add_space(&mut browser, "Workshop", true);
    let url = "https://example.com/".into();
    let disposition = Disposition::MiniWindow;
    browser.send(TabCommand::Open { url, disposition });
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "workshop");
    choose(&mut browser, Disposition::NewTab, |target| {
        *target == SuggestionTarget::Space { space: work }
    });
    assert_eq!(browser.window_id(), main);
    assert_eq!(browser.window().space, work);
}
