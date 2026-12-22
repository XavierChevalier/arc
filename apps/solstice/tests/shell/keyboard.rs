//! Keys, shortcuts, and who has the keyboard.

use crate::support::Bench;
use solstice_application::Command;
use solstice_application::features::tabs::TabCommand;
use solstice_application::ports::engine::{
    EditCommand, EngineEvent, EngineRequest, PageInput, RequestId,
};
use solstice_application::ports::system::{ClipboardContent, SystemEvent};
use solstice_domain::ids::TabId;
use solstice_domain::permissions::PermissionKind;
use solstice_domain::shortcuts::ids;
use solstice_ui::input::{Input, Key, KeyInput, Modifiers, NativeKey};

const PAGE: &str = "https://example.com/";
/// What shortcuts are made with on this system.
const MAIN: Modifiers = if cfg!(target_os = "macos") {
    Modifiers::META
} else {
    Modifiers::CONTROL
};

/// Whether the page of a tab has the keyboard, from what the engine was told.
fn has_keyboard(bench: &Bench, tab: TabId) -> bool {
    let script = bench.script();
    let mut orders = script.requests.iter().rev();
    let last = orders.find_map(|request| match request {
        EngineRequest::Focus { tab: page, focused } if *page == tab => Some(*focused),
        _ => None,
    });
    last == Some(true)
}

fn key(modifiers: Modifiers, key: Key) -> KeyInput {
    KeyInput {
        native: NativeKey {
            virtual_key: 65,
            scan_code: 38,
        },
        ..KeyInput::new((modifiers, key))
    }
}

#[test]
fn a_new_page_gets_the_keyboard_at_once() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    assert!(has_keyboard(&bench, tab));
}

#[test]
fn the_keyboard_follows_the_tab_on_screen() {
    let mut bench = Bench::new();
    let first = bench.open(PAGE);
    let second = bench.open("https://example.org/");
    assert!(has_keyboard(&bench, second) && !has_keyboard(&bench, first));

    let window = bench.window_id();
    let browser = &mut bench.browser;
    let command = TabCommand::Activate(first.into());
    browser
        .shell
        .command(&mut browser.host, window, command.into());
    bench.settle();
    assert!(has_keyboard(&bench, first) && !has_keyboard(&bench, second));
}

#[test]
fn a_page_opened_beside_another_from_the_command_bar_has_the_keyboard() {
    let mut bench = Bench::new();
    let before = bench.open(PAGE);
    bench.settle();
    let window = bench.window_id();
    let browser = &mut bench.browser;
    let split = Command::Action(ids::SPLIT_RIGHT);
    browser.shell.command(&mut browser.host, window, split);
    bench.settle();
    type_text(&mut bench, "https://example.org/");
    bench.input(Input::KeyDown(key(Modifiers::NONE, Key::Enter)));
    bench.settle();
    let state = bench.browser.shell.state();
    let panes = state.active_panes(bench.window());
    let [left, right] = panes[..] else {
        panic!("two panes: {panes:?}");
    };
    assert_eq!(left, before);
    assert_eq!(state.active_tab(bench.window()), Some(right));
    assert!(has_keyboard(&bench, right) && !has_keyboard(&bench, left));
}

#[test]
fn a_page_loses_the_keyboard_with_its_window_and_gets_it_back() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    bench.browser.host.focus(None);
    bench.settle();
    assert!(!has_keyboard(&bench, tab));
    let window = bench.window_id();
    bench.browser.host.focus(Some(window));
    bench.settle();
    assert!(has_keyboard(&bench, tab));
}

#[test]
fn a_page_that_had_the_keyboard_has_it_after_being_opened_again() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    let mut bench = bench.relaunch();
    bench.settle();
    assert!(bench.script().requests.iter().any(
        |request| matches!(request, EngineRequest::Open { tab: opened, .. } if *opened == tab)
    ));
    assert!(has_keyboard(&bench, tab));
}

#[test]
fn what_is_typed_goes_to_the_page() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    bench.take_inputs();
    bench.input(Input::KeyDown(key(Modifiers::NONE, Key::from('q'))));
    bench.input(Input::KeyUp(key(Modifiers::NONE, Key::from('q'))));
    let inputs = bench.take_inputs();
    let [PageInput::Key(down), PageInput::Key(up)] = &inputs[..] else {
        panic!("two keys: {inputs:?}");
    };
    assert_eq!((down.pressed, down.text.as_deref()), (true, Some("q")));
    assert_eq!((up.pressed, up.virtual_key), (false, 65));
}

#[test]
fn shortcuts_of_the_browser_are_not_given_to_the_page() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    bench.take_inputs();
    for repeat in [false, true] {
        let input = key(MAIN, Key::from('d'));
        bench.input(Input::KeyDown(KeyInput { repeat, ..input }));
    }
    assert!(bench.take_inputs().is_empty());
    // This one means nothing to the browser: the page may use it.
    bench.input(Input::KeyDown(key(MAIN, Key::from('b'))));
    assert_eq!(bench.take_inputs().len(), 1);
}

