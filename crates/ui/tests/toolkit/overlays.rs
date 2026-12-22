//! Menus, lists of choices, popovers and dialogs.

use crate::support::quad_filled;
use solstice_ui::controls::{
    ButtonLook, MenuItem, Tokens, button, dialog, icon_button, menu, popover, select, text_input,
};
use solstice_ui::gallery;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button as named, label, role};

fn tokens() -> Tokens {
    gallery::dark()
}

fn space_menu() -> Element<&'static str> {
    let folders = || vec![MenuItem::new("Work", "work"), MenuItem::new("Home", "home")];
    let items = [
        MenuItem::heading("Tab"),
        MenuItem::new("Copy link", "copy")
            .icon("link")
            .keys("Ctrl+Shift+C"),
        MenuItem::new("Mute", "mute").checked(true),
        MenuItem::submenu("Move to", folders).icon("folder"),
        MenuItem::separator(),
        MenuItem::new("Restore", "restore").disabled(true),
        MenuItem::new("Close", "close").danger(),
    ];
    menu(&tokens(), items)
}

fn menu_screen() -> Harness<(), &'static str> {
    Harness::of(|| {
        let more = icon_button(&tokens(), "dots", "More").popup(space_menu);
        column().align(Align::Start).padding(20.0).child(more)
    })
}

#[test]
fn a_menu_can_be_read() {
    let mut screen = menu_screen();
    screen.click(named("More"));
    let expected = "\
Button \"More\" open
  Menu focused
    Heading \"Tab\"
    MenuItem \"Copy link\"
    MenuItemCheckBox \"Mute\" on
    MenuItem \"Move to\" closed
    MenuItem \"Restore\" disabled
    MenuItem \"Close\"
";
    assert_eq!(screen.dump(), expected);
    assert_eq!(
        screen.find("Copy link").description.as_deref(),
        Some("Ctrl+Shift+C")
    );
}

#[test]
fn a_menu_works_without_a_mouse() {
    let mut screen = menu_screen();
    screen.press_key(Key::Tab);
    screen.press_key(Key::Enter);
    screen.type_text("mo");
    screen.press_key(Key::ArrowRight);
    screen.press_key(Key::ArrowDown);
    screen.press_key(Key::Enter);
    assert_eq!(screen.messages(), ["home"]);
    assert!(!screen.exists(role(Role::Menu)));
    assert!(screen.is_focused(named("More")));
}

#[test]
fn the_words_of_a_menu_are_aligned() {
    let mut screen = menu_screen();
    screen.click(named("More"));
    screen.settle();
    let runs: Vec<_> = crate::support::runs(screen.scene())
        .iter()
        .filter_map(|run| Some(run.glyphs.first()?.x))
        .collect();
    let starts = runs.iter().filter(|x| (**x - runs[1]).abs() <= 1).count();
    assert!(starts >= 5, "{runs:?}");
}

#[test]
fn a_menu_taller_than_the_window_scrolls() {
    let mut screen = Harness::of(|| {
        let names = (0..40).map(|rank| MenuItem::new(format!("Item {rank}"), rank));
        let items = move || menu(&tokens(), names.clone().collect::<Vec<_>>());
        column()
            .align(Align::Start)
            .child(icon_button(&tokens(), "dots", "More").popup(items))
    })
    .size(400.0, 300.0);
    screen.click(named("More"));
    let bounds = screen.bounds(role(Role::Menu));
    assert!(bounds.y >= 0.0 && bounds.bottom() <= 300.0, "{bounds:?}");
    screen.press_key(Key::End);
    screen.settle();
    assert!(screen.find("Item 39").visible);
    screen.click("Item 39");
    assert_eq!(screen.messages(), [39]);
}

fn engines(chosen: Option<usize>) -> Harness<Option<usize>, usize> {
    let view = |chosen: &Option<usize>| {
        let choices = ["Ant", "Bee", "Cicada"].into_iter().zip(0..);
        let engine = select(&tokens(), "Search with", choices, *chosen, "Pick one");
        column()
            .align(Align::Start)
            .padding(20.0)
            .child(engine.width(200.0))
    };
    Harness::new(chosen, view).on_message(|chosen, rank| *chosen = Some(rank))
}

#[test]
fn a_select_shows_what_is_chosen_and_changes_it() {
    let mut screen = engines(None);
    assert!(screen.dump().contains("Search with"));
    screen.click("Search with");
    screen.settle();
    let (field, list) = (
        screen.bounds("Search with"),
        screen.bounds(role(Role::ListBox)),
    );
    assert!((field.width - list.width).abs() < 0.01 && list.y > field.bottom());
    screen.click("Bee");
    assert_eq!(*screen.state(), Some(1));
    assert_eq!(screen.find("Search with").value.as_deref(), Some("Bee"));
}

