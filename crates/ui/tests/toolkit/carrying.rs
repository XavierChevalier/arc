//! Things picked up, carried and dropped inside the window.

use crate::support::{BLUE, GREEN, RED, quad_filled, quads};
use solstice_ui::prelude::*;
use solstice_ui::scene::{Command, Layer};
use solstice_ui::testing::{Harness, key};
use solstice_ui::{Input, Lift, PointerButton};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Gesture(DragPhase),
    Over(u64, i32),
    Away,
    Dropped(u64),
    Word(&'static str),
    Clicked,
}

struct Tab(u64);

/// A red tab of 100 by 30, a green zone of 100 by 100 below, and a blue page on the right.
fn view(tab_shown: &bool) -> Element<Msg> {
    let tab = row()
        .key("tab")
        .size(100.0, 30.0)
        .fill(RED)
        .draggable(Tab(7))
        .on_drag(|drag| Msg::Gesture(drag.phase))
        .on_click(Msg::Clicked)
        .when_dragged(|s| s.opacity(0.5));
    let zone = row()
        .key("zone")
        .size(100.0, 100.0)
        .fill(GREEN)
        .on_carried_over(|tab: Carried<'_, Tab>| {
            Msg::Over(tab.payload.0, (tab.spot.share().y * 100.0).round() as i32)
        })
        .on_carried_away(Msg::Away)
        .on_drop(|tab: Carried<'_, Tab>| Msg::Dropped(tab.payload.0))
        .on_drop(|word: Carried<'_, &'static str>| Msg::Word(word.payload))
        .when_drop_target(|s| s.fill(BLUE));
    let word = row().key("word").size(100.0, 20.0).draggable("word");
    let column = column()
        .children(tab_shown.then_some(tab))
        .child(word)
        .child(zone);
    row()
        .align(Align::Start)
        .child(column)
        .child(page_surface(1).key("page").size(300.0, 400.0))
}

fn screen() -> Harness<bool, Msg> {
    Harness::new(true, view)
}

/// Picks the tab up in its middle and carries it to this position.
fn carry(screen: &mut Harness<bool, Msg>, x: f32, y: f32) {
    screen.hover(key("tab"));
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(60.0, 15.0);
    screen.move_pointer(x, y);
}

/// The layer that moves the lifted copy.
fn lifted<S, M: Clone + 'static>(screen: &Harness<S, M>) -> Option<Layer> {
    let mut commands = screen.scene().commands.iter().rev();
    commands.find_map(|command| match command {
        Command::Push(layer) if layer.clip.is_none() && layer.origin[0].abs() > 0.0 => Some(*layer),
        _ => None,
    })
}

#[test]
fn a_small_movement_is_still_a_click() {
    let mut screen = screen();
    screen.hover(key("tab"));
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(52.0, 16.0);
    screen.release_button(PointerButton::Primary);
    assert_eq!(screen.messages(), [Msg::Clicked]);
}

#[test]
fn a_tab_dropped_on_a_zone_is_given_to_it() {
    let mut screen = screen();
    carry(&mut screen, 50.0, 100.0);
    screen.release_button(PointerButton::Primary);
    let messages = screen.take_messages();
    assert_eq!(messages[0], Msg::Gesture(DragPhase::Start));
    assert!(messages.contains(&Msg::Over(7, 50)));
    assert_eq!(
        messages[messages.len() - 2..],
        [Msg::Dropped(7), Msg::Gesture(DragPhase::End)]
    );
}

#[test]
fn a_zone_only_hears_about_what_it_accepts() {
    let mut screen = screen();
    screen.drag_to(key("word"), key("zone"));
    assert_eq!(screen.messages(), [Msg::Word("word")]);
}

#[test]
fn the_zone_shows_that_it_would_accept() {
    let mut screen = screen();
    carry(&mut screen, 50.0, 100.0);
    assert!(quad_filled(screen.scene(), BLUE).is_some());
    screen.move_pointer(50.0, 300.0);
    assert!(quad_filled(screen.scene(), BLUE).is_none());
    assert_eq!(screen.messages().last(), Some(&Msg::Away));
}

#[test]
fn escape_gives_up() {
    let mut screen = screen();
    carry(&mut screen, 50.0, 100.0);
    screen.take_messages();
    assert!(screen.press_key(Key::Escape));
    assert_eq!(
        screen.messages(),
        [Msg::Away, Msg::Gesture(DragPhase::Cancel)]
    );
    screen.release_button(PointerButton::Primary);
    screen.settle();
    assert_eq!(screen.messages().len(), 2, "nothing is dropped after that");
    assert_eq!(lifted(&screen), None);
}

#[test]
fn a_page_below_feels_nothing_while_the_gesture_goes_on() {
    let mut screen = screen();
    carry(&mut screen, 250.0, 200.0);
    screen.move_pointer(260.0, 210.0);
    assert_eq!(
        screen.messages().last(),
        Some(&Msg::Gesture(DragPhase::Move))
    );
    assert_eq!(screen.take_passthrough(), []);
    assert_eq!(screen.cursor(), Cursor::Grabbing);
    screen.release_button(PointerButton::Primary);
    screen.move_pointer(261.0, 210.0);
    assert_eq!(screen.take_passthrough().len(), 1, "until it ends");
}