#[test]
fn escape_reaches_the_page_when_nothing_floats_above_it() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    bench.take_inputs();
    bench.input(Input::KeyDown(key(Modifiers::NONE, Key::Escape)));
    assert_eq!(bench.take_inputs().len(), 1);
}

fn type_text(bench: &mut Bench, text: &str) {
    for character in text.chars() {
        let key = key(Modifiers::NONE, Key::from(character));
        bench.input(Input::KeyDown(key.clone()));
        bench.input(Input::KeyUp(key));
    }
}

/// What is written in the command bar; `None` when it is closed.
fn written(bench: &Bench) -> Option<String> {
    let bar = bench.window().command_bar()?;
    Some(bar.text.clone())
}

fn open_command_bar(bench: &mut Bench) {
    bench.input(Input::KeyDown(key(MAIN, Key::from('t'))));
}

#[test]
fn what_is_typed_right_after_opening_the_command_bar_is_written_there() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    bench.settle();
    open_command_bar(&mut bench);
    bench.browser.step();
    type_text(&mut bench, "tea");
    assert_eq!(written(&bench).as_deref(), Some("tea"));
}

#[test]
fn the_keyboard_offered_to_a_page_does_not_take_it_from_the_command_bar() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    bench.report(EngineEvent::PermissionAsked {
        request: RequestId(1),
        tab,
        origin: PAGE.into(),
        permissions: vec![PermissionKind::Notifications],
        user_gesture: true,
    });
    bench.settle();
    // The question had the keyboard, and leaves with it.
    bench.input(Input::KeyDown(key(Modifiers::NONE, Key::Escape)));
    for frames in 0..12 {
        open_command_bar(&mut bench);
        bench.browser.step();
        type_text(&mut bench, "tea");
        assert_eq!(
            written(&bench).as_deref(),
            Some("tea"),
            "after {frames} frames"
        );
        bench.input(Input::KeyDown(key(Modifiers::NONE, Key::Escape)));
        bench.run(16 * frames);
    }
}

#[test]
fn the_page_has_the_keyboard_back_once_its_tab_is_renamed() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    bench.settle();
    let window = bench.window_id();
    let browser = &mut bench.browser;
    let rename = Command::Action(ids::RENAME_TAB);
    browser.shell.command(&mut browser.host, window, rename);
    bench.settle();
    assert!(!has_keyboard(&bench, tab), "the name has it");
    type_text(&mut bench, "tea");
    bench.input(Input::KeyDown(key(Modifiers::NONE, Key::Enter)));
    bench.settle();
    assert!(has_keyboard(&bench, tab));
}

/// A click in the Edit menu, which macOS shows at the top of the screen.
fn choose(bench: &mut Bench, command: EditCommand) {
    bench.desk.report(SystemEvent::EditChosen(command));
    bench.settle();
}

#[test]
fn the_edit_menu_acts_on_the_page_that_has_the_keyboard() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    bench.take_requests();
    bench.take_inputs();
    choose(&mut bench, EditCommand::Copy);
    let copy = EngineRequest::Edit {
        tab,
        command: EditCommand::Copy,
    };
    assert_eq!(bench.take_requests(), [copy]);
    assert!(bench.take_inputs().is_empty());
}

#[test]
fn the_edit_menu_acts_on_the_field_that_has_the_keyboard() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    open_command_bar(&mut bench);
    bench.settle();
    type_text(&mut bench, "tea");
    bench.take_requests();

    choose(&mut bench, EditCommand::SelectAll);
    choose(&mut bench, EditCommand::Cut);
    assert_eq!(written(&bench).as_deref(), Some(""));
    let cut = ClipboardContent::Text("tea".into());
    assert_eq!(bench.desk.clipboard(), Some(cut));

    choose(&mut bench, EditCommand::Paste);
    choose(&mut bench, EditCommand::PasteAsPlainText);
    assert_eq!(written(&bench).as_deref(), Some("teatea"));
    choose(&mut bench, EditCommand::Undo);
    assert_eq!(written(&bench).as_deref(), Some("tea"));
    choose(&mut bench, EditCommand::Redo);
    assert_eq!(written(&bench).as_deref(), Some("teatea"));

    let for_a_page = |request: &EngineRequest| matches!(request, EngineRequest::Edit { .. });
    assert!(!bench.take_requests().iter().any(for_a_page));
}

#[test]
fn a_character_picked_in_a_palette_of_the_system_goes_where_the_keyboard_is() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    bench.take_inputs();
    let pick = |bench: &mut Bench| {
        bench.desk.report(SystemEvent::TextChosen("☀️".into()));
        bench.settle();
    };
    pick(&mut bench);
    let text = "☀️".to_owned();
    assert_eq!(bench.take_inputs(), [PageInput::Commit { text }]);

    open_command_bar(&mut bench);
    bench.settle();
    pick(&mut bench);
    assert_eq!(written(&bench).as_deref(), Some("☀️"));
    assert!(bench.take_inputs().is_empty());
}
