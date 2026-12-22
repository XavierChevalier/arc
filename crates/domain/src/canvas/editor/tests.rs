use super::*;
use crate::canvas::hit::samples::{board, filled, shape};
use crate::canvas::{Order, ShapeKind, Style};
use crate::geometry::{Point, Rect, Size};
use crate::theme::Rgb;
use crate::theme::brand::{DAWN, ROSE};
use proptest::prelude::*;
use std::collections::BTreeSet;

const NOW: Timestamp = Timestamp(5);

fn square(id: ShapeId) -> Shape {
    filled(id, Rect::new(id as f32 * 100.0, 0.0, 50.0, 50.0))
}

fn editor(ids: impl IntoIterator<Item = ShapeId>) -> BoardEditor {
    BoardEditor::new(board(ids.into_iter().map(square).collect()))
}

fn order(editor: &BoardEditor) -> Vec<ShapeId> {
    editor.board().shapes.iter().map(|shape| shape.id).collect()
}

fn bounds(editor: &BoardEditor, id: ShapeId) -> Rect {
    editor.board().shape(id).unwrap().bounds
}

fn move_by(id: ShapeId, x: f32, y: f32) -> Edit {
    Edit::Move {
        ids: vec![id],
        by: Point::new(x, y),
    }
}

#[test]
fn a_new_shape_goes_on_top_under_an_id_of_its_own() {
    let mut editor = editor([1, 7]);
    let added = editor.apply(Edit::Add(vec![square(1), square(1)]), NOW);
    assert_eq!(added, [8, 9]);
    assert_eq!(order(&editor), [1, 7, 8, 9]);
    assert_eq!(editor.board().updated_at, NOW);
}

#[test]
fn a_copy_is_shifted_and_returned_to_be_selected() {
    let mut editor = editor([1, 2]);
    let by = Point::new(10.0, 20.0);
    let copies = editor.apply(Edit::Duplicate { ids: vec![1], by }, NOW);
    assert_eq!(copies, [3]);
    assert_eq!(bounds(&editor, 3), Rect::new(110.0, 20.0, 50.0, 50.0));
}

#[test]
fn deleted_shapes_come_back_at_their_place_in_the_pile() {
    let mut editor = editor([1, 2, 3, 4]);
    assert!(editor.apply(Edit::Delete(vec![1, 3]), NOW).is_empty());
    assert_eq!(order(&editor), [2, 4]);
    assert_eq!(editor.undo(NOW), Some(vec![1, 3]));
    assert_eq!(order(&editor), [1, 2, 3, 4]);
    editor.redo(NOW);
    assert_eq!(order(&editor), [2, 4]);
}

#[test]
fn shapes_are_moved_through_the_pile_together() {
    let after = |to| {
        let mut editor = editor([1, 2, 3, 4, 5]);
        let ids = vec![2, 4];
        editor.apply(Edit::Reorder { ids, to }, NOW);
        order(&editor)
    };
    assert_eq!(after(Order::Front), [1, 3, 5, 2, 4]);
    assert_eq!(after(Order::Back), [2, 4, 1, 3, 5]);
    assert_eq!(after(Order::Forward), [1, 3, 2, 5, 4]);
    assert_eq!(after(Order::Backward), [2, 1, 4, 3, 5]);
}

#[test]
fn a_shape_already_on_top_cannot_go_further() {
    let mut editor = editor([1, 2]);
    let ids = vec![1, 2];
    let to = Order::Forward;
    editor.apply(Edit::Reorder { ids, to }, NOW);
    assert_eq!(order(&editor), [1, 2]);
    assert!(!editor.can_undo(), "nothing happened");
}

#[test]
fn shapes_are_stretched_together() {
    let pen = ShapeKind::Pen {
        points: vec![Point::new(0.0, 0.0), Point::new(10.0, 10.0)],
    };
    let text = ShapeKind::Text {
        text: "Lisbon".into(),
        font_size: 12.0,
    };
    let mut editor = BoardEditor::new(board(vec![
        shape(1, pen, Rect::new(0.0, 0.0, 10.0, 10.0)),
        shape(2, text, Rect::new(50.0, 50.0, 50.0, 50.0)),
    ]));
    let resize = Edit::Resize {
        ids: vec![1, 2],
        from: Rect::new(0.0, 0.0, 100.0, 100.0),
        to: Rect::new(10.0, 0.0, 300.0, 200.0),
    };
    editor.apply(resize, NOW);
    assert_eq!(bounds(&editor, 2), Rect::new(160.0, 100.0, 150.0, 100.0));
    let kinds: Vec<_> = editor.board().shapes.iter().map(|s| &s.kind).collect();
    let ShapeKind::Pen { points } = kinds[0] else {
        panic!("not a stroke");
    };
    assert_eq!(points[1], Point::new(30.0, 20.0));
    let ShapeKind::Text { font_size, .. } = kinds[1] else {
        panic!("not a text");
    };
    assert!((font_size - 24.0).abs() < 0.01);
}