#[test]
fn a_select_opens_on_the_current_choice() {
    let mut screen = engines(Some(1));
    screen.press_key(Key::Tab);
    screen.press_key(Key::ArrowDown);
    assert!(screen.is_focused("Bee"));
    assert!(screen.find("Bee").selected);
    screen.press_key(Key::ArrowDown);
    screen.press_key(Key::Enter);
    assert_eq!(*screen.state(), Some(2));
    assert!(screen.is_focused("Search with"));
}

#[test]
fn a_popover_can_hold_a_field() {
    let mut screen = Harness::<String, String>::new(String::new(), |name| {
        let name = name.clone();
        let content = move || {
            let field = text_field(name.clone()).on_change(|text| text);
            popover(&tokens()).child(text_input(&tokens(), "Name", field))
        };
        let rename = button(&tokens(), ButtonLook::Plain, "Rename").popup(content);
        column().align(Align::Start).child(rename)
    })
    .on_message(|name, text| *name = text);
    screen.press_key(Key::Tab);
    screen.press_key(Key::Enter);
    screen.click("Name");
    screen.type_text("a b");
    assert_eq!(screen.state(), "a b");
    screen.press_key(Key::Escape);
    assert!(!screen.exists("Name"));
    assert!(screen.is_focused(named("Rename")));
}

#[derive(Default)]
struct Page {
    asking: bool,
    deleted: bool,
}

fn confirmation(page: &Page) -> Element<&'static str> {
    let ask = button(&tokens(), ButtonLook::Plain, "Delete…").on_click("ask");
    let question = page.asking.then(|| {
        dialog(&tokens(), "Delete this space?", "cancel")
            .body(text("Its 12 tabs will be archived."))
            .action(button(&tokens(), ButtonLook::Plain, "Keep").on_click("cancel"))
            .action(button(&tokens(), ButtonLook::Danger, "Delete").on_click("delete"))
            .element()
    });
    column().align(Align::Start).child(ask).children(question)
}

fn page() -> Harness<Page, &'static str> {
    Harness::new(Page::default(), confirmation).on_message(|page, message| match message {
        "ask" => page.asking = true,
        answer => {
            page.asking = false;
            page.deleted |= answer == "delete";
        }
    })
}

#[test]
fn a_dialog_keeps_the_focus_until_it_is_answered() {
    let mut screen = page();
    screen.press_key(Key::Tab);
    screen.press_key(Key::Enter);
    screen.settle();
    assert!(screen.is_focused("Keep"));
    screen.press_key(Key::Tab);
    assert!(screen.is_focused("Delete"));
    screen.press_key(Key::Tab);
    assert!(screen.is_focused("Keep"));
    assert!(screen.exists(label("Its 12 tabs will be archived.")));
    screen.press_key(Key::Escape);
    assert!(!screen.state().asking && !screen.state().deleted);
    assert!(screen.is_focused("Delete…"));
}

#[test]
fn a_press_outside_a_dialog_reaches_nothing_else() {
    let mut screen = page();
    let ask = screen.bounds("Delete…");
    screen.click("Delete…");
    screen.click(role(Role::Heading));
    assert!(screen.state().asking, "inside");
    screen.click_at(ask.x + 5.0, ask.y + 5.0);
    assert_eq!(screen.messages(), ["ask", "cancel"]);
}

#[test]
fn a_dialog_fades_away() {
    let mut screen = page();
    screen.click("Delete…");
    screen.settle();
    let card = screen.bounds(role(Role::Dialog));
    assert!((card.center()[0] - 400.0).abs() < 1.0 && (card.center()[1] - 300.0).abs() < 1.0);
    screen.click("Delete");
    assert!(screen.state().deleted);
    screen.advance(30.0);
    let scrim = tokens().colors.scrim;
    assert!(quad_filled(screen.scene(), scrim).is_some() && !screen.exists(role(Role::Dialog)));
    screen.settle();
    assert!(quad_filled(screen.scene(), scrim).is_none());
}

#[test]
fn a_dialog_fits_in_a_small_window() {
    let view = || {
        let lines = (0..50).map(|line| text(format!("Line {line}")).key(line));
        let body = column().children(lines);
        let close = button(&tokens(), ButtonLook::Primary, "Close").on_click(());
        dialog(&tokens(), "Licences", ())
            .body(body)
            .action(close)
            .element()
    };
    let mut screen = Harness::of(move || column().child(view())).size(300.0, 240.0);
    screen.settle();
    let card = screen.bounds(role(Role::Dialog));
    assert!(
        card.x >= 0.0 && card.right() <= 300.0 && card.bottom() <= 240.0,
        "{card:?}"
    );
    assert!(screen.find("Close").visible);
}
