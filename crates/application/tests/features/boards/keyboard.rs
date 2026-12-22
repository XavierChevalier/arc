//! What is done with the keyboard alone.

use super::{Canvas, block, close, three};
use solstice_application::features::boards::{CanvasCommand, Tool, Writing};
use solstice_domain::canvas::ShapeKind;
use solstice_domain::geometry::Point;
use solstice_testkit::browser::WINDOW;

const NEXT: CanvasCommand = CanvasCommand::SelectNext { backwards: false };
const PREVIOUS: CanvasCommand = CanvasCommand::SelectNext { backwards: true };

#[test]
fn shapes_are_chosen_one_after_the_other() {
    let mut canvas = three();
    for expected in [1, 2, 3, 1] {
        canvas.send(NEXT);
        assert_eq!(canvas.selected(), [expected]);
    }
    for expected in [3, 2] {
        canvas.send(PREVIOUS);
        assert_eq!(canvas.selected(), [expected]);
    }
}

#[test]
fn a_blank_board_has_nothing_to_choose() {
    let mut canvas = Canvas::with(Vec::new());
    for command in [NEXT, PREVIOUS] {
        canvas.send(command);
        assert!(canvas.selected().is_empty());
    }
}

#[test]
fn a_shape_chosen_out_of_sight_comes_in_sight() {
    let far = [(5_000.0, -3_000.0), (-4_000.0, 20.0), (10.0, 9_000.0)];
    let shapes = far.into_iter().zip(1..);
    let mut canvas = Canvas::with(
        shapes
            .map(|((x, y), id)| block(id, x, y, 60.0, 40.0))
            .collect(),
    );
    for _ in 0..3 {
        canvas.send(NEXT);
        let shape = canvas.bounds(canvas.selected()[0]);
        let corner = canvas
            .session()
            .viewport
            .to_screen(Point::new(shape.x, shape.y));
        assert!((0.0..WINDOW.width).contains(&corner.x), "{corner:?}");
        assert!((0.0..WINDOW.height).contains(&corner.y), "{corner:?}");
    }
}

#[test]
fn a_shape_in_sight_does_not_move_the_board() {
    let mut canvas = three();
    let before = canvas.session().viewport;
    canvas.send(NEXT);
    assert_eq!(canvas.session().viewport, before);
}

#[test]
fn every_tool_that_makes_a_shape_works_in_the_middle_of_the_view() {
    for tool in [Tool::Rectangle, Tool::Ellipse, Tool::Arrow] {
        let mut canvas = Canvas::with(Vec::new());
        canvas.tool(tool);
        canvas.send(CanvasCommand::Place);
        assert_eq!(canvas.shapes().len(), 1, "{tool:?}");
        assert_eq!(canvas.selected().len(), 1, "it can be moved at once");
        assert_eq!(canvas.session().tool, Tool::Select);
    }
    let mut canvas = Canvas::with(Vec::new());
    canvas.tool(Tool::Text);
    canvas.send(CanvasCommand::Place);
    let writing = canvas.session().writing;
    assert!(matches!(writing, Some(Writing::New { .. })));
}

#[test]
fn a_shape_never_hides_the_one_placed_before() {
    let mut canvas = Canvas::with(Vec::new());
    for _ in 0..3 {
        canvas.tool(Tool::Rectangle);
        canvas.send(CanvasCommand::Place);
    }
    let corners: Vec<f32> = canvas.shapes().iter().map(|shape| shape.bounds.x).collect();
    assert!(
        corners[0] < corners[1] && corners[1] < corners[2],
        "{corners:?}"
    );
}

#[test]
fn a_shape_grows_from_its_corner_and_never_disappears() {
    let mut canvas = three();
    canvas.send(NEXT);
    canvas.send(CanvasCommand::Stretch(Point::new(10.0, 5.0)));
    let grown = canvas.bounds(1);
    assert!(close(grown.width, 70.0) && close(grown.height, 45.0));
    assert!(close(grown.x, 100.0) && close(grown.y, 100.0));
    canvas.send(CanvasCommand::Stretch(Point::new(-500.0, -500.0)));
    let least = canvas.bounds(1);
    assert!(least.width > 0.0 && least.height > 0.0, "{least:?}");
}

#[test]
fn the_head_of_an_arrow_moves_alone() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.tool(Tool::Arrow);
    canvas.send(CanvasCommand::Place);
    let (tail, head) = canvas.shapes()[0].ends();
    canvas.send(CanvasCommand::Stretch(Point::new(0.0, 30.0)));
    let arrow = &canvas.shapes()[0];
    assert!(matches!(arrow.kind, ShapeKind::Arrow));
    let after = arrow.ends();
    assert!(after.0.distance(tail) < 0.01);
    assert!(close(after.1.y, head.y + 30.0) && close(after.1.x, head.x));
}
