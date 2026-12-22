//! What is done without the pointer, and what holds whatever the user does.

use super::{Canvas, close, three};
use proptest::prelude::*;
use solstice_application::features::boards::{BoardPointer, CanvasCommand, PointerPhase, Tool};
use solstice_domain::canvas::{Order, ShapeId, Style};
use solstice_domain::geometry::Point;
use solstice_domain::theme::brand;

#[test]
fn a_style_applies_to_the_selection_and_to_what_comes_next() {
    let mut canvas = three();
    canvas.click((130.0, 120.0));
    canvas.send(CanvasCommand::SetStyle(Style::Color(brand::ROSE)));
    assert_eq!(canvas.shapes()[0].color, brand::ROSE);
    assert_eq!(canvas.shapes()[1].color, brand::INK);
    canvas.tool(Tool::Rectangle);
    canvas.drag((700.0, 100.0), (800.0, 200.0));
    assert_eq!(canvas.shapes()[3].color, brand::ROSE);
}

#[test]
fn copies_are_selected_to_be_moved_away() {
    let mut canvas = three();
    canvas.click((130.0, 120.0));
    canvas.send(CanvasCommand::DuplicateSelection);
    assert_eq!(canvas.shapes().len(), 4);
    assert_eq!(canvas.selected(), [4]);
    assert!(canvas.bounds(4).x > canvas.bounds(1).x);
}

#[test]
fn the_selection_is_nudged_reordered_and_deleted() {
    let mut canvas = three();
    canvas.click((130.0, 120.0));
    canvas.send(CanvasCommand::Nudge(Point::new(0.0, -10.0)));
    assert!(close(canvas.bounds(1).y, 90.0));
    canvas.send(CanvasCommand::Reorder(Order::Front));
    let order: Vec<ShapeId> = canvas.shapes().iter().map(|shape| shape.id).collect();
    assert_eq!(order, [2, 3, 1]);
    canvas.send(CanvasCommand::DeleteSelection);
    assert_eq!(canvas.shapes().len(), 2);
    assert!(canvas.selected().is_empty());
}

#[test]
fn zooming_keeps_what_is_under_the_pointer() {
    let mut canvas = three();
    let around = Point::new(320.0, 240.0);
    let before = canvas.session().viewport.to_board(around);
    canvas.send(CanvasCommand::Zoom {
        around,
        factor: 1.7,
    });
    let after = canvas.session().viewport.to_board(around);
    assert!(before.distance(after) < 0.01);
    assert!(close(canvas.session().viewport.zoom, 1.7));
}

#[test]
fn the_hand_moves_the_view_and_nothing_else() {
    let mut canvas = three();
    canvas.tool(Tool::Hand);
    canvas.drag((130.0, 120.0), (230.0, 150.0));
    let seen = canvas
        .session()
        .viewport
        .to_screen(Point::new(100.0, 100.0));
    assert!(seen.distance(Point::new(200.0, 130.0)) < 0.01);
    assert!(close(canvas.bounds(1).x, 100.0));
}

#[test]
fn handles_are_as_easy_to_catch_whatever_the_zoom() {
    let mut canvas = three();
    canvas.click((130.0, 120.0));
    let around = Point::default();
    canvas.send(CanvasCommand::Zoom {
        around,
        factor: 0.5,
    });
    // The corner is at (80, 70) on screen; eight pixels away it is still caught.
    canvas.drag((88.0, 70.0), (108.0, 70.0));
    assert!(close(canvas.bounds(1).width, 100.0));
}

// --- Whatever the user does -----------------------------------------------------------------------

fn any_phase() -> impl Strategy<Value = PointerPhase> {
    prop_oneof![
        3 => Just(PointerPhase::Down),
        6 => Just(PointerPhase::Move),
        3 => Just(PointerPhase::Up),
        1 => Just(PointerPhase::Cancel),
    ]
}

