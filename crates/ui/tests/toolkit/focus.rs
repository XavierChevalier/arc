use proptest::prelude::*;
use solstice_ui::FocusMove;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button, key};

type Msg = &'static str;

fn action(name: &'static str) -> Element<Msg> {
    row().key(name).label(name).height(20.0).on_click(name)
}

fn focused<S>(screen: &Harness<S, Msg>) -> String {
    screen.focused().map(|found| found.name).unwrap_or_default()
}

const TAB_BACK: (Modifiers, Key) = (Modifiers::SHIFT, Key::Tab);

#[test]
fn tab_goes_through_the_controls_in_reading_order_and_around() {
    let mut screen = Harness::of(|| {
        column()
            .child(action("A"))
            .child(
                row()
                    .child(action("B").layer(3))
                    .child(action("off").disabled(true)),
            )
            .child(action("aside").skip_tab(true))
            .child(action("C"))
    });
    let mut visited = Vec::new();
    for _ in 0..4 {
        screen.press_key(Key::Tab);
        visited.push(focused(&screen));
    }
    assert_eq!(visited, ["A", "B", "C", "A"]);
    screen.press_key(TAB_BACK);
    assert_eq!(focused(&screen), "C");
}

#[test]
fn pressing_a_button_leaves_the_focus_where_it_is() {
    let mut screen = Harness::of(|| {
        column()
            .child(row().label("Field").height(20.0).focusable())
            .child(action("Bold"))
    });
    screen.click("Field");
    screen.click(button("Bold"));
    assert_eq!(focused(&screen), "Field");
}

#[test]
fn focus_messages_tell_who_gains_and_who_loses() {
    let field = |name: &'static str, gained: Msg, lost: Msg| {
        row()
            .label(name)
            .height(20.0)
            .focusable()
            .on_focus(gained, lost)
    };
    let mut screen = Harness::of(move || {
        column()
            .child(field("A", "+a", "-a"))
            .child(field("B", "+b", "-b"))
    });
    screen.click("A");
    screen.click("B");
    let response = screen.ui().clear_focus();
    assert_eq!(screen.messages(), ["+a", "-a", "+b"]);
    assert_eq!(response.messages, ["-b"]);
}

fn with_dialog(open: &bool) -> Element<Msg> {
    let dialog = column()
        .key("dialog")
        .role(Role::Dialog)
        .label("Rename")
        .focus_trap()
        .layer(10)
        .child(action("Cancel"))
        .child(action("Save").autofocus());
    column()
        .child(action("Open"))
        .child(action("Other"))
        .children(open.then_some(dialog))
}

#[test]
fn a_dialog_takes_the_focus_keeps_it_and_gives_it_back() {
    let mut screen = Harness::new(false, with_dialog);
    screen.press_key(Key::Tab);
    assert_eq!(focused(&screen), "Open");

    screen.set(|open| *open = true);
    assert_eq!(focused(&screen), "Save");
    screen.press_key(Key::Tab);
    assert_eq!(focused(&screen), "Cancel");
    screen.press_key(Key::Tab);
    assert_eq!(focused(&screen), "Save");

    screen.set(|open| *open = false);
    assert_eq!(focused(&screen), "Open");
}

#[test]
fn a_field_pressed_while_a_menu_is_open_gets_the_focus_when_it_closes() {
    let mut screen = Harness::new(true, |open: &bool| {
        let menu = column()
            .key("menu")
            .focus_trap()
            .layer(1)
            .on_press_outside("close")
            .child(action("Item"));
        let field = |name| row().key(name).label(name).height(20.0).focusable();
        column()
            .padding_top(100.0)
            .child(field("First"))
            .child(field("Second"))
            .children(open.then_some(menu))
    })
    .on_message(|open, message| *open &= message != "close");
    assert_eq!(focused(&screen), "Item");
    screen.click("Second");
    assert_eq!(focused(&screen), "Second");
}

#[test]
fn dialogs_give_the_focus_back_in_order_even_if_closed_together() {
    let nested = |depth: &u8| -> Element<Msg> {
        let dialogs = (1..=*depth).map(|level| {
            column()
                .key(("dialog", u64::from(level)))
                .focus_trap()
                .layer(i16::from(level))
                .child(action(if level == 1 { "First" } else { "Second" }))
        });
        column().child(action("Base")).children(dialogs)
    };
    let mut screen = Harness::new(0, nested);
    screen.press_key(Key::Tab);
    screen.set(|depth| *depth = 1);
    screen.set(|depth| *depth = 2);
    assert_eq!(focused(&screen), "Second");
    screen.set(|depth| *depth = 1);
    assert_eq!(focused(&screen), "First");
    screen.set(|depth| *depth = 2);
    screen.set(|depth| *depth = 0);
    assert_eq!(focused(&screen), "Base");
}

