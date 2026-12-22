use super::*;
use crate::shortcuts::ids;
use Platform::{Linux, MacOs};

fn keymap(platform: Platform, overrides: &[(&str, &str)]) -> Keymap {
    let overrides = overrides
        .iter()
        .map(|(id, text)| ((*id).to_owned(), (*text).to_owned()))
        .collect();
    Keymap::new(platform, &overrides)
}

fn shortcut(text: &str, platform: Platform) -> Shortcut {
    Shortcut::parse(text, platform).unwrap()
}

/// The key press that a US keyboard reports for a shortcut made of plain keys.
fn press(text: &str, platform: Platform) -> KeyPress {
    let Shortcut { modifiers, key } = shortcut(text, platform);
    KeyPress {
        modifiers,
        key,
        base: Some(key),
    }
}

#[test]
fn the_defaults_apply_without_conflict() {
    for platform in [MacOs, Linux] {
        let keymap = keymap(platform, &[]);
        assert_eq!(keymap.conflicts(), []);
        assert_eq!(keymap.problems(), []);
        assert_eq!(
            keymap.action_for(press("CmdOrCtrl+T", platform)),
            Some(ids::NEW_TAB)
        );
    }
}

#[test]
fn every_alternative_triggers_the_action_and_the_first_one_is_shown() {
    let keymap = keymap(Linux, &[]);
    assert_eq!(keymap.action_for(press("F5", Linux)), Some(ids::RELOAD));
    assert_eq!(keymap.action_for(press("Ctrl+R", Linux)), Some(ids::RELOAD));
    assert_eq!(
        keymap.shortcuts_of(ids::RELOAD)[0],
        shortcut("Ctrl+R", Linux)
    );
}

#[test]
fn a_press_means_the_shortcuts_that_the_keymap_reads_in_it() {
    let keymap = keymap(MacOs, &[]);
    let copy = shortcut("Cmd+C", MacOs);
    // The C of a Russian keyboard types another letter.
    let russian = KeyPress {
        modifiers: copy.modifiers,
        key: Key::typing('с').unwrap(),
        base: Some(Key::Char('C')),
    };
    assert!(russian.may_mean(copy));
    assert!(!russian.may_mean(shortcut("Cmd+V", MacOs)));
    let zoom = KeyPress {
        key: Key::Char('='),
        base: None,
        ..russian
    };
    let shown = keymap.shortcuts_of(ids::ZOOM_IN)[0];
    assert_eq!(keymap.action_for(zoom), Some(ids::ZOOM_IN));
    assert!(zoom.may_mean(shown));
}

#[test]
fn a_changed_shortcut_replaces_the_default() {
    let keymap = keymap(Linux, &[(ids::NEW_TAB, "CmdOrCtrl+Shift+J")]);
    assert_eq!(
        keymap.action_for(press("Ctrl+Shift+J", Linux)),
        Some(ids::NEW_TAB)
    );
    assert_eq!(keymap.action_for(press("Ctrl+T", Linux)), None);
}

#[test]
fn an_empty_text_unbinds() {
    let keymap = keymap(Linux, &[(ids::NEW_TAB, "")]);
    assert_eq!(keymap.action_for(press("Ctrl+T", Linux)), None);
    assert_eq!(keymap.shortcuts_of(ids::NEW_TAB), []);
    assert_eq!(keymap.problems(), []);
}

#[test]
fn the_choice_of_the_user_wins_over_a_default_and_the_loss_is_reported() {
    let keymap = keymap(Linux, &[(ids::LIBRARY, "Ctrl+T")]);
    let contested = shortcut("Ctrl+T", Linux);
    assert_eq!(keymap.owner(contested), Some(ids::LIBRARY));
    assert_eq!(
        keymap.conflicts(),
        [Conflict {
            shortcut: contested,
            kept: ids::LIBRARY,
            dropped: ids::NEW_TAB,
        }]
    );
    assert_eq!(keymap.shortcuts_of(ids::NEW_TAB), []);
}

#[test]
fn exchanging_two_shortcuts_is_not_a_conflict() {
    let keymap = keymap(
        Linux,
        &[(ids::NEW_TAB, "Ctrl+N"), (ids::NEW_WINDOW, "Ctrl+T")],
    );
    assert_eq!(keymap.conflicts(), []);
    assert_eq!(
        keymap.action_for(press("Ctrl+N", Linux)),
        Some(ids::NEW_TAB)
    );
}

#[test]
fn an_unusable_entry_is_reported_and_the_default_stays() {
    let keymap = keymap(
        Linux,
        &[
            (ids::NEW_TAB, "Ctrl+"),
            (ids::FIND, "Ctrl+C"),
            ("gone", "Ctrl+E"),
        ],
    );
    assert_eq!(
        keymap.action_for(press("Ctrl+T", Linux)),
        Some(ids::NEW_TAB)
    );
    assert_eq!(keymap.action_for(press("Ctrl+F", Linux)), Some(ids::FIND));
    assert_eq!(keymap.action_for(press("Ctrl+E", Linux)), None);
    assert_eq!(keymap.problems().len(), 3);
    assert!(
        keymap
            .problems()
            .contains(&Problem::UnknownAction("gone".into()))
    );
    assert!(keymap.problems().contains(&Problem::Reserved {
        action: ids::FIND,
        shortcut: shortcut("Ctrl+C", Linux),
        reservation: Reservation::Editing,
    }));
}

fn pressed(modifiers: &str, typed: char, base: char) -> KeyPress {
    KeyPress {
        modifiers: shortcut(&format!("{modifiers}+A"), Linux).modifiers,
        key: Key::typing(typed).unwrap(),
        base: Key::typing(base),
    }
}

#[test]
fn zooming_in_works_with_and_without_shift() {
    let keymap = keymap(Linux, &[]);
    for press in [
        pressed("Ctrl+Shift", '+', '='),
        pressed("Ctrl", '=', '='),
        pressed("Ctrl", '+', '+'),
    ] {
        assert_eq!(keymap.action_for(press), Some(ids::ZOOM_IN));
    }
}

#[test]
fn digits_work_on_a_layout_that_needs_shift_for_them() {
    let keymap = keymap(Linux, &[]);
    // The first key of the digit row of a French keyboard, alone then with Shift.
    for press in [pressed("Ctrl", '&', '1'), pressed("Ctrl+Shift", '1', '1')] {
        assert_eq!(keymap.action_for(press), Some(ids::GO_TO_TAB[0]));
    }
}

#[test]
fn letters_follow_the_layout_unless_it_has_none() {
    let keymap = keymap(Linux, &[]);
    // `w` sits on the place of `z` on a French keyboard.
    assert_eq!(
        keymap.action_for(pressed("Ctrl", 'w', 'z')),
        Some(ids::CLOSE_TAB)
    );
    assert_eq!(keymap.action_for(pressed("Ctrl", 'z', 'w')), None);
    // Cyrillic `е` sits on the place of `t`.
    assert_eq!(
        keymap.action_for(pressed("Ctrl", 'е', 't')),
        Some(ids::NEW_TAB)
    );
}

#[test]
fn a_shifted_symbol_finds_the_shortcut_of_its_key() {
    let keymap = keymap(Linux, &[]);
    assert_eq!(
        keymap.action_for(pressed("Ctrl+Shift", '|', '\\')),
        Some(ids::SPLIT_BELOW)
    );
}
