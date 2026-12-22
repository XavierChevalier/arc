//! What is on screen does not move under the hands of the user.

use super::*;
use proptest::prelude::*;

/// The bar on "suns", with an open tab, and an engine and a history that did not answer yet.
fn waiting() -> (Browser, AskId, AskId) {
    let mut browser = Browser::new();
    open_named(&mut browser, "https://example.org/", "Sunset gallery");
    browser.open("https://example.net/");
    open_bar(&mut browser, CommandBarMode::NewTab);
    browser.take_effects();
    type_text(&mut browser, "suns");
    let (mut history, mut engine) = (None, None);
    for effect in browser.take_effects() {
        match effect {
            Effect::History(HistoryRequest::Suggest { ask, .. }) => history = Some(ask),
            Effect::System(SystemRequest::Fetch { ask, .. }) => engine = Some(ask),
            _ => {}
        }
    }
    (browser, history.unwrap(), engine.unwrap())
}

fn sunny_history() -> Vec<HistoryEntry> {
    vec![
        visited(1, "https://sunshine.example/", "Sunshine"),
        visited(2, "https://example.com/suns", "Suns"),
    ]
}

const COMPLETIONS: &str = r#"["suns", ["sunset today", "sunscreen", "sunstone"]]"#;

#[test]
fn a_site_visited_often_is_completed() {
    let (mut browser, history, _) = waiting();
    answer_history(&mut browser, history, &sunny_history());
    assert_eq!(bar(&browser).completion(), Some("hine.example"));
}

#[test]
fn a_deletion_is_not_completed_again() {
    let (mut browser, history, _) = waiting();
    answer_history(&mut browser, history, &sunny_history());
    type_with_history(&mut browser, "sun", &sunny_history());
    assert_eq!(bar(&browser).completion(), None);
    type_with_history(&mut browser, "suns", &sunny_history());
    assert!(bar(&browser).completion().is_some());
}

#[test]
fn a_letter_typed_over_a_selected_address_is_completed() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    open_bar(&mut browser, CommandBarMode::EditAddress);
    type_with_history(&mut browser, "s", &sunny_history());
    assert_eq!(bar(&browser).completion(), Some("unshine.example"));
}

#[test]
fn typing_brings_the_highlight_back_to_the_first_row() {
    let (mut browser, ..) = waiting();
    browser.send(CommandBarCommand::SelectNext);
    assert_eq!(bar(&browser).selected, 1);
    type_text(&mut browser, "sunse");
    assert_eq!(bar(&browser).selected, 0);
}

#[test]
fn the_highlight_goes_around_the_list() {
    let (mut browser, ..) = waiting();
    let last = bar(&browser).suggestions.len() - 1;
    browser.send(CommandBarCommand::SelectPrevious);
    assert_eq!(bar(&browser).selected, last);
    browser.send(CommandBarCommand::SelectNext);
    assert_eq!(bar(&browser).selected, 0);
    browser.send(CommandBarCommand::Select(99));
    assert_eq!(bar(&browser).selected, 0);
}

#[test]
fn a_late_answer_fills_the_list_below_the_row_the_user_moved_to() {
    let (mut browser, history, engine) = waiting();
    browser.send(CommandBarCommand::SelectNext);
    let kept = titles(&browser)[..=1]
        .iter()
        .map(|t| (*t).to_owned())
        .collect::<Vec<_>>();
    answer_history(&mut browser, history, &sunny_history());
    answer_search(&mut browser, engine, COMPLETIONS);
    assert_eq!(titles(&browser)[..=1], kept);
    assert!(titles(&browser).contains(&"Suns"));
    assert!(titles(&browser).contains(&"sunstone"));
}

#[derive(Clone, Debug)]
enum Step {
    Next,
    Previous,
    Select(usize),
    History,
    Engine,
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        Just(Step::Next),
        Just(Step::Previous),
        (0usize..10).prop_map(Step::Select),
        Just(Step::History),
        Just(Step::Engine),
    ];
    proptest::collection::vec(step, 1..12)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn no_answer_changes_the_row_the_user_chose(steps in steps()) {
        let (mut browser, history, engine) = waiting();
        let mut chosen = None;
        for step in steps {
            match step {
                Step::Next => browser.send(CommandBarCommand::SelectNext),
                Step::Previous => browser.send(CommandBarCommand::SelectPrevious),
                Step::Select(index) => browser.send(CommandBarCommand::Select(index)),
                Step::History => answer_history(&mut browser, history, &sunny_history()),
                Step::Engine => answer_search(&mut browser, engine, COMPLETIONS),
            }
            let bar = bar(&browser);
            let row = bar.suggestions[bar.selected].target.clone();
            match step {
                Step::History | Step::Engine => {
                    if let Some(chosen) = &chosen {
                        prop_assert_eq!(chosen, &row);
                    }
                }
                Step::Next | Step::Previous => chosen = Some(row),
                Step::Select(index) if index < bar.suggestions.len() => chosen = Some(row),
                Step::Select(_) => {}
            }
            let mut targets: Vec<String> =
                bar.suggestions.iter().map(|row| format!("{:?}", row.target)).collect();
            targets.sort();
            targets.dedup();
            prop_assert_eq!(targets.len(), bar.suggestions.len(), "a row appears twice");
        }
    }
}
