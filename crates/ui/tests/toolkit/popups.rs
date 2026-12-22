//! Menus and popovers that open and close on their own.

use crate::support::{BLUE, GREEN, RED, quad_filled, runs};
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button, key, label, role};
use solstice_ui::{Input, PointerButton};

pub(crate) type Msg = &'static str;

fn item(name: &'static str) -> Element<Msg> {
    row()
        .key(name)
        .role(Role::MenuItem)
        .size(120.0, 20.0)
        .focus_on_hover()
        .when_focused(|s| s.fill(GREEN))
        .child(name)
}

pub(crate) fn choice(name: &'static str) -> Element<Msg> {
    item(name).on_click(name).dismisses()
}

pub(crate) fn menu(items: impl IntoIterator<Item = Element<Msg>>) -> Element<Msg> {
    column()
        .role(Role::Menu)
        .fill(BLUE)
        .arrow_keys(ArrowKeys::VERTICAL)
        .children(items)
}

fn file_menu() -> Element<Msg> {
    let export = item("Export").submenu(|| menu([choice("As image"), choice("As text")]));
    menu([
        choice("Open"),
        choice("Save"),
        export,
        choice("Share"),
        choice("Close").disabled(true),
    ])
}

/// A button with a menu at the top left, another button far on the right.
fn view() -> Element<Msg> {
    let file = row()
        .key("file")
        .label("File")
        .size(80.0, 20.0)
        .when_open(|s| s.fill(RED))
        .color(RED)
        .popup(file_menu);
    let tab = row()
        .key("tab")
        .size(200.0, 20.0)
        .child("Tab")
        .on_click("tab");
    let tab = tab.context_menu(|| menu([choice("Pin"), choice("Mute")]));
    let other = row()
        .label("Other")
        .size(80.0, 20.0)
        .margin_left(300.0)
        .on_click("other");
    let head = row().children([file, other]);
    column()
        .color(BLUE)
        .child(head)
        .child(tab.margin_top(200.0))
}

pub(crate) fn screen() -> Harness<(), Msg> {
    Harness::of(view)
}

pub(crate) fn is_open(screen: &Harness<(), Msg>) -> bool {
    screen.exists(role(Role::Menu))
}

#[test]
fn a_menu_opens_under_its_button_and_closes_after_a_choice() {
    let mut screen = screen();
    assert!(!is_open(&screen));
    screen.click(button("File"));
    let menu = screen.bounds(role(Role::Menu));
    assert!(
        (menu.x - 8.0).abs() < 0.01 && (menu.y - 26.0).abs() < 0.01,
        "{menu:?}"
    );
    assert!(
        quad_filled(screen.scene(), RED).is_some(),
        "the button looks open"
    );
    screen.click("Save");
    assert_eq!(screen.messages(), ["Save"]);
    assert!(!is_open(&screen));
}

#[test]
fn the_button_of_a_menu_closes_it_too() {
    let mut screen = screen();
    screen.click(button("File"));
    screen.click_at(10.0, 10.0);
    assert!(!is_open(&screen));
    screen.click(button("File"));
    assert!(is_open(&screen));
}

#[test]
fn pressing_elsewhere_only_closes_the_menu() {
    let mut screen = screen();
    screen.click(button("File"));
    screen.click("Other");
    assert!(!is_open(&screen));
    assert_eq!(screen.messages(), [] as [Msg; 0]);
    screen.click("Other");
    assert_eq!(screen.messages(), ["other"]);
}

#[test]
fn a_popover_does_not_eat_the_press_that_closes_it() {
    let mut screen = Harness::of(|| {
        let trigger = row()
            .label("Info")
            .size(50.0, 20.0)
            .popup(|| row().child("words"));
        let other = row()
            .label("Other")
            .size(50.0, 20.0)
            .margin_left(300.0)
            .on_click("other");
        column().child(row().child(trigger).child(other))
    });
    screen.click(button("Info"));
    assert!(screen.exists(label("words")));
    screen.click("Other");
    assert_eq!(screen.messages(), ["other"]);
    assert!(!screen.exists(label("words")));
}

#[test]
fn touching_a_menu_is_not_touching_its_button() {
    let mut screen = Harness::of(|| {
        let menu = || menu([choice("Pin")]);
        let row_with_menu = row()
            .key("row")
            .size(100.0, 20.0)
            .on_click("row")
            .on_hover("in", "out");
        column().child(row_with_menu.context_menu(menu))
    });
    screen.secondary_click(key("row"));
    screen.take_messages();
    screen.click("Pin");
    assert_eq!(screen.messages(), ["out", "Pin"]);
}

#[test]
fn the_keyboard_opens_a_menu_on_its_first_item() {
    let mut screen = screen();
    screen.press_key(Key::Tab);
    screen.press_key(Key::Enter);
    assert!(screen.is_focused("Open"));
    screen.press_key(Key::ArrowDown);
    screen.press_key(Key::ArrowDown);
    screen.press_key(Key::ArrowDown);
    assert!(screen.is_focused("Share"));
    screen.press_key(Key::ArrowDown);
    assert!(
        screen.is_focused("Open"),
        "around, without the disabled item"
    );
    screen.press_key(Key::End);
    screen.press_key(Key::Enter);
    assert_eq!(screen.messages(), ["Share"]);
    assert!(screen.is_focused(button("File")), "the focus comes back");
}

