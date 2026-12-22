//! What leaves the core while the user types: questions to the history, and to a search engine.

use super::*;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::storage::HistoryDeletion;
use solstice_application::ports::system::FetchError;
use solstice_domain::settings::Settings;

fn fetched(browser: &mut Browser) -> Vec<String> {
    let (fetched, _) = network(browser);
    fetched.into_iter().map(|(url, _)| url).collect()
}

fn change_settings(browser: &mut Browser, change: impl FnOnce(&mut Settings)) {
    let mut settings = (*browser.state().settings).clone();
    change(&mut settings);
    browser.send(SettingsCommand::Replace(Box::new(settings)));
}

#[test]
fn the_history_is_asked_at_each_keystroke_starting_with_none() {
    let mut browser = ready();
    type_text(&mut browser, "s");
    type_text(&mut browser, "su");
    let asked: Vec<String> = history_questions(&mut browser)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    assert_eq!(asked, ["", "s", "su"]);
}

#[test]
fn the_history_of_the_profile_on_screen_is_asked() {
    let mut browser = ready();
    let profile = browser.state().active_profile(browser.window());
    type_text(&mut browser, "s");
    let asked = browser
        .take_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::History(HistoryRequest::Suggest { profile, .. }) => Some(profile),
            _ => None,
        });
    assert_eq!(asked, profile);
}

#[test]
fn pages_of_the_history_are_proposed_until_the_next_answer() {
    let mut browser = ready();
    let page = visited(1, "https://example.com/sunset", "Sunset photos");
    type_with_history(&mut browser, "suns", &[page]);
    assert!(titles(&browser).contains(&"Sunset photos"));
    type_text(&mut browser, "sunse");
    assert!(titles(&browser).contains(&"Sunset photos"));
}

#[test]
fn the_answer_to_an_older_text_is_ignored() {
    let mut browser = ready();
    browser.take_effects();
    type_text(&mut browser, "s");
    type_text(&mut browser, "su");
    let asks = history_questions(&mut browser);
    let new = visited(1, "https://example.com/new", "Summer");
    let old = visited(2, "https://example.com/old", "Super");
    answer_history(&mut browser, asks[1].1, &[new]);
    answer_history(&mut browser, asks[0].1, &[old]);
    assert!(titles(&browser).contains(&"Summer"));
    assert!(!titles(&browser).contains(&"Super"));
}

#[test]
fn the_completions_of_the_engine_are_proposed() {
    let mut browser = ready();
    type_text(&mut browser, "sun");
    let (asked, _) = network(&mut browser);
    assert_eq!(asked[0].0, "https://duckduckgo.com/ac/?q=sun&type=list");
    let answer = r#"["sun", ["sunrise times", "sunflower"]]"#;
    answer_search(&mut browser, asked[0].1, answer);
    let titles = titles(&browser);
    assert!(titles.contains(&"sunrise times") && titles.contains(&"sunflower"));
}

#[test]
fn a_keystroke_cancels_the_request_before_it() {
    let mut browser = ready();
    type_text(&mut browser, "sun");
    let (first, _) = network(&mut browser);
    type_text(&mut browser, "suns");
    let (second, cancelled) = network(&mut browser);
    assert_eq!(cancelled, [first[0].1]);
    assert_eq!(second.len(), 1);
}

#[test]
fn nothing_goes_on_once_the_bar_is_closed() {
    for close in [
        CommandBarCommand::Close,
        CommandBarCommand::Submit {
            index: None,
            disposition: Disposition::NewTab,
        },
    ] {
        let mut browser = ready();
        type_text(&mut browser, "sun");
        let (asked, _) = network(&mut browser);
        browser.send(command(close));
        let (_, cancelled) = network(&mut browser);
        assert_eq!(cancelled, [asked[0].1]);
    }
}

#[test]
fn an_answer_without_sense_or_that_never_came_changes_nothing() {
    let mut browser = ready();
    type_text(&mut browser, "sun");
    let (asked, _) = network(&mut browser);
    let before = bar(&browser).suggestions.clone();
    answer_search(&mut browser, asked[0].1, "<html>");
    assert_eq!(bar(&browser).suggestions, before);

    type_text(&mut browser, "suns");
    let (asked, _) = network(&mut browser);
    let before = bar(&browser).suggestions.clone();
    browser.system(SystemEvent::Fetched {
        ask: asked[0].1,
        result: Err(FetchError::InvalidAddress),
    });
    assert_eq!(bar(&browser).suggestions, before);
}

#[test]
fn addresses_and_actions_never_leave_the_computer() {
    let mut browser = ready();
    network(&mut browser);
    for text in [
        "",
        "example.com/secret",
        "https://intranet/x",
        "~/diary.txt",
    ] {
        type_text(&mut browser, text);
        assert_eq!(fetched(&mut browser), [""; 0], "{text}");
    }
    open_bar(&mut browser, CommandBarMode::Actions);
    type_text(&mut browser, "new");
    assert_eq!(fetched(&mut browser), [""; 0]);
}

