//! Elements that come and go.

use crate::support::{BLUE, RED, assert_rect, quad_filled};
use solstice_ui::prelude::*;
use solstice_ui::scene::Command;
use solstice_ui::testing::{Harness, button, key};
use solstice_ui::{Input, Styled};

type Msg = &'static str;

fn note(shown: &bool) -> Element<Msg> {
    let note = column()
        .key("note")
        .size(100.0, 40.0)
        .fill(RED)
        .child("Note")
        .on_click("note")
        .presence(Presence::fade().scale(0.9).slide(0.0, 10.0), motion::PANELS);
    column().align(Align::Start).children(shown.then_some(note))
}

/// The group around the only element: opacity, scale, and vertical offset.
fn group<S>(screen: &Harness<S, Msg>) -> Option<(f32, f32, f32)> {
    let mut commands = screen.scene().commands.iter();
    commands.find_map(|command| match command {
        Command::Push(layer) if layer.clip.is_none() => {
            Some((layer.opacity, layer.scale, layer.offset[1]))
        }
        _ => None,
    })
}

#[test]
fn an_element_comes_in_from_its_absence() {
    let mut screen = Harness::new(false, note);
    screen.set(|shown| *shown = true);
    screen.advance(40.0);
    let (opacity, scale, offset) = group(&screen).unwrap();
    assert!(opacity > 0.0 && opacity < 1.0);
    assert!(scale > 0.9 && scale < 1.0);
    assert!(offset > 0.0 && offset < 10.0);
    screen.settle();
    assert_eq!(group(&screen), None);
    assert!(quad_filled(screen.scene(), RED).is_some());
}

#[test]
fn what_is_there_from_the_start_does_not_make_an_entrance() {
    let screen = Harness::new(true, note);
    assert!(screen.is_idle());
    assert_eq!(group(&screen), None);
}

#[test]
fn a_removed_element_is_seen_until_its_exit_ends_but_answers_nothing() {
    let mut screen = Harness::new(true, note);
    screen.press_key(Key::Tab);
    assert!(screen.is_focused(button("Note")));
    screen.set(|shown| *shown = false);
    screen.advance(40.0);

    assert!(quad_filled(screen.scene(), RED).is_some(), "still painted");
    assert!(!screen.exists("Note"), "but gone for everyone else");
    assert!(screen.focused().is_none());
    screen.click_at(20.0, 20.0);
    assert_eq!(screen.messages(), [] as [Msg; 0]);

    screen.settle();
    assert!(quad_filled(screen.scene(), RED).is_none());
}

#[test]
fn an_exit_can_change_its_mind() {
    let mut screen = Harness::new(true, note);
    screen.set(|shown| *shown = false);
    screen.advance(40.0);
    let (leaving, ..) = group(&screen).unwrap();
    screen.set(|shown| *shown = true);
    let (back, ..) = group(&screen).unwrap();
    assert!((leaving - back).abs() < 0.15, "no jump: {leaving} {back}");
    screen.settle();
    assert_eq!(group(&screen), None);
    screen.click("Note");
    assert_eq!(screen.messages(), ["note"]);
}

/// Three rows of 30 pixels, 6 apart, some of them missing.
fn list(rows: &[u64]) -> Element<Msg> {
    let rows = rows.iter().map(|id| {
        row()
            .key(("row", *id))
            .label(format!("Row {id}"))
            .height(30.0)
            .shrink(0.0)
            .fill(if *id == 2 { RED } else { BLUE })
            .presence(Presence::fade().collapse(), motion::ROWS)
            .child(text("words"))
    });
    column()
        .gap(6.0)
        .children(rows)
        .child(row().key("end").height(10.0))
}

fn end(screen: &Harness<Vec<u64>, Msg>) -> f32 {
    screen.bounds(key("end")).y
}

#[test]
fn a_row_that_unfolds_pushes_the_others_without_a_jump() {
    let mut screen = Harness::new(vec![1, 3], |rows| list(rows));
    let before = end(&screen);
    screen.set(|rows| rows.insert(1, 2));
    assert!((end(&screen) - before).abs() < 1.5);
    let mut last = end(&screen);
    let mut steps = Vec::new();
    while !screen.is_idle() {
        screen.advance(16.0);
        steps.push((end(&screen) - last).abs());
        last = end(&screen);
    }
    assert!((last - before - 36.0).abs() < 0.01, "a row and its gap");
    let largest = steps.iter().copied().fold(0.0, f32::max);
    assert!(largest < 9.0, "{steps:?}");
    assert!(steps.last().unwrap() < &1.01, "{steps:?}");
}

#[test]
fn a_row_that_folds_gives_its_place_back_without_a_jump() {
    let mut screen = Harness::new(vec![1, 2, 3], |rows| list(rows));
    let before = end(&screen);
    screen.set(|rows| rows.retain(|id| *id != 2));
    let mut last = end(&screen);
    assert!((last - before).abs() < 1.5);
    while !screen.is_idle() {
        screen.advance(16.0);
        assert!((end(&screen) - last).abs() < 9.0);
        last = end(&screen);
    }
    assert!((before - last - 36.0).abs() < 0.01);
}

