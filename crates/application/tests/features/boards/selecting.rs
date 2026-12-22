//! Choosing shapes, moving them and resizing them.

use super::{Canvas, block, close, three};
use solstice_application::features::boards::{CanvasCommand, Gesture, Grips, PointerPhase, Tool};
use solstice_domain::canvas::{Shape, ShapeKind};
use solstice_domain::geometry::{Point, Rect};

#[test]
fn a_click_selects_the_shape_on_top_and_a_click_elsewhere_nothing() {
    let mut canvas = Canvas::with(vec![
        block(1, 100.0, 100.0, 60.0, 40.0),
        block(2, 120.0, 110.0, 60.0, 40.0),
    ]);
    canvas.click((130.0, 120.0));
    assert_eq!(canvas.selected(), [2]);
    canvas.click((500.0, 500.0));
    assert!(canvas.selected().is_empty());
}

#[test]
fn shift_adds_to_the_selection_then_takes_away() {
    let mut canvas = three();
    canvas.click((130.0, 120.0));
    canvas.shift_click((330.0, 250.0));
    assert_eq!(canvas.selected(), [1, 2]);
    canvas.shift_click((130.0, 120.0));
    assert_eq!(canvas.selected(), [2]);
}

#[test]
fn a_marquee_selects_what_it_touches_while_it_grows() {
    let mut canvas = three();
    canvas.pointer(PointerPhase::Down, (50.0, 50.0), false);
    canvas.pointer(PointerPhase::Move, (150.0, 150.0), false);
    assert_eq!(canvas.selected(), [1]);
    canvas.pointer(PointerPhase::Move, (310.0, 240.0), false);
    assert_eq!(canvas.selected(), [1, 2]);
    canvas.pointer(PointerPhase::Move, (60.0, 60.0), false);
    assert!(canvas.selected().is_empty());
}

#[test]
fn an_interrupted_marquee_gives_the_selection_back() {
    let mut canvas = three();
    canvas.click((530.0, 420.0));
    canvas.pointer(PointerPhase::Down, (50.0, 50.0), true);
    canvas.pointer(PointerPhase::Move, (310.0, 240.0), true);
    assert_eq!(canvas.selected(), [1, 2, 3]);
    canvas.pointer(PointerPhase::Cancel, (310.0, 240.0), true);
    assert_eq!(canvas.selected(), [3]);
}

#[test]
fn a_click_in_a_group_keeps_only_that_shape() {
    let mut canvas = three();
    canvas.send(CanvasCommand::SelectAll);
    canvas.click((330.0, 250.0));
    assert_eq!(canvas.selected(), [2]);
}

#[test]
fn escape_leaves_the_tool_then_the_selection() {
    let mut canvas = three();
    canvas.click((130.0, 120.0));
    canvas.send(CanvasCommand::Escape);
    assert!(canvas.selected().is_empty());
    canvas.tool(Tool::Pen);
    canvas.send(CanvasCommand::Escape);
    assert_eq!(canvas.session().tool, Tool::Select);
}

// --- Moving and resizing --------------------------------------------------------------------------

#[test]
fn dragging_a_shape_moves_all_that_is_selected() {
    let mut canvas = three();
    canvas.click((130.0, 120.0));
    canvas.shift_click((330.0, 250.0));
    canvas.drag((130.0, 120.0), (147.0, 143.0));
    assert_eq!(canvas.bounds(1), Rect::new(117.0, 123.0, 60.0, 40.0));
    assert_eq!(canvas.bounds(2), Rect::new(317.0, 256.0, 60.0, 40.0));
    assert_eq!(canvas.bounds(3), Rect::new(517.0, 411.0, 60.0, 40.0));
}

#[test]
fn dragging_a_shape_that_is_not_selected_selects_it_alone() {
    let mut canvas = three();
    canvas.click((130.0, 120.0));
    canvas.drag((330.0, 250.0), (347.0, 270.0));
    assert_eq!(canvas.selected(), [2]);
    assert_eq!(canvas.bounds(1).x.to_bits(), 100.0_f32.to_bits());
}

#[test]
fn shift_keeps_a_movement_straight() {
    let mut canvas = three();
    canvas.shift_drag((130.0, 120.0), (190.0, 131.0));
    assert_eq!(canvas.bounds(1), Rect::new(160.0, 100.0, 60.0, 40.0));
}

#[test]
fn a_moving_shape_aligns_with_its_neighbours_and_shows_it() {
    let mut canvas = three();
    canvas.pointer(PointerPhase::Down, (130.0, 120.0), false);
    // Three units short of the left edge of the second block.
    canvas.pointer(PointerPhase::Move, (327.0, 60.0), false);
    assert_eq!(canvas.bounds(1).x.to_bits(), 300.0_f32.to_bits());
    let guides = canvas.session().gesture.as_ref().map(Gesture::guides);
    assert!(guides.is_some_and(|guides| !guides.is_empty()));
    canvas.pointer(PointerPhase::Up, (327.0, 60.0), false);
    assert_eq!(canvas.session().gesture, None);
}