#[test]
fn letters_find_an_item() {
    let mut screen = screen();
    screen.click(button("File"));
    screen.type_text("s");
    assert!(screen.is_focused("Save"));
    screen.advance(1000.0);
    screen.type_text("s");
    assert!(screen.is_focused("Share"));
    screen.advance(1000.0);
    screen.type_text("sa");
    assert!(screen.is_focused("Save"));
}

#[test]
fn a_menu_opened_with_the_pointer_points_at_nothing_yet() {
    let mut screen = screen();
    screen.click(button("File"));
    assert!(quad_filled(screen.scene(), GREEN).is_none());
    screen.hover("Save");
    assert!(screen.is_focused("Save"));
    assert!(quad_filled(screen.scene(), GREEN).is_some());
    screen.move_pointer(500.0, 500.0);
    assert!(
        quad_filled(screen.scene(), GREEN).is_none(),
        "the pointer went away"
    );
}

#[test]
fn a_menu_stays_inside_the_window() {
    let mut screen = Harness::of(|| {
        let far = row()
            .label("Far")
            .size(50.0, 20.0)
            .margin_left(740.0)
            .margin_top(570.0);
        row().align(Align::Start).child(far.popup(file_menu))
    });
    screen.click(button("Far"));
    let menu = screen.bounds(role(Role::Menu));
    assert!(menu.right() <= 800.0 && menu.bottom() <= 570.0, "{menu:?}");
}

#[test]
fn a_menu_has_the_text_of_the_view_not_of_its_button() {
    let mut screen = screen();
    screen.click(button("File"));
    let words: Vec<_> = runs(screen.scene()).iter().map(|run| run.color).collect();
    assert!(words.iter().all(|color| *color != RED), "{words:?}");
}

#[test]
fn losing_the_window_or_the_button_closes_the_menu() {
    let mut screen = screen();
    screen.click(button("File"));
    screen.input(Input::WindowFocused(false));
    assert!(!is_open(&screen));

    let mut screen = Harness::<_, Msg>::new(true, |shown: &bool| {
        let file = row().label("File").size(50.0, 20.0).popup(file_menu);
        column().children(shown.then_some(file))
    });
    screen.click(button("File"));
    screen.set(|shown| *shown = false);
    screen.set(|shown| *shown = true);
    assert!(!screen.exists(role(Role::Menu)));
}

#[test]
fn a_choice_can_be_made_in_a_single_gesture() {
    let mut screen = screen();
    screen.hover(button("File"));
    screen.press_button(PointerButton::Primary);
    screen.hover("Save");
    screen.release_button(PointerButton::Primary);
    assert_eq!(screen.messages(), ["Save"]);
}

#[test]
fn a_closing_menu_plays_its_exit() {
    let mut screen = Harness::<_, Msg>::of(|| {
        let menu = || menu([choice("Pin")]).presence(Presence::fade(), motion::PANELS);
        column().child(row().label("File").size(50.0, 20.0).popup(menu))
    });
    screen.click(button("File"));
    screen.advance(40.0);
    assert!(!screen.is_idle());
    screen.settle();
    screen.press_key(Key::Escape);
    screen.advance(40.0);
    assert!(!is_open(&screen) && quad_filled(screen.scene(), BLUE).is_some());
    screen.settle();
    assert!(quad_filled(screen.scene(), BLUE).is_none());
}

#[test]
fn the_application_can_open_and_close_a_popup() {
    let mut screen = screen();
    screen.ui().open_popup("file");
    screen.refresh();
    assert!(screen.is_focused("Open"));
    screen.ui().close_popups();
    screen.refresh();
    assert!(!is_open(&screen));
}

/// The application may also decide by itself when something shows, as for a dialog.
#[test]
fn pressing_the_button_of_a_controlled_popover_does_not_reopen_it() {
    let mut screen = Harness::new(false, |open: &bool| {
        let popover = row().key("popover").size(50.0, 50.0).fill(BLUE).anchored(
            Side::Below,
            Align::Start,
            4.0,
        );
        let popover = popover.on_press_outside("outside");
        let trigger = row().label("More").size(50.0, 20.0).on_click("toggle");
        column()
            .align(Align::Start)
            .child(trigger.children(open.then_some(popover)))
    })
    .on_message(|open, message| match message {
        "toggle" => *open = !*open,
        _ => *open = false,
    });
    screen.click_at(10.0, 10.0);
    assert!(*screen.state());
    screen.click(key("popover"));
    assert!(*screen.state(), "its content is not its button");
    screen.click_at(10.0, 10.0);
    assert!(!*screen.state());
}

#[test]
fn a_menu_that_opens_under_the_pointer_does_not_choose_at_once() {
    let mut screen = Harness::of(|| {
        let items = || menu(["A", "B", "C", "D", "E", "F"].map(choice));
        column()
            .align(Align::Start)
            .child(row().label("File").size(50.0, 20.0).popup(items))
    })
    .size(200.0, 100.0);
    screen.click(button("File"));
    assert!(is_open(&screen));
    assert_eq!(screen.messages(), [] as [Msg; 0]);
}

#[test]
fn tab_goes_from_item_to_item_and_never_to_the_menu_itself() {
    let mut screen = screen();
    screen.click(button("File"));
    assert!(screen.is_focused(role(Role::Menu)), "nothing is chosen yet");
    for expected in ["Open", "Save", "Export", "Share", "Open"] {
        screen.press_key(Key::Tab);
        assert!(screen.is_focused(expected), "{expected}");
    }
}
