//! New shapes and texts.

use super::{Canvas, close};
use solstice_application::features::boards::{CanvasCommand, Tool, Writing, lettering};
use solstice_domain::canvas::{Shape, ShapeKind, Style};
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::theme::brand;

fn text_of(shape: &Shape) -> &str {
    match &shape.kind {
        ShapeKind::Text { text, .. } => text,
        other => panic!("not a text: {other:?}"),
    }
}

#[test]
fn a_drawn_shape_takes_the_style_of_the_pen_and_is_selected() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.send(CanvasCommand::SetStyle(Style::Color(brand::DUSK)));
    canvas.send(CanvasCommand::SetStyle(Style::Fill(Some(brand::DAWN))));
    canvas.send(CanvasCommand::SetStyle(Style::StrokeWidth(5.0)));
    canvas.tool(Tool::Ellipse);
    canvas.drag((300.0, 300.0), (100.0, 200.0));
    let [shape] = canvas.shapes() else {
        panic!("{:?}", canvas.shapes());
    };
    let fill = Some(brand::DAWN);
    assert_eq!(shape.kind, ShapeKind::Ellipse { fill });
    assert_eq!(shape.bounds, Rect::new(100.0, 200.0, 200.0, 100.0));
    assert_eq!(shape.color, brand::DUSK);
    assert!(close(shape.stroke_width, 5.0));
    assert_eq!(canvas.selected(), [shape.id]);
    assert_eq!(canvas.session().tool, Tool::Select);
}

#[test]
fn shift_draws_a_square() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.tool(Tool::Rectangle);
    canvas.shift_drag((100.0, 100.0), (180.0, 60.0));
    assert_eq!(
        canvas.shapes()[0].bounds,
        Rect::new(100.0, 20.0, 80.0, 80.0)
    );
}

#[test]
fn a_click_makes_a_shape_of_the_usual_size_but_no_arrow() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.tool(Tool::Rectangle);
    canvas.click((300.0, 300.0));
    let frame = canvas.shapes()[0].frame();
    assert_eq!(frame.center(), Point::new(300.0, 300.0));
    assert!(frame.width > 50.0 && frame.height > 50.0);
    canvas.tool(Tool::Arrow);
    canvas.click((600.0, 300.0));
    assert_eq!(canvas.shapes().len(), 1);
}

#[test]
fn an_arrow_points_where_the_drag_ended() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.tool(Tool::Arrow);
    canvas.drag((300.0, 300.0), (100.0, 200.0));
    let (tail, head) = canvas.shapes()[0].ends();
    assert_eq!(tail, Point::new(300.0, 300.0));
    assert_eq!(head, Point::new(100.0, 200.0));
}

#[test]
fn a_stroke_keeps_its_shape_with_few_points_and_the_pen_stays_in_hand() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.tool(Tool::Pen);
    // A corner, drawn through a hundred points.
    let across = (0..50).map(|x| (100.0 + x as f32 * 2.0, 100.0));
    let down = (0..=50).map(|y| (200.0, 100.0 + y as f32 * 2.0));
    let path: Vec<_> = across.chain(down).collect();
    canvas.drag_through(&path, false);
    let shape = &canvas.shapes()[0];
    let ShapeKind::Pen { points } = &shape.kind else {
        panic!("{shape:?}");
    };
    assert_eq!(points.len(), 3);
    assert_eq!(shape.bounds, Rect::new(100.0, 100.0, 100.0, 100.0));
    assert_eq!(canvas.session().tool, Tool::Pen);
}

#[test]
fn shift_draws_a_straight_stroke() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.tool(Tool::Pen);
    canvas.drag_through(&[(100.0, 100.0), (150.0, 300.0), (200.0, 120.0)], true);
    assert_eq!(
        canvas.shapes()[0].bounds,
        Rect::new(100.0, 100.0, 100.0, 20.0)
    );
}

// --- Writing --------------------------------------------------------------------------------------

#[test]
fn a_text_starts_where_the_user_clicks_and_grows_with_its_words() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.tool(Tool::Text);
    canvas.click((200.0, 200.0));
    assert!(matches!(
        canvas.session().writing,
        Some(Writing::New { .. })
    ));
    canvas.write("Roses");
    let first = canvas.shapes()[0].bounds;
    assert!(close(first.x, 200.0) && close(first.center().y, 200.0));
    canvas.write("Roses\nand tulips");
    let second = canvas.shapes()[0].bounds;
    assert!(second.width > first.width);
    assert!(close(second.height, 2.0 * first.height));
    canvas.click((600.0, 600.0));
    assert_eq!(canvas.session().writing, None);
    assert_eq!(text_of(&canvas.shapes()[0]), "Roses\nand tulips");
}

#[test]
fn all_that_was_typed_is_taken_back_at_once() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.double_click((200.0, 200.0));
    for typed in ["R", "Ro", "Roses"] {
        canvas.write(typed);
    }
    canvas.send(CanvasCommand::StopEditing);
    canvas.send(CanvasCommand::Undo);
    assert!(canvas.shapes().is_empty());
    canvas.send(CanvasCommand::Redo);
    assert_eq!(text_of(&canvas.shapes()[0]), "Roses");
}

#[test]
fn a_text_left_empty_leaves_nothing_behind() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.tool(Tool::Text);
    canvas.click((200.0, 200.0));
    canvas.send(CanvasCommand::StopEditing);
    assert!(canvas.shapes().is_empty() && !canvas.session().can_undo());
}

#[test]
fn a_text_left_blank_is_not_opened_again() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.double_click((200.0, 200.0));
    canvas.write(" ");
    canvas.double_click((200.0, 200.0));
    canvas.send(CanvasCommand::StopEditing);
    assert!(canvas.shapes().is_empty());
    assert!(canvas.session().selection.is_empty());
}

fn written(text: &str) -> Canvas {
    let mut canvas = Canvas::with(Vec::new());
    canvas.double_click((200.0, 200.0));
    canvas.write(text);
    canvas.send(CanvasCommand::StopEditing);
    canvas
}

#[test]
fn a_double_click_opens_a_text_again() {
    let mut canvas = written("Roses");
    let id = canvas.shapes()[0].id;
    let center = canvas.shapes()[0].frame().center();
    canvas.double_click((center.x, center.y));
    assert_eq!(canvas.session().writing, Some(Writing::Shape(id)));
    assert_eq!(canvas.session().written(), Some("Roses"));
    canvas.write("");
    canvas.send(CanvasCommand::Escape);
    assert!(canvas.shapes().is_empty());
}

#[test]
fn pulling_the_side_of_a_text_changes_its_lines_not_its_letters() {
    let mut canvas = written("Roses and tulips");
    let before = canvas.shapes()[0].clone();
    let side = (before.bounds.right(), before.frame().center().y);
    canvas.drag(side, (side.0 - before.bounds.width / 2.0, side.1));
    let after = &canvas.shapes()[0];
    assert_eq!(after.kind, before.kind);
    assert!(after.bounds.height > 1.5 * before.bounds.height);
    assert!(close(after.bounds.y, before.bounds.y));
}

#[test]
fn a_text_follows_the_size_of_its_letters() {
    let mut canvas = written("Roses");
    let before = canvas.shapes()[0].bounds;
    canvas.send(CanvasCommand::SetStyle(Style::FontSize(40.0)));
    let after = canvas.shapes()[0].bounds;
    assert!(close(after.width, 2.0 * before.width));
    assert!(close(after.height, 40.0 * lettering::LINE_HEIGHT));
    // The text and its room are one change.
    canvas.send(CanvasCommand::Undo);
    assert_eq!(canvas.shapes()[0].bounds, before);
}