#[test]
fn alignment_does_not_hold_the_shape_back() {
    let mut canvas = three();
    canvas.pointer(PointerPhase::Down, (130.0, 120.0), false);
    for x in [327.0, 331.0, 335.0, 350.0] {
        canvas.pointer(PointerPhase::Move, (x, 60.0), false);
    }
    assert!(close(canvas.bounds(1).x, 320.0));
}

#[test]
fn a_corner_resizes_and_shift_keeps_the_proportions() {
    let mut canvas = three();
    canvas.click((130.0, 120.0));
    canvas.drag((160.0, 140.0), (190.0, 180.0));
    assert_eq!(canvas.bounds(1), Rect::new(100.0, 100.0, 90.0, 80.0));
    canvas.shift_drag((190.0, 180.0), (280.0, 180.0));
    assert_eq!(canvas.bounds(1), Rect::new(100.0, 100.0, 180.0, 160.0));
}

#[test]
fn a_picture_keeps_its_proportions_without_shift() {
    let mut picture = block(1, 100.0, 100.0, 60.0, 40.0);
    picture.kind = ShapeKind::Image {
        asset: "rose".into(),
        source_url: None,
    };
    let mut canvas = Canvas::with(vec![picture]);
    canvas.click((130.0, 120.0));
    canvas.drag((160.0, 140.0), (220.0, 140.0));
    let bounds = canvas.bounds(1);
    assert!(close(bounds.width / bounds.height, 1.5) && bounds.width > 100.0);
}

#[test]
fn an_arrow_is_aimed_by_its_two_ends() {
    let arrow = Shape {
        kind: ShapeKind::Arrow,
        ..block(1, 100.0, 100.0, 80.0, 0.0)
    };
    let mut canvas = Canvas::with(vec![arrow]);
    canvas.click((140.0, 100.0));
    canvas.drag((180.0, 100.0), (200.0, 160.0));
    let shape = &canvas.shapes()[0];
    assert_eq!(
        shape.ends(),
        (Point::new(100.0, 100.0), Point::new(200.0, 160.0))
    );
    canvas.shift_drag((100.0, 100.0), (110.0, 162.0));
    let (tail, head) = canvas.shapes()[0].ends();
    assert!(close(tail.y, 160.0), "level with the head: {tail:?}");
    assert_eq!(head, Point::new(200.0, 160.0));
}

#[test]
fn an_interrupted_gesture_puts_everything_back() {
    let mut canvas = three();
    let before = canvas.shapes().to_vec();
    canvas.pointer(PointerPhase::Down, (130.0, 120.0), false);
    canvas.pointer(PointerPhase::Move, (230.0, 220.0), false);
    canvas.pointer(PointerPhase::Cancel, (230.0, 220.0), false);
    assert_eq!(canvas.shapes(), before);
    assert!(!canvas.session().can_undo() && !canvas.session().can_redo());
}

#[test]
fn a_gesture_is_one_step_back_however_long_it_was() {
    let mut canvas = three();
    let before = canvas.shapes().to_vec();
    canvas.drag_through(
        &[(130.0, 120.0), (160.0, 90.0), (200.0, 70.0), (203.0, 50.0)],
        false,
    );
    canvas.send(CanvasCommand::Undo);
    assert_eq!(canvas.shapes(), before);
    canvas.send(CanvasCommand::Redo);
    assert!(close(canvas.bounds(1).x, 173.0));
    assert_eq!(canvas.selected(), [1]);
}

#[test]
fn only_the_end_of_a_gesture_is_saved() {
    let mut canvas = three();
    let saved = |canvas: &Canvas| canvas.browser.documents().boards[0].shapes[0].bounds.x;
    canvas.pointer(PointerPhase::Down, (130.0, 120.0), false);
    canvas.pointer(PointerPhase::Move, (150.0, 60.0), false);
    assert!(close(saved(&canvas), 100.0));
    canvas.pointer(PointerPhase::Up, (150.0, 60.0), false);
    assert!(close(saved(&canvas), 120.0));
}

#[test]
fn a_shape_too_small_on_screen_only_keeps_the_handles_of_its_corners() {
    let mut canvas = three();
    canvas.click((330.0, 250.0));
    let handles = |canvas: &Canvas| match canvas.session().grips() {
        Some(Grips::Frame { handles, .. }) => handles.len(),
        other => panic!("{other:?}"),
    };
    assert_eq!(handles(&canvas), 8);
    let around = Point::new(330.0, 253.0);
    canvas.send(CanvasCommand::Zoom {
        around,
        factor: 0.25,
    });
    assert_eq!(handles(&canvas), 4);
    // The middle of its top is then a place to take it by.
    canvas.pointer(PointerPhase::Down, (330.0, 249.0), false);
    let gesture = canvas.session().gesture.as_ref();
    assert!(
        matches!(gesture, Some(Gesture::Moving { .. })),
        "{gesture:?}"
    );
}
