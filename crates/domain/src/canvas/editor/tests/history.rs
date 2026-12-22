//! Taking back, and doing again.

use super::*;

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
fn a_gesture_can_be_taken_back_before_its_end_once_it_did_something() {
    let mut editor = editor([1]);
    editor.begin_group();
    assert!(!editor.can_undo());
    editor.apply(move_by(1, 1.0, 2.0), NOW);
    assert!(editor.can_undo());
}

#[test]
fn what_was_done_again_can_be_taken_back_again() {
    let mut editor = editor([1]);
    let start = bounds(&editor, 1);
    editor.apply(move_by(1, 5.0, 0.0), NOW);
    editor.undo(NOW);
    editor.redo(NOW);
    assert_eq!(editor.undo(NOW), Some(vec![1]));
    assert_eq!(bounds(&editor, 1), start);
}

#[test]
fn only_the_last_steps_are_remembered() {
    let mut editor = editor([1]);
    let start = bounds(&editor, 1);
    for _ in 0..205 {
        editor.apply(move_by(1, 1.0, 0.0), NOW);
    }
    while editor.undo(NOW).is_some() {}
    assert_eq!(bounds(&editor, 1), start.translated(Point::new(5.0, 0.0)));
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
fn renaming_keeps_the_history() {
    let mut editor = editor([1]);
    editor.apply(move_by(1, 5.0, 0.0), Timestamp(0));
    editor.rename("Garden", NOW);
    assert_eq!(editor.board().name, "Garden");
    assert_eq!(editor.board().updated_at, NOW);
    assert!(editor.can_undo());
}
