use crate::support::{RED, quad_filled};
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button};

fn toolbar(shown: &bool) -> Element<()> {
    let action = |name: &'static str| {
        row()
            .key(name)
            .label(name)
            .square(30.0)
            .tooltip(format!("{name} explained"))
            .on_click(())
    };
    let actions = ["Back", "Forward"].map(action);
    row()
        .align(Align::Start)
        .children(actions.into_iter().filter(|_| *shown))
}

fn screen() -> Harness<bool, ()> {
    Harness::new(true, toolbar)
}

#[test]
fn a_tooltip_shows_after_the_pointer_rests() {
    let mut screen = screen();
    screen.hover(button("Back"));
    screen.advance(300.0);
    assert_eq!(screen.tooltip(), None);
    let before = screen.scene().commands.len();
    screen.advance(400.0);
    assert_eq!(screen.tooltip(), Some("Back explained"));
    assert!(screen.scene().commands.len() > before, "it is painted");
    assert!(screen.is_idle());
}

#[test]
fn a_tooltip_goes_away_with_the_pointer() {
    let mut screen = screen();
    screen.hover(button("Back"));
    screen.advance(1000.0);
    screen.leave();
    assert_eq!(screen.tooltip(), None);
}

#[test]
fn a_press_hides_the_tooltip_until_the_pointer_comes_back() {
    let mut screen = screen();
    screen.hover(button("Back"));
    screen.advance(1000.0);
    screen.click(button("Back"));
    screen.advance(5000.0);
    assert_eq!(screen.tooltip(), None);
    screen.leave();
    screen.advance(5000.0);
    screen.hover(button("Back"));
    screen.advance(1000.0);
    assert_eq!(screen.tooltip(), Some("Back explained"));
}

#[test]
fn going_to_the_next_button_shows_its_tooltip_at_once() {
    let mut screen = screen();
    screen.hover(button("Back"));
    screen.advance(1000.0);
    screen.hover(button("Forward"));
    assert_eq!(screen.tooltip(), Some("Forward explained"));
}

#[test]
fn a_tooltip_disappears_with_its_element() {
    let mut screen = screen();
    screen.hover(button("Back"));
    screen.advance(1000.0);
    screen.set(|shown| *shown = false);
    assert_eq!(screen.tooltip(), None);
}

#[test]
fn the_look_of_tooltips_can_be_changed() {
    let mut screen = screen();
    screen.ui().set_tooltip_view(|words| {
        row()
            .fill(RED)
            .size(100.0, 20.0)
            .child(text(words.to_owned()))
    });
    screen.hover(button("Forward"));
    screen.advance(1000.0);
    let bubble = quad_filled(screen.scene(), RED).unwrap();
    // Below the button and centred, but for the edge of the window.
    assert!(bubble.rect.y >= 30.0 && bubble.rect.x >= 0.0, "{bubble:?}");
}

#[test]
fn the_keyboard_shows_tooltips_too() {
    let mut screen = screen();
    screen.press_key(Key::Tab);
    screen.advance(600.0);
    assert_eq!(screen.tooltip(), Some("Back explained"));
    screen.press_key(Key::Tab);
    screen.refresh();
    assert_eq!(screen.tooltip(), Some("Forward explained"));
    screen.ui().clear_focus();
    screen.refresh();
    assert_eq!(screen.tooltip(), None);
}

#[test]
fn focus_given_by_a_press_explains_nothing() {
    let mut screen = screen();
    screen.click(button("Back"));
    screen.leave();
    screen.advance(1000.0);
    assert_eq!(screen.tooltip(), None);
}

#[test]
fn an_open_menu_hides_the_tooltip_of_its_button() {
    let mut screen = Harness::<(), ()>::of(|| {
        let menu = || row().child("Pin").focusable();
        column().child(
            row()
                .label("File")
                .tooltip("Files")
                .size(50.0, 20.0)
                .popup(menu),
        )
    });
    screen.click(button("File"));
    screen.leave();
    screen.advance(1000.0);
    screen.hover(button("File"));
    screen.advance(1000.0);
    assert!(screen.exists("Pin"));
    assert_eq!(screen.tooltip(), None);
}

/// A page as large as the window, that explains what the pointer is on.
fn page(words: Option<&'static str>) -> Element<()> {
    let page = page_surface(1).key("page").size(400.0, 300.0);
    let page = page.when_some(words, Element::tooltip);
    row().align(Align::Start).child(page)
}

#[test]
fn the_tooltip_of_a_page_shows_next_to_the_pointer() {
    let mut screen = Harness::new(None, |words| page(*words));
    screen
        .ui()
        .set_tooltip_view(|_| row().size(60.0, 20.0).fill(RED));
    screen.move_pointer(100.0, 50.0);
    screen.set(|words| *words = Some("A comic strip"));
    screen.move_pointer(110.0, 52.0);
    screen.advance(1_000.0);
    assert_eq!(screen.tooltip(), Some("A comic strip"));
    let shown = quad_filled(screen.scene(), RED).unwrap().rect;
    assert!(
        (shown.x + shown.width / 2.0 - 110.0).abs() < 1.0,
        "{shown:?}"
    );
    assert!((52.0..90.0).contains(&shown.y), "{shown:?}");
    screen.move_pointer(140.0, 60.0);
    screen.refresh();
    let later = quad_filled(screen.scene(), RED).unwrap().rect;
    assert_eq!(later, shown, "it does not run after the pointer");
}

#[test]
fn the_tooltip_of_a_page_changes_with_what_is_under_the_pointer() {
    let mut screen = Harness::new(Some("First"), |words| page(*words));
    screen.move_pointer(100.0, 50.0);
    screen.advance(1_000.0);
    screen.move_pointer(300.0, 200.0);
    screen.set(|words| *words = Some("Second"));
    screen.refresh();
    assert_eq!(screen.tooltip(), Some("Second"));
    screen.set(|words| *words = None);
    assert_eq!(screen.tooltip(), None);
}