#[test]
fn an_element_that_wants_the_focus_takes_it_only_when_it_appears() {
    let mut screen = Harness::new(false, |shown: &bool| {
        let field = action("Search").autofocus();
        column().child(action("A")).children(shown.then_some(field))
    });
    screen.set(|shown| *shown = true);
    assert_eq!(focused(&screen), "Search");
    screen.press_key(Key::Tab);
    screen.refresh();
    assert_eq!(focused(&screen), "A");
}

#[test]
fn the_application_can_choose_the_focus_even_before_the_element_exists() {
    let mut screen = Harness::new(false, |shown: &bool| {
        column()
            .child(action("A"))
            .children(shown.then_some(action("Late")))
    });
    screen.request_focus("A");
    assert_eq!(focused(&screen), "A");
    screen.request_focus("Late");
    assert_eq!(focused(&screen), "A");
    screen.set(|shown| *shown = true);
    assert_eq!(focused(&screen), "Late");
}

#[test]
fn focus_is_lost_with_the_element() {
    let mut screen = Harness::new(true, |shown: &bool| {
        column()
            .child(action("A"))
            .children(shown.then_some(action("B").on_focus("+", "-")))
    });
    screen.request_focus("B");
    screen.set(|shown| *shown = false);
    assert!(screen.focused().is_none());
    assert_eq!(screen.messages(), ["+", "-"]);
}

#[test]
fn the_shell_can_move_the_focus() {
    let mut screen = Harness::of(|| column().child(action("A")).child(action("B")));
    let response = screen.ui().move_focus(FocusMove::Previous);
    assert!(response.consumed);
    screen.refresh();
    assert!(screen.is_focused(key("B")));
}

#[test]
fn the_shell_can_take_the_keyboard_to_a_part_of_the_view() {
    let part = |name: &'static str, first: &'static str| {
        let hidden = action(first).key("skipped").skip_tab(true);
        column().key(name).child(hidden).child(action(first))
    };
    let view = move || column().child(part("one", "A")).child(part("two", "B"));
    let mut screen = Harness::of(view);
    assert!(!screen.ui().holds_focus("two"));
    assert!(screen.ui().enter("two").consumed);
    screen.refresh();
    assert!(screen.is_focused(key("B")));
    assert!(screen.ui().holds_focus("two") && !screen.ui().holds_focus("one"));
    assert!(!screen.ui().enter("nowhere").consumed);
    assert!(screen.is_focused(key("B")));
}

#[test]
fn a_part_with_a_choice_is_entered_there() {
    let mut screen = Harness::of(|| {
        let rows = [action("A"), action("B").selected(true), action("C")];
        column().key("part").children(rows)
    });
    assert!(screen.ui().enter("part").consumed);
    screen.refresh();
    assert!(screen.is_focused(key("B")));
}

#[test]
fn an_open_dialog_keeps_the_keyboard() {
    let mut screen = Harness::of(|| {
        let page = column().key("page").child(action("A"));
        let dialog = column().focus_trap().child(action("Yes"));
        column().child(page).child(dialog)
    });
    assert!(!screen.ui().enter("page").consumed);
    screen.refresh();
    assert!(screen.is_focused(key("Yes")));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn going_forward_then_back_returns_to_the_start(
        disabled in prop::collection::vec(any::<bool>(), 1..8),
        steps in 1_usize..12,
    ) {
        prop_assume!(disabled.contains(&false));
        let view = move || {
            let rows = disabled.iter().zip(0_u64..);
            let rows = rows.map(|(off, id)| action("row").key(("row", id)).disabled(*off));
            column().children(rows)
        };
        let mut screen = Harness::of(view);
        screen.press_key(Key::Tab);
        let start = screen.focused().unwrap().id;
        for _ in 0..steps {
            screen.press_key(Key::Tab);
            prop_assert!(!screen.focused().unwrap().disabled);
        }
        for _ in 0..steps {
            screen.press_key(TAB_BACK);
        }
        prop_assert_eq!(screen.focused().unwrap().id, start);
    }
}