#[test]
fn a_lifted_copy_follows_the_pointer_with_a_spring() {
    let mut screen = screen();
    carry(&mut screen, 150.0, 115.0);
    let first = lifted(&screen).unwrap();
    assert!(first.offset[0] < 60.0, "{first:?}");
    screen.advance(500.0);
    let copy = lifted(&screen).unwrap();
    assert!((copy.offset[0] - 100.0).abs() < 0.2 && (copy.offset[1] - 100.0).abs() < 0.2);
    assert!(copy.scale > 1.0 && copy.opacity < 1.0);
    assert!(screen.is_idle(), "nothing moves while the hand is still");
    let red = quads(screen.scene())
        .into_iter()
        .filter(|quad| (quad.rect.width - 100.0).abs() < 0.01);
    assert!(red.count() >= 3, "the tab itself is still there");
}

#[test]
fn an_element_chooses_how_it_is_lifted() {
    let shadow = Shadow {
        color: Color::BLACK,
        blur: 9.0,
        spread: 0.0,
        offset: [0.0, 4.0],
    };
    let mut screen: Harness<(), ()> = Harness::of(move || {
        let bare = row().key("tab").size(100.0, 30.0).draggable(Tab(7));
        column().child(bare.lift(Lift {
            hang: Point::new(4.0, 25.0),
            ..Lift::new(GREEN, shadow)
        }))
    });
    assert!(quad_filled(screen.scene(), GREEN).is_none());
    screen.hover(key("tab"));
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(60.0, 80.0);
    screen.advance(500.0);
    let surface = quad_filled(screen.scene(), GREEN).unwrap();
    assert_eq!(surface.shadow, Some(shadow));
    let [x, y] = lifted(&screen).unwrap().offset;
    assert!((x - 14.0).abs() < 0.2 && (y - 90.0).abs() < 0.2);
}

#[test]
fn the_copy_goes_back_when_nobody_wants_it() {
    let mut screen = screen();
    carry(&mut screen, 50.0, 300.0);
    screen.advance(500.0);
    screen.release_button(PointerButton::Primary);
    screen.advance(60.0);
    let copy = lifted(&screen).unwrap();
    assert!(copy.offset[1] > 1.0 && copy.offset[1] < 284.0);
    assert_eq!(
        quads(screen.scene())
            .iter()
            .filter(|quad| quad.rect.y < 1.0)
            .count(),
        1,
        "alone"
    );
    screen.settle();
    assert_eq!(lifted(&screen), None);
    assert!(quad_filled(screen.scene(), RED).is_some());
}

#[test]
fn the_view_may_remove_the_tab_on_the_way() {
    let mut screen = screen();
    carry(&mut screen, 50.0, 100.0);
    screen.set(|shown| *shown = false);
    screen.take_messages();
    screen.move_pointer(50.0, 90.0);
    screen.release_button(PointerButton::Primary);
    assert!(screen.messages().contains(&Msg::Dropped(7)));
    assert_eq!(
        screen.messages().last(),
        Some(&Msg::Gesture(DragPhase::End))
    );
    screen.settle();
    assert_eq!(lifted(&screen), None, "the copy fades away");
}

#[test]
fn the_copy_lands_where_the_view_put_the_tab() {
    let mut screen = Harness::new(vec![1_u64, 2, 3], |tabs: &Vec<u64>| {
        let tabs = tabs.iter().map(|id| {
            let row = row()
                .key(("tab", *id))
                .size(100.0, 30.0)
                .draggable(Tab(*id));
            row.fill(if *id == 1 { RED } else { GREEN })
        });
        let zone = column()
            .key("list")
            .on_drop(|tab: Carried<'_, Tab>| Msg::Dropped(tab.payload.0));
        column().align(Align::Start).child(zone.children(tabs))
    })
    .on_message(|tabs, message| {
        if let Msg::Dropped(id) = message {
            tabs.retain(|tab| *tab != id);
            tabs.push(id);
        }
    });
    screen.drag_by(key(("tab", 1)), 0.0, 40.0);
    assert_eq!(screen.state(), &[2, 3, 1]);
    screen.settle();
    assert!((quad_filled(screen.scene(), RED).unwrap().rect.y - 60.0).abs() < 0.01);
}

#[test]
fn holding_a_tab_near_the_end_of_a_list_scrolls_it() {
    let mut screen = Harness::<_, Msg>::of(|| {
        let rows = (0..30_u64).map(|id| {
            row()
                .key(("row", id))
                .height(20.0)
                .fill(GREEN)
                .draggable(Tab(id))
        });
        column().child(
            column()
                .key("list")
                .size(100.0, 100.0)
                .scroll_y()
                .children(rows),
        )
    });
    screen.move_pointer(50.0, 30.0);
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(50.0, 95.0);
    screen.advance(300.0);
    let first = screen.bounds(key(("row", 0))).y;
    assert!(first < -20.0, "{first}");
    screen.move_pointer(50.0, 50.0);
    screen.advance(300.0);
    let rest = screen.bounds(key(("row", 0))).y;
    screen.advance(300.0);
    assert!((screen.bounds(key(("row", 0))).y - rest).abs() < 0.01);
    assert!(rest < -20.0);
}

#[test]
fn losing_the_window_gives_up() {
    let mut screen = screen();
    carry(&mut screen, 50.0, 100.0);
    screen.input(Input::WindowFocused(false));
    assert_eq!(
        screen.messages().last(),
        Some(&Msg::Gesture(DragPhase::Cancel))
    );
}

#[test]
fn less_motion_drops_the_copy_at_once() {
    let mut screen = screen();
    screen.ui().set_reduced_motion(true);
    carry(&mut screen, 50.0, 300.0);
    assert!((lifted(&screen).unwrap().offset[1] - 285.0).abs() < 0.01);
    screen.release_button(PointerButton::Primary);
    assert_eq!(lifted(&screen), None);
    assert!(screen.is_idle());
}