#[test]
fn stretching_a_flat_shape_keeps_it_flat() {
    let line = shape(1, ShapeKind::Arrow, Rect::new(0.0, 10.0, 100.0, 0.0));
    let mut editor = BoardEditor::new(board(vec![line]));
    let resize = Edit::Resize {
        ids: vec![1],
        from: Rect::new(0.0, 10.0, 100.0, 0.0),
        to: Rect::new(0.0, 10.0, 200.0, 0.0),
    };
    editor.apply(resize, NOW);
    assert_eq!(bounds(&editor, 1), Rect::new(0.0, 10.0, 200.0, 0.0));
}

#[test]
fn an_arrow_can_point_backwards() {
    let arrow = shape(1, ShapeKind::Arrow, Rect::new(0.0, 0.0, 10.0, 10.0));
    let mut editor = BoardEditor::new(board(vec![arrow]));
    let (tail, head) = (Point::new(50.0, 50.0), Point::new(20.0, 60.0));
    editor.apply(Edit::Aim { id: 1, tail, head }, NOW);
    assert_eq!(editor.board().shape(1).unwrap().ends(), (tail, head));
}

#[test]
fn a_style_only_reaches_the_shapes_that_have_it() {
    let arrow = shape(2, ShapeKind::Arrow, Rect::new(0.0, 0.0, 10.0, 10.0));
    let mut editor = BoardEditor::new(board(vec![square(1), arrow]));
    let ids = vec![1, 2];
    let style = Style::Fill(None);
    editor.apply(Edit::Restyle { ids, style }, NOW);
    let kinds: Vec<_> = editor
        .board()
        .shapes
        .iter()
        .map(|s| s.kind.clone())
        .collect();
    assert_eq!(
        kinds,
        [ShapeKind::Rectangle { fill: None }, ShapeKind::Arrow]
    );
}

#[test]
fn the_background_can_be_taken_back_too() {
    let mut editor = editor([1]);
    let before = editor.board().background;
    editor.apply(Edit::Background(ROSE), NOW);
    assert_eq!(editor.board().background, ROSE);
    editor.undo(NOW);
    assert_eq!(editor.board().background, before);
}

#[test]
fn a_whole_drag_is_taken_back_at_once() {
    let mut editor = editor([1]);
    let start = bounds(&editor, 1);
    editor.begin_group();
    for _ in 0..30 {
        editor.apply(move_by(1, 1.0, 2.0), NOW);
    }
    editor.end_group();
    editor.undo(NOW);
    assert_eq!(bounds(&editor, 1), start);
    assert!(!editor.can_undo());
    editor.redo(NOW);
    assert_eq!(bounds(&editor, 1), start.translated(Point::new(30.0, 60.0)));
}

#[test]
fn drawing_then_moving_in_one_gesture_is_one_step() {
    let mut editor = editor([]);
    editor.begin_group();
    let id = editor.apply(Edit::Add(vec![square(0)]), NOW)[0];
    editor.apply(move_by(id, 5.0, 5.0), NOW);
    editor.undo(NOW);
    assert!(editor.board().shapes.is_empty());
}

#[test]
fn a_drag_that_ends_where_it_began_leaves_no_trace() {
    let mut editor = editor([1]);
    editor.begin_group();
    editor.apply(move_by(1, 8.0, 0.0), NOW);
    editor.apply(move_by(1, -8.0, 0.0), NOW);
    editor.end_group();
    assert!(!editor.can_undo());
}

#[test]
fn a_new_edit_forgets_what_was_undone() {
    let mut editor = editor([1]);
    editor.apply(move_by(1, 5.0, 0.0), NOW);
    editor.undo(NOW);
    assert!(editor.can_redo());
    editor.apply(move_by(1, 0.0, 5.0), NOW);
    assert_eq!(editor.redo(NOW), None);
}

#[test]
fn an_impossible_position_is_ignored() {
    let mut editor = editor([1]);
    let before = editor.board().clone();
    editor.apply(move_by(1, f32::NAN, 0.0), NOW);
    editor.apply(move_by(1, f32::INFINITY, 0.0), NOW);
    assert_eq!(*editor.board(), before);
    assert!(!editor.can_undo());
}

