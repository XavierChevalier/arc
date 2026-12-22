use super::*;
use proptest::prelude::*;
use solstice_application::features::settings::{Recording, RecordingProblem};
use solstice_application::features::windows::WindowCommand;
use solstice_domain::shortcuts::{Key, KeyPress, Modifiers, Platform, Shortcut, ids};

/// The press of a key on a US keyboard.
fn press(text: &str) -> KeyPress {
    let Shortcut { modifiers, key } = Shortcut::parse(text, Platform::Linux).unwrap();
    KeyPress {
        modifiers,
        key,
        base: Some(key),
    }
}

fn start(browser: &mut Browser, action: &'static str) {
    browser.send(SettingsCommand::Open(SettingsSection::Shortcuts));
    browser.send(SettingsCommand::RecordShortcut(action));
}

fn record(browser: &mut Browser, action: &'static str, keys: &str) {
    start(browser, action);
    browser.send(SettingsCommand::KeysPressed(press(keys)));
}

fn recording(browser: &Browser) -> Option<Recording> {
    browser.state().settings_form.recording
}

fn labels(browser: &Browser, action: &str) -> Vec<String> {
    let shortcuts = browser.state().keymap.shortcuts_of(action).iter();
    shortcuts
        .map(|shortcut| shortcut.label(Platform::Linux))
        .collect()
}

#[test]
fn the_keys_pressed_become_the_shortcut() {
    let mut browser = Browser::new();
    record(&mut browser, ids::NEW_BOARD, "Ctrl+Alt+J");
    assert_eq!(recording(&browser), None);
    assert_eq!(labels(&browser, ids::NEW_BOARD), ["Ctrl+Alt+J"]);
    let keymap = &browser.state().keymap;
    assert_eq!(keymap.action_for(press("Ctrl+Alt+J")), Some(ids::NEW_BOARD));
    let browser = browser.relaunch();
    assert_eq!(labels(&browser, ids::NEW_BOARD), ["Ctrl+Alt+J"]);
}

#[test]
fn a_new_shortcut_takes_the_place_of_the_others() {
    let mut browser = Browser::new();
    record(&mut browser, ids::RELOAD, "Ctrl+Alt+J");
    assert_eq!(labels(&browser, ids::RELOAD), ["Ctrl+Alt+J"]);
}

#[test]
fn keys_that_type_or_edit_are_refused() {
    let mut browser = Browser::new();
    for keys in ["A", "Ctrl+C", "Alt+F4"] {
        record(&mut browser, ids::NEW_BOARD, keys);
        let refused = recording(&browser).expect("still waiting");
        assert_eq!(refused.problem, Some(RecordingProblem::Reserved), "{keys}");
    }
    browser.send(SettingsCommand::KeysPressed(press("Ctrl+Alt+J")));
    assert_eq!(recording(&browser), None);
}

#[test]
fn keys_of_another_action_are_only_taken_on_demand() {
    let mut browser = Browser::new();
    record(&mut browser, ids::NEW_BOARD, "Ctrl+J");
    let refused = recording(&browser).expect("still waiting");
    assert_eq!(
        refused.problem,
        Some(RecordingProblem::TakenBy(ids::DOWNLOADS))
    );
    assert_eq!(labels(&browser, ids::DOWNLOADS), ["Ctrl+J"]);

    browser.send(SettingsCommand::TakeShortcut);
    assert_eq!(recording(&browser), None);
    assert_eq!(labels(&browser, ids::NEW_BOARD), ["Ctrl+J"]);
    assert!(labels(&browser, ids::DOWNLOADS).is_empty());
    assert!(browser.state().keymap.conflicts().is_empty());
}

#[test]
fn an_action_only_loses_the_keys_that_were_taken() {
    let mut browser = Browser::new();
    record(&mut browser, ids::NEW_BOARD, "F5");
    browser.send(SettingsCommand::TakeShortcut);
    assert_eq!(labels(&browser, ids::RELOAD), ["Ctrl+R"]);
}

#[test]
fn keys_the_action_already_has_are_not_a_conflict() {
    let mut browser = Browser::new();
    let before = settings(&browser).clone();
    record(&mut browser, ids::DOWNLOADS, "Ctrl+J");
    assert_eq!(recording(&browser), None);
    assert_eq!(settings(&browser), &before, "it is the default one");
}

#[test]
fn escape_gives_up() {
    let mut browser = Browser::new();
    record(&mut browser, ids::NEW_BOARD, "Escape");
    assert_eq!(recording(&browser), None);
    assert!(labels(&browser, ids::NEW_BOARD).is_empty());
    start(&mut browser, ids::NEW_BOARD);
    browser.send(SettingsCommand::CancelRecording);
    assert_eq!(recording(&browser), None);
}

type Leave = fn(&mut Browser);

/// The shell gives every key to the recording: elsewhere, none of them would work any more.
#[test]
fn the_browser_stops_listening_when_the_shortcuts_leave_the_screen() {
    let ways: [(&str, Leave); 3] = [
        ("another section", |browser| {
            browser.send(SettingsCommand::Open(SettingsSection::General));
        }),
        ("another tab", |browser| {
            browser.open("https://example.com/");
        }),
        ("another window", |browser| {
            browser.send(WindowCommand::NewPrivate);
        }),
    ];
    for (place, leave) in ways {
        let mut browser = Browser::new();
        start(&mut browser, ids::NEW_TAB);
        assert!(recording(&browser).is_some());
        leave(&mut browser);
        assert_eq!(recording(&browser), None, "{place}");
    }
}