#[test]
fn a_folding_row_keeps_its_content_whole_and_cuts_it() {
    let mut screen = Harness::new(vec![1, 2, 3], |rows| list(rows));
    let text_height =
        |screen: &Harness<Vec<u64>, Msg>| crate::support::runs(screen.scene())[1].glyphs[0].y;
    let before = text_height(&screen);
    screen.set(|rows| rows.retain(|id| *id != 2));
    screen.advance(50.0);
    let row = quad_filled(screen.scene(), RED).unwrap().rect;
    assert!(row.height > 2.0 && row.height < 28.0, "{row:?}");
    assert_eq!(text_height(&screen), before, "the words did not move");
    let clips = screen.scene().commands.iter().filter(|command| {
        matches!(command, Command::Push(layer) if layer.clip.is_some_and(|(area, _)| area == row))
    });
    assert_eq!(clips.count(), 1);
}

#[test]
fn an_element_that_only_fades_leaves_its_place_at_once() {
    let mut screen = Harness::new(true, |shown: &bool| {
        let first = row().key("first").height(30.0).fill(RED).child("words");
        let first = first.exit(Presence::fade(), motion::PANELS);
        column::<Msg>()
            .padding(5.0)
            .children(shown.then_some(first))
            .child(row().key("second").height(30.0))
    });
    screen.set(|shown| *shown = false);
    screen.advance(40.0);
    assert_rect(screen.bounds(key("second")), 5.0, 5.0, 790.0, 30.0);
    let gone = quad_filled(screen.scene(), RED).unwrap();
    assert_rect(gone.rect, 5.0, 5.0, 790.0, 30.0);
}

fn dialog(open: &bool) -> Element<Msg> {
    let away = Presence::fade();
    let scrim = column()
        .key("scrim")
        .inset(0.0)
        .layer(1)
        .fill(BLUE)
        .presence(away, motion::PANELS)
        .child(
            row()
                .key("box")
                .square(50.0)
                .fill(RED)
                .presence(away.scale(0.5).with_parent(), motion::PANELS),
        )
        .child(
            row()
                .key("plain")
                .square(50.0)
                .presence(away.scale(0.25), motion::PANELS),
        );
    column().children(open.then_some(scrim))
}

fn scales<S>(screen: &Harness<S, Msg>) -> usize {
    let groups = screen.scene().commands.iter();
    let scaled = |command: &&Command| matches!(command, Command::Push(layer) if layer.scale < 1.0);
    groups.filter(scaled).count()
}

#[test]
fn what_is_inside_moves_only_if_it_was_asked_to_come_with_its_parent() {
    let mut screen = Harness::new(false, dialog);
    screen.set(|open| *open = true);
    screen.advance(40.0);
    assert_eq!(scales(&screen), 1);
    screen.settle();
    screen.set(|open| *open = false);
    screen.advance(40.0);
    assert_eq!(scales(&screen), 1);
    screen.settle();
    assert!(quad_filled(screen.scene(), RED).is_none());
}

#[test]
fn the_rows_of_a_list_that_goes_away_stay_in_it() {
    let shelf = |shown: &bool| -> Element<Msg> {
        let list = list(&[1, 2, 3]).key("list");
        let list = list.exit(Presence::fade(), motion::PANELS);
        column().align(Align::Start).children(shown.then_some(list))
    };
    let mut screen = Harness::new(true, shelf);
    let reds = |screen: &Harness<bool, Msg>| -> Vec<Rect> {
        let quads = crate::support::quads(screen.scene());
        quads.iter().map(|quad| quad.rect).collect()
    };
    let before = reds(&screen);
    assert!(before.len() >= 3);
    screen.set(|shown| *shown = false);
    screen.advance(60.0);
    assert_eq!(reds(&screen), before, "they do not fold");
    let layers = screen.scene().commands.iter();
    let layers =
        layers.filter(|command| matches!(command, Command::Push(layer) if layer.clip.is_none()));
    assert_eq!(layers.count(), 1, "they do not fade twice");
    screen.settle();
    assert!(reds(&screen).is_empty());
}

#[test]
fn the_pointer_is_told_that_the_element_is_gone() {
    let mut screen = Harness::new(true, |shown: &bool| {
        let row = row().key("row").height(30.0).on_hover("in", "out");
        column().children(shown.then(|| row.exit(Presence::fade(), motion::PANELS)))
    });
    screen.move_pointer(10.0, 10.0);
    screen.set(|shown| *shown = false);
    assert_eq!(screen.messages(), ["in", "out"]);
    screen.input(Input::PointerMoved(Point::new(12.0, 12.0)));
    screen.settle();
    assert_eq!(screen.messages(), ["in", "out"]);
}

#[test]
fn less_motion_leaves_a_fade() {
    let mut screen = Harness::new(false, note);
    screen.ui().set_reduced_motion(true);
    screen.set(|shown| *shown = true);
    screen.advance(50.0);
    let (opacity, scale, offset) = group(&screen).unwrap();
    assert!(opacity < 1.0);
    assert_eq!((scale, offset), (1.0, 0.0));
    screen.advance(100.0);
    assert!(screen.is_idle());
}

#[test]
fn an_exit_goes_on_while_the_rest_of_the_view_changes() {
    let mut screen = Harness::new((true, 0.0), |(shown, top): &(bool, f32)| {
        note(shown).with(solstice_ui::Prop::GapY(*top))
    });
    screen.set(|(shown, _)| *shown = false);
    for step in 1..5_u8 {
        screen.advance(16.0);
        screen.set(|(_, top)| *top = f32::from(step));
        assert!(quad_filled(screen.scene(), RED).is_some());
    }
    screen.settle();
    assert!(quad_filled(screen.scene(), RED).is_none());
}