fn any_edit() -> impl Strategy<Value = Edit> {
    let ids = || prop::collection::vec(1_u64..12, 0..4);
    let point = || (-50_i16..50, -50_i16..50).prop_map(|(x, y)| Point::new(x.into(), y.into()));
    let to = prop_oneof![
        Just(Order::Front),
        Just(Order::Back),
        Just(Order::Forward),
        Just(Order::Backward)
    ];
    let color = prop_oneof![Just(DAWN), Just(ROSE), Just(Rgb::hex(0x12_34_56))];
    prop_oneof![
        (1_u64..4).prop_map(|count| Edit::Add((0..count).map(square).collect())),
        ids().prop_map(Edit::Delete),
        (ids(), point()).prop_map(|(ids, by)| Edit::Duplicate { ids, by }),
        (ids(), point()).prop_map(|(ids, by)| Edit::Move { ids, by }),
        (ids(), to).prop_map(|(ids, to)| Edit::Reorder { ids, to }),
        color.prop_map(Edit::Background),
        (ids(), color_or_width()).prop_map(|(ids, style)| Edit::Restyle { ids, style }),
    ]
}

fn color_or_width() -> impl Strategy<Value = Style> {
    prop_oneof![
        Just(Style::Color(ROSE)),
        Just(Style::Fill(None)),
        (0_u8..20).prop_map(|width| Style::StrokeWidth(width.into())),
    ]
}

/// An edit, or the start or the end of a group.
#[derive(Clone, Debug)]
enum Gesture {
    Edit(Edit),
    Begin,
    End,
}

#[test]
fn an_interrupted_gesture_leaves_no_trace() {
    let mut editor = editor([1, 2]);
    editor.apply(move_by(1, 5.0, 0.0), NOW);
    let before = editor.board().shapes.clone();
    editor.begin_group();
    editor.apply(move_by(1, 10.0, 0.0), NOW);
    editor.apply(Edit::Delete(vec![2]), NOW);
    editor.abandon_group();
    assert_eq!(editor.board().shapes, before);
    assert!(!editor.can_redo());
    editor.undo(NOW);
    assert_eq!(bounds(&editor, 1), square(1).bounds);
}

#[test]
fn a_text_gets_room_without_changing_its_letters() {
    let text = ShapeKind::Text {
        text: "Lisbon".into(),
        font_size: 12.0,
    };
    let mut editor = BoardEditor::new(board(vec![
        shape(1, text.clone(), Rect::new(5.0, 5.0, 10.0, 10.0)),
        square(2),
    ]));
    let size = Size::new(80.0, 30.0);
    editor.apply(Edit::Fit { id: 1, size }, NOW);
    editor.apply(Edit::Fit { id: 2, size }, NOW);
    assert_eq!(bounds(&editor, 1), Rect::new(5.0, 5.0, 80.0, 30.0));
    assert_eq!(editor.board().shapes[0].kind, text);
    assert_eq!(bounds(&editor, 2), square(2).bounds, "only for texts");
}

#[test]
fn images_that_can_come_back_are_still_needed() {
    let image = |asset: &str| {
        let kind = ShapeKind::Image {
            asset: asset.into(),
            source_url: None,
        };
        shape(0, kind, Rect::new(0.0, 0.0, 10.0, 10.0))
    };
    let mut editor = editor([]);
    let kept = editor.apply(Edit::Add(vec![image("kept"), image("deleted")]), NOW);
    editor.apply(Edit::Delete(vec![kept[1]]), NOW);
    editor.apply(Edit::Add(vec![image("undone")]), NOW);
    editor.undo(NOW);
    assert_eq!(
        editor.assets(),
        BTreeSet::from(["deleted", "kept", "undone"])
    );
    let reopened = BoardEditor::new(editor.into_board());
    assert_eq!(reopened.assets(), BTreeSet::from(["kept"]));
}

#[test]
fn renaming_keeps_the_history() {
    let mut editor = editor([1]);
    editor.apply(move_by(1, 5.0, 0.0), Timestamp(0));
    editor.rename("Garden", NOW);
    assert_eq!(editor.board().name, "Garden");
    assert_eq!(editor.board().updated_at, NOW);
    assert!(editor.can_undo());
}

proptest! {
    #[test]
    fn undoing_everything_then_redoing_it_goes_through_the_same_boards(
        gestures in prop::collection::vec(
            prop_oneof![
                6 => any_edit().prop_map(Gesture::Edit),
                1 => Just(Gesture::Begin),
                1 => Just(Gesture::End),
            ],
            0..40,
        ),
    ) {
        let mut editor = editor([1, 2, 3]);
        let start = editor.board().clone();
        for gesture in gestures {
            match gesture {
                Gesture::Edit(edit) => { editor.apply(edit, start.updated_at); }
                Gesture::Begin => editor.begin_group(),
                Gesture::End => editor.end_group(),
            }
            let mut ids = order(&editor);
            ids.sort_unstable();
            ids.dedup();
            prop_assert_eq!(ids.len(), editor.board().shapes.len(), "ids are unique");
        }
        let end = editor.board().clone();
        while editor.undo(start.updated_at).is_some() {}
        prop_assert_eq!(editor.board(), &start);
        while editor.redo(start.updated_at).is_some() {}
        prop_assert_eq!(editor.board(), &end);
    }
}