fn any_command() -> impl Strategy<Value = CanvasCommand> {
    let tool = prop_oneof![
        3 => Just(Tool::Select),
        1 => Just(Tool::Hand),
        1 => Just(Tool::Pen),
        1 => Just(Tool::Rectangle),
        1 => Just(Tool::Ellipse),
        1 => Just(Tool::Arrow),
        1 => Just(Tool::Text),
    ];
    let position = (0.0_f32..700.0, 0.0_f32..500.0);
    let pointer = (any_phase(), position, any::<bool>(), any::<bool>()).prop_map(
        |(phase, (x, y), constrain, double_click)| {
            CanvasCommand::Pointer(BoardPointer {
                phase,
                position: Point::new(x, y),
                constrain,
                double_click,
            })
        },
    );
    prop_oneof![
        12 => pointer,
        2 => tool.prop_map(CanvasCommand::SetTool),
        1 => "[a-z ]{0,12}".prop_map(CanvasCommand::SetText),
        1 => (8.0_f32..60.0).prop_map(|size| CanvasCommand::SetStyle(Style::FontSize(size))),
        1 => Just(CanvasCommand::Escape),
        1 => Just(CanvasCommand::SelectAll),
        1 => any::<bool>().prop_map(|backwards| CanvasCommand::SelectNext { backwards }),
        1 => Just(CanvasCommand::Place),
        1 => (-80.0_f32..80.0, -80.0_f32..80.0)
            .prop_map(|(x, y)| CanvasCommand::Stretch(Point::new(x, y))),
        1 => (0_u64..6).prop_map(CanvasCommand::EditText),
        1 => Just(CanvasCommand::DuplicateSelection),
        1 => Just(CanvasCommand::DeleteSelection),
        1 => Just(CanvasCommand::Reorder(Order::Backward)),
        1 => Just(CanvasCommand::Undo),
        1 => Just(CanvasCommand::Redo),
        1 => (0.5_f32..2.0).prop_map(|factor| CanvasCommand::Zoom {
            around: Point::new(200.0, 200.0),
            factor,
        }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn whatever_was_done_is_saved_and_can_be_undone_to_the_start_then_done_again(
        commands in prop::collection::vec(any_command(), 1..40),
    ) {
        let mut canvas = three();
        let before = canvas.shapes().to_vec();
        for command in commands {
            canvas.send(command);
            let session = canvas.session();
            let known = |id: &ShapeId| session.board().shape(*id).is_some();
            prop_assert!(session.selection.iter().all(known), "a ghost is selected");
        }
        // Ends what is still being done.
        canvas.send(CanvasCommand::SetTool(Tool::Select));
        let after = canvas.shapes().to_vec();
        prop_assert_eq!(&canvas.browser.documents().boards[0].shapes, &after);
        let mut steps = 0;
        while canvas.session().can_undo() {
            canvas.send(CanvasCommand::Undo);
            steps += 1;
        }
        prop_assert_eq!(canvas.shapes(), before);
        for _ in 0..steps {
            canvas.send(CanvasCommand::Redo);
        }
        prop_assert_eq!(canvas.shapes(), after);
    }
}

#[test]
fn the_ink_shows_on_any_paper() {
    let mut canvas = Canvas::with(Vec::new());
    assert_eq!(canvas.session().pen.color, brand::INK);
    canvas.send(CanvasCommand::SetBackground(brand::INK));
    assert_eq!(canvas.session().pen.color, brand::FROST);
    canvas.send(CanvasCommand::Undo);
    assert_eq!(canvas.session().pen.color, brand::INK);
}

#[test]
fn a_colour_that_shows_is_kept_when_the_paper_changes() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.send(CanvasCommand::SetStyle(Style::Color(brand::ROSE)));
    canvas.send(CanvasCommand::SetBackground(brand::INK));
    assert_eq!(canvas.session().pen.color, brand::ROSE);
}

#[test]
fn what_undoing_takes_away_is_no_longer_selected() {
    let mut canvas = three();
    canvas.click((130.0, 120.0));
    canvas.send(CanvasCommand::DuplicateSelection);
    assert_eq!(canvas.selected(), [4]);
    canvas.send(CanvasCommand::Undo);
    assert!(canvas.selected().is_empty());
}

#[test]
fn the_hand_follows_the_pointer_through_several_moves() {
    let mut canvas = three();
    canvas.tool(Tool::Hand);
    canvas.drag_through(&[(130.0, 120.0), (160.0, 120.0), (230.0, 150.0)], false);
    let seen = canvas
        .session()
        .viewport
        .to_screen(Point::new(100.0, 100.0));
    assert!(seen.distance(Point::new(200.0, 130.0)) < 0.01);
}
