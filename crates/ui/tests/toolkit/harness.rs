//! The harness is a tool: what matters is that it fails when it should, and says why.

use solstice_ui::SurfaceEvent;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button, key, label, role};
use std::panic::{AssertUnwindSafe, catch_unwind};

fn counter(count: &i32) -> Element<i32> {
    column()
        .child(text(format!("Count: {count}")))
        .child(row().key("add").child(text("Add")).height(30.0).on_click(1))
        .child(row().key("off").child(text("Reset")).on_click(-*count))
}

fn screen() -> Harness<i32, i32> {
    Harness::new(0, counter).on_message(|count, step| *count += step)
}

fn failure(act: impl FnOnce()) -> String {
    let outcome = catch_unwind(AssertUnwindSafe(act)).err();
    let message = outcome.and_then(|panic| panic.downcast::<String>().ok());
    message.map(|message| *message).unwrap_or_default()
}

#[test]
fn messages_change_the_state_and_the_view_follows() {
    let mut screen = screen();
    screen.click(button("Add"));
    screen.click("Add");
    assert_eq!(*screen.state(), 2);
    assert!(screen.exists(label("Count: 2")));
    assert_eq!(screen.messages(), [1, 1]);
}

#[test]
fn elements_are_found_by_role_name_key_and_place() {
    let screen = screen();
    assert_eq!(screen.find_all(role(Role::Button)).len(), 2);
    assert_eq!(
        screen.find(role(Role::Label).containing("Count")).name,
        "Count: 0"
    );
    assert_eq!(screen.find(key("add")).name, "Add");
    assert!(
        !screen.exists(label("Add")),
        "the text of a button is its name"
    );
}

#[test]
fn a_missing_element_fails_with_the_screen_in_words() {
    let message = failure(|| {
        screen().click(button("Remove"));
    });
    assert!(
        message.contains("nothing matches Button named \"Remove\""),
        "{message}"
    );
    assert!(message.contains("Label \"Count: 0\""), "{message}");
}

#[test]
fn an_ambiguous_query_fails() {
    let message = failure(|| {
        screen().click(role(Role::Button));
    });
    assert!(message.contains("2 elements match Button"), "{message}");
}

#[test]
fn clicking_something_covered_fails() {
    let covered = || {
        column::<()>()
            .child(row().label("Below").height(30.0).on_click(()))
            .child(row().inset(0.0).fill(Color::BLACK))
    };
    let message = failure(|| Harness::of(covered).click(button("Below")));
    assert!(message.contains("cannot be reached"), "{message}");
}

#[test]
fn clicking_something_out_of_sight_fails() {
    let hidden = || {
        let below = row().label("Below").height(30.0).shrink(0.0).on_click(());
        column::<()>()
            .height(20.0)
            .clip()
            .child(row().height(50.0).shrink(0.0))
            .child(below)
    };
    let message = failure(|| Harness::of(hidden).click(button("Below")));
    assert!(message.contains("out of sight"), "{message}");
}

#[test]
fn the_layout_can_be_read_too() {
    let screen = Harness::<_, ()>::of(|| {
        column()
            .key("root")
            .child(icon("star").key("star"))
            .child(row().size(10.0, 5.0).layer(2))
    })
    .size(100.0, 100.0);
    let expected = "\
box #root [0 0 100x100]
  icon star #star [0 0 20x20]
  box [0 20 10x5] layer 2
";
    assert_eq!(screen.dump_layout(), expected);
}

#[test]
fn typing_sends_the_letters_one_by_one() {
    let mut screen = Harness::<_, ()>::of(|| column().child(page_surface(1).fill_space()));
    screen.click(role(Role::WebView));
    screen.take_passthrough();
    screen.type_text("Hi you");
    let received = screen.take_passthrough();
    let typed: String = received
        .into_iter()
        .filter_map(|passed| match passed.event {
            SurfaceEvent::KeyDown(input) => input.text,
            _ => None,
        })
        .collect();
    assert_eq!(typed, "Hi you");
}

#[test]
fn an_element_can_be_dragged_onto_another() {
    let mut screen = Harness::of(|| {
        column()
            .gap(100.0)
            .child(
                row()
                    .label("Card")
                    .size(50.0, 20.0)
                    .on_drag(|drag| drag.position),
            )
            .child(row().label("Board").size(200.0, 80.0))
    });
    screen.drag_to("Card", "Board");
    let dropped = screen.messages().last().copied();
    assert_eq!(dropped, Some(Point::new(100.0, 160.0)));
}

#[test]
fn time_passes_only_when_asked() {
    let view = || {
        row::<()>()
            .label("Info")
            .size(20.0, 20.0)
            .tooltip("Details")
    };
    let mut screen = Harness::of(move || column().child(view()));
    screen.hover("Info");
    screen.refresh();
    assert_eq!(screen.tooltip(), None);
    screen.settle();
    assert_eq!(screen.tooltip(), Some("Details"));
    assert!(screen.dump().ends_with("Tooltip \"Details\"\n"));
}