#[test]
fn an_address_is_not_told_letter_by_letter_either() {
    let mut browser = ready();
    network(&mut browser);
    let address = "127.0.0.1:8099/admin";
    for end in 1..=address.len() {
        type_text(&mut browser, &address[..end]);
        assert_eq!(fetched(&mut browser), [""; 0], "{}", &address[..end]);
    }
}

#[test]
fn completions_already_received_do_not_follow_an_address() {
    let mut browser = ready();
    type_text(&mut browser, "example");
    let (asked, _) = network(&mut browser);
    answer_search(&mut browser, asked[0].1, r#"["", ["example sentences"]]"#);
    type_text(&mut browser, "example.com");
    assert!(!titles(&browser).contains(&"example sentences"));
}

#[test]
fn a_private_window_asks_nobody() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    browser.take_effects();
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "sun");
    let effects = browser.take_effects();
    let asks = |effect: &Effect| {
        matches!(
            effect,
            Effect::History(_) | Effect::System(SystemRequest::Fetch { .. })
        )
    };
    assert!(!effects.iter().any(asks), "{effects:?}");
}

#[test]
fn a_private_window_does_not_propose_the_other_tabs() {
    let mut browser = Browser::new();
    open_named(&mut browser, "https://example.com/", "Sunset");
    browser.send(WindowCommand::NewPrivate);
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "sunset");
    assert_eq!(position(&browser, is_tab), None);
}

#[test]
fn completions_can_be_turned_off() {
    let mut browser = Browser::new();
    change_settings(&mut browser, |settings| settings.search_suggestions = false);
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "sun");
    assert_eq!(fetched(&mut browser), [""; 0]);
}

#[test]
fn a_page_of_the_history_can_be_forgotten() {
    let mut browser = ready();
    let page = visited(7, "https://example.com/sunset", "Sunset photos");
    type_with_history(&mut browser, "suns", &[page]);
    let index = position(&browser, |target| {
        matches!(target, SuggestionTarget::History { .. })
    });
    browser.take_effects();
    browser.send(CommandBarCommand::Forget(index.unwrap()));
    assert!(!titles(&browser).contains(&"Sunset photos"));
    let forgotten = browser
        .take_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::History(HistoryRequest::Delete { what, .. }) => Some(what),
            _ => None,
        });
    assert_eq!(forgotten, Some(HistoryDeletion::Entry(7)));
}

#[test]
fn only_pages_of_the_history_can_be_forgotten() {
    let mut browser = ready();
    type_text(&mut browser, "sun");
    let before = bar(&browser).suggestions.clone();
    browser.take_effects();
    browser.send(CommandBarCommand::Forget(0));
    browser.send(CommandBarCommand::Forget(99));
    assert_eq!(bar(&browser).suggestions, before);
    assert_eq!(browser.take_effects(), []);
}

#[test]
fn completions_already_received_stay_while_they_continue_the_text() {
    let mut browser = ready();
    type_text(&mut browser, "sun");
    let (asked, _) = network(&mut browser);
    let answer = r#"["sun", ["Sunrise times", "sunflower"]]"#;
    answer_search(&mut browser, asked[0].1, answer);
    type_text(&mut browser, "sunr");
    let titles = titles(&browser);
    assert!(titles.contains(&"Sunrise times"), "{titles:?}");
    assert!(!titles.contains(&"sunflower"), "{titles:?}");
}

#[test]
fn an_answer_goes_to_the_bar_that_asked_even_when_another_window_came_in_front() {
    let mut browser = ready();
    let asking = browser.window_id();
    browser.take_effects();
    type_text(&mut browser, "suns");
    let (_, ask) = history_questions(&mut browser).pop().unwrap();
    browser.send(WindowCommand::New);
    let page = visited(1, "https://example.com/sunset", "Sunset photos");
    answer_history(&mut browser, ask, &[page]);
    let bar = browser.state().window(asking).unwrap().command_bar();
    let mut rows = bar.unwrap().suggestions.iter();
    assert!(rows.any(|row| row.title == "Sunset photos"));
}

#[test]
fn forgetting_a_page_above_leaves_the_chosen_row_chosen() {
    let mut browser = ready();
    let pages = ["one", "two", "three"].map(|name| {
        let id = name.len() as i64 * 10 + i64::from(name.as_bytes()[0]);
        let address = format!("https://{name}.example/sunset");
        visited(id, &address, &format!("Sunset {name}"))
    });
    type_with_history(&mut browser, "suns", &pages);
    let is_page = |target: &SuggestionTarget| matches!(target, SuggestionTarget::History { .. });
    let above = position(&browser, is_page).unwrap();
    browser.send(CommandBarCommand::Select(above + 1));
    let chosen = bar(&browser).suggestions[above + 1].title.clone();
    browser.send(CommandBarCommand::Forget(above));
    let bar = bar(&browser);
    assert_eq!(bar.suggestions[bar.selected].title, chosen);
}