#[test]
fn keys_pressed_when_nothing_is_recorded_change_nothing() {
    let mut browser = Browser::new();
    let before = settings(&browser).clone();
    browser.send(SettingsCommand::KeysPressed(press("Ctrl+Alt+J")));
    browser.send(SettingsCommand::TakeShortcut);
    assert_eq!(settings(&browser), &before);
}

#[test]
fn a_symbol_reached_with_shift_is_written_as_its_key() {
    let mut browser = Browser::new();
    start(&mut browser, ids::NEW_BOARD);
    let press = KeyPress {
        modifiers: Modifiers {
            control: true,
            shift: true,
            ..Modifiers::default()
        },
        key: Key::Char('!'),
        base: Some(Key::Char('1')),
    };
    browser.send(SettingsCommand::KeysPressed(press));
    assert_eq!(labels(&browser, ids::NEW_BOARD), ["Ctrl+Shift+1"]);
    let action = browser.state().keymap.action_for(press);
    assert_eq!(action, Some(ids::NEW_BOARD));
}

#[test]
fn an_action_can_have_no_shortcut_and_get_its_own_back() {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::RemoveShortcut(ids::DOWNLOADS));
    assert!(labels(&browser, ids::DOWNLOADS).is_empty());
    browser.send(SettingsCommand::ResetShortcut(ids::DOWNLOADS));
    assert_eq!(labels(&browser, ids::DOWNLOADS), ["Ctrl+J"]);
}

#[test]
fn every_shortcut_can_be_reset_at_once() {
    let mut browser = Browser::new();
    record(&mut browser, ids::NEW_BOARD, "Ctrl+Alt+J");
    browser.send(SettingsCommand::RemoveShortcut(ids::DOWNLOADS));
    browser.send(SettingsCommand::ResetShortcuts);
    assert!(settings(&browser).shortcut_overrides.is_empty());
    assert_eq!(labels(&browser, ids::DOWNLOADS), ["Ctrl+J"]);
}

fn any_press() -> impl Strategy<Value = KeyPress> {
    let key = prop_oneof![
        proptest::char::range('!', '~').prop_map(|c| Key::typing(c).unwrap()),
        (1u8..=12).prop_map(Key::Function),
        Just(Key::Left),
        Just(Key::Tab),
        Just(Key::PageDown),
    ];
    let base = proptest::option::of(proptest::char::range('0', '9').prop_map(Key::Char));
    (any::<[bool; 4]>(), key, base).prop_map(|([control, alt, shift, meta], key, base)| KeyPress {
        modifiers: Modifiers {
            control,
            alt,
            shift,
            meta,
        },
        key,
        base,
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Whatever the keyboard, keys that were accepted run the action, and nothing else.
    #[test]
    fn accepted_keys_run_the_action(presses in proptest::collection::vec(any_press(), 1..4)) {
        let mut browser = Browser::new();
        for press in presses {
            start(&mut browser, ids::NEW_BOARD);
            browser.send(SettingsCommand::KeysPressed(press));
            browser.send(SettingsCommand::TakeShortcut);
            if recording(&browser).is_none() {
                let action = browser.state().keymap.action_for(press);
                prop_assert_eq!(action, Some(ids::NEW_BOARD));
            }
            browser.send(SettingsCommand::CancelRecording);
            prop_assert!(browser.state().keymap.conflicts().is_empty());
            prop_assert!(browser.state().keymap.problems().is_empty());
        }
    }
}

#[test]
fn the_list_is_searched() {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::Open(SettingsSection::Shortcuts));
    browser.send(SettingsCommand::SearchShortcuts("board".into()));
    assert_eq!(browser.state().settings_form.shortcut_query, "board");
}

/// Shift and a key that types a symbol: `!` over `1`, on a US keyboard.
fn symbol(typed: char, key: char) -> KeyPress {
    KeyPress {
        modifiers: Modifiers {
            shift: true,
            ..press("Ctrl+A").modifiers
        },
        key: Key::Char(typed),
        base: Some(Key::Char(key)),
    }
}

#[test]
fn keys_already_taken_are_shown_as_the_user_reads_them() {
    let mut browser = Browser::new();
    start(&mut browser, ids::NEW_BOARD);
    browser.send(SettingsCommand::KeysPressed(symbol('@', '2')));
    assert_eq!(labels(&browser, ids::NEW_BOARD), ["Ctrl+Shift+2"]);
    start(&mut browser, ids::RELOAD);
    browser.send(SettingsCommand::KeysPressed(symbol('@', '2')));
    let recording = recording(&browser).unwrap();
    let keys = recording.keys.unwrap().label(Platform::Linux);
    assert_eq!(keys, "Ctrl+Shift+2");
    let taken = RecordingProblem::TakenBy(ids::NEW_BOARD);
    assert_eq!(recording.problem, Some(taken));
}
