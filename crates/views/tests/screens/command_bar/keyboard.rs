//! Everything can be done from the keyboard.

use super::{CommandBarMode, Disposition, bar, highlighted, submit, typed};
use crate::support::{read_out, screen};
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_ui::prelude::{Key, Modifiers, Role};
use solstice_ui::testing::role;

#[test]
fn what_is_typed_becomes_the_text_of_the_bar() {
    let mut screen = screen(bar(CommandBarMode::NewTab));
    screen.type_text("sun");
    let texts = screen.state().window().command_bar();
    assert_eq!(texts.map(|bar| bar.text.as_str()), Some("sun"));
}

#[test]
fn the_arrows_move_the_highlight() {
    let mut screen = screen(typed(bar(CommandBarMode::NewTab), "sol"));
    let first = highlighted(&screen);
    screen.press_key(Key::ArrowDown);
    let second = highlighted(&screen);
    assert_ne!(first, second);
    screen.press_key(Key::ArrowUp);
    assert_eq!(highlighted(&screen), first);
}

#[test]
fn tab_goes_to_the_next_row_and_back_with_shift() {
    let mut screen = screen(typed(bar(CommandBarMode::NewTab), "lake"));
    screen.press_key(Key::Tab);
    screen.press_key((Modifiers::SHIFT, Key::Tab));
    assert_eq!(
        screen.messages(),
        [
            CommandBarCommand::SelectNext.into(),
            CommandBarCommand::SelectPrevious.into()
        ]
    );
}

#[test]
fn tab_picks_the_engine_whose_keyword_is_typed() {
    let mut screen = screen(typed(bar(CommandBarMode::NewTab), "w"));
    screen.press_key(Key::Tab);
    assert_eq!(screen.messages(), [CommandBarCommand::PickEngine.into()]);
}

#[test]
fn backspace_in_an_empty_field_puts_the_engine_away() {
    let mut browser = typed(bar(CommandBarMode::NewTab), "w");
    browser.send(CommandBarCommand::PickEngine);
    let mut screen = screen(browser);
    screen.type_text("a");
    screen.press_key(Key::Backspace);
    screen.take_messages();
    screen.press_key(Key::Backspace);
    assert_eq!(screen.messages(), [CommandBarCommand::DropEngine.into()]);
}

#[test]
fn enter_opens_the_highlighted_row_where_the_mode_wants_it() {
    for (mode, disposition) in [
        (CommandBarMode::NewTab, Disposition::NewTab),
        (CommandBarMode::EditAddress, Disposition::Current),
        (CommandBarMode::AddSplit, Disposition::Split),
    ] {
        let mut screen = screen(typed(bar(mode), "sun.example"));
        screen.press_key(Key::Enter);
        assert_eq!(screen.messages(), [submit(None, disposition)]);
    }
}

#[test]
fn a_key_held_with_enter_opens_the_row_elsewhere() {
    for (held, disposition) in [
        (Modifiers::CONTROL, Disposition::BackgroundTab),
        (Modifiers::SHIFT, Disposition::Split),
        (Modifiers::ALT, Disposition::NewTab),
    ] {
        let mut screen = screen(typed(bar(CommandBarMode::EditAddress), "sun.example"));
        screen.press_key((held, Key::Enter));
        assert_eq!(screen.messages(), [submit(None, disposition)]);
    }
}

#[test]
fn escape_closes_the_bar() {
    let mut screen = screen(bar(CommandBarMode::NewTab));
    screen.press_key(Key::Escape);
    assert_eq!(screen.messages(), [CommandBarCommand::Close.into()]);
    assert!(!screen.exists(role(Role::Dialog)));
}

#[test]
fn shift_and_delete_forget_a_page_of_the_history() {
    let mut browser = typed(bar(CommandBarMode::NewTab), "sol");
    let rows = &browser.window().command_bar().expect("a bar").suggestions;
    let at = rows
        .iter()
        .position(|row| row.title == "Solstice at the lake");
    let at = at.expect("the visited page");
    browser.send(CommandBarCommand::Select(at));
    let mut screen = screen(browser);
    screen.press_key((Modifiers::SHIFT, Key::Delete));
    assert_eq!(screen.messages(), [CommandBarCommand::Forget(at).into()]);
}

#[test]
fn a_screen_reader_says_the_suggestion_the_arrows_come_to() {
    let mut screen = screen(typed(bar(CommandBarMode::NewTab), "sol"));
    let field = read_out(&mut screen);
    screen.press_key(Key::ArrowDown);
    assert_eq!(Some(read_out(&mut screen)), highlighted(&screen));
    screen.press_key(Key::ArrowUp);
    assert_eq!(
        read_out(&mut screen),
        field,
        "what is typed is the first choice"
    );
}
