//! Work is counted, not timed: the counts are the same on every machine.

use crate::support::{BLUE, RED};
use solstice_ui::Input;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};

const ROWS: u64 = 500;

struct List {
    selected: u64,
    renamed: Option<u64>,
    width: f32,
}

fn list(state: &List) -> Element<u64> {
    let rows = (0..ROWS).map(|id| {
        let title = if state.renamed == Some(id) {
            format!("Renamed {id}")
        } else {
            format!("A tab with quite a long title, number {id}")
        };
        row()
            .key(("tab", id))
            .height(34.0)
            .shrink(0.0)
            .gap(8.0)
            .padding_x(10.0)
            .radius(9.0)
            .hover_group()
            .selected(state.selected == id)
            .when_hovered(|s| s.fill(RED))
            .when_selected(|s| s.fill(BLUE))
            .on_click(id)
            .child(picture(TextureId::Image(id)).square(16.0))
            .child(text(title).truncate().fill_space())
            .child(icon("close").on_click(id).label("Close"))
    });
    column().width(state.width).clip().children(rows)
}

fn screen() -> Harness<List, u64> {
    Harness::new(
        List {
            selected: 0,
            renamed: None,
            width: 240.0,
        },
        list,
    )
}

#[test]
fn drawing_the_same_view_again_measures_and_shapes_nothing() {
    let mut screen = screen();
    screen.refresh();
    let stats = screen.stats();
    assert!(stats.elements > 2000, "{stats:?}");
    assert_eq!((stats.measured, stats.shaped, stats.wrapped), (0, 0, 0));
}

#[test]
fn selecting_a_row_does_not_disturb_the_layout() {
    let mut screen = screen();
    screen.set(|list| list.selected = 5);
    let stats = screen.stats();
    assert_eq!((stats.measured, stats.shaped, stats.wrapped), (0, 0, 0));
}

#[test]
fn renaming_a_row_only_measures_that_row_and_its_ancestors() {
    let mut screen = screen();
    screen.set(|list| list.renamed = Some(3));
    let stats = screen.stats();
    assert_eq!(stats.shaped, 1);
    assert!(stats.measured < 40, "{stats:?}");
}

#[test]
fn a_change_of_width_breaks_the_visible_lines_again_without_shaping() {
    let mut screen = screen();
    screen.set(|list| list.width = 200.0);
    let stats = screen.stats();
    assert_eq!(stats.shaped, 0);
    assert!(stats.wrapped <= 600 / 34 + 1, "{stats:?}");
}

#[test]
fn measuring_a_new_view_takes_a_few_steps_per_element() {
    let screen = screen();
    let stats = screen.stats();
    let per_element = stats.measured as f64 / stats.elements as f64;
    assert!(per_element < 4.0, "{stats:?}");
}

#[test]
fn the_same_text_is_shaped_once() {
    let screen = Harness::<_, ()>::of(|| column().children((0..50).map(|_| text("again"))));
    assert_eq!(screen.stats().shaped, 1);
}

#[test]
fn only_what_is_in_the_window_is_painted() {
    let screen = screen();
    let commands = screen.scene().commands.len();
    // Three commands a row, one selection, one clip.
    assert!(commands <= (600 / 34 + 1) * 3 + 3, "{commands}");
    assert!(!screen.find(key(("tab", 400))).visible);
}

#[test]
fn a_still_interface_never_asks_to_be_drawn() {
    let mut screen = screen();
    assert!(screen.is_idle());
    let input = Input::PointerMoved(Point::new(500.0, 500.0));
    screen.input(input);
    assert!(screen.is_idle());
}
