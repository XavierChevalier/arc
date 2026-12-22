use crate::support::assert_rect;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button, role};
use solstice_ui::{Buttons, Input, KeyInput, NativeKey, Passthrough, PointerButton, SurfaceEvent};

type Msg = &'static str;

/// A sidebar of 200 pixels next to a page.
fn browser(page: &u64) -> Element<Msg> {
    row()
        .align(Align::Stretch)
        .child(
            column()
                .width(200.0)
                .child(row().label("Back").height(30.0).on_click("back")),
        )
        .child(page_surface(*page).label("Page").fill_space())
}

fn events<S>(screen: &mut Harness<S, Msg>) -> Vec<SurfaceEvent> {
    let received = screen.take_passthrough();
    received.into_iter().map(|passed| passed.event).collect()
}

const HELD: Buttons = Buttons {
    primary: true,
    middle: false,
    secondary: false,
};

fn moved(x: f32, y: f32, buttons: Buttons) -> SurfaceEvent {
    SurfaceEvent::PointerMoved {
        position: Point::new(x, y),
        modifiers: Modifiers::NONE,
        buttons,
    }
}

#[test]
fn a_page_receives_the_pointer_in_its_own_coordinates() {
    let mut screen = Harness::new(7, browser);
    screen.move_pointer(210.0, 25.0);
    let expected = Passthrough {
        surface: 7,
        event: moved(10.0, 25.0, Buttons::default()),
    };
    assert_eq!(screen.take_passthrough(), [expected]);
    screen.move_pointer(10.0, 10.0);
    assert_eq!(events(&mut screen), [SurfaceEvent::PointerLeft]);
}

#[test]
fn clicks_in_a_page_are_counted_and_do_not_become_messages() {
    let mut screen = Harness::new(7, browser);
    screen.double_click(role(Role::WebView));
    let presses = events(&mut screen)
        .into_iter()
        .filter_map(|event| match event {
            SurfaceEvent::PointerPressed { clicks, .. } => Some(clicks),
            _ => None,
        });
    assert_eq!(presses.collect::<Vec<_>>(), [1, 2]);
    assert_eq!(screen.messages(), [] as [Msg; 0]);
}

#[test]
fn selecting_text_in_a_page_may_leave_the_page() {
    let mut screen = Harness::new(7, browser);
    screen.move_pointer(300.0, 100.0);
    screen.press_button(PointerButton::Primary);
    events(&mut screen);
    screen.move_pointer(50.0, 10.0);
    screen.release_button(PointerButton::Primary);
    let received = events(&mut screen);
    assert_eq!(received[0], moved(-150.0, 10.0, HELD));
    assert!(matches!(received[1], SurfaceEvent::PointerReleased { .. }));
    assert_eq!(received[2], SurfaceEvent::PointerLeft);
    assert!(!screen.find(button("Back")).disabled);
}

#[test]
fn a_page_receives_every_key_while_it_has_the_focus() {
    let mut screen = Harness::new(7, browser);
    screen.click(role(Role::WebView));
    let received = events(&mut screen);
    assert!(received.contains(&SurfaceEvent::Focused(true)));

    for key in [Key::Tab, Key::Escape, Key::from('a')] {
        assert!(screen.press_key(key.clone()));
        let received = events(&mut screen);
        assert!(matches!(&received[0], SurfaceEvent::KeyDown(input) if input.key == key));
        assert!(matches!(&received[1], SurfaceEvent::KeyUp(input) if input.key == key));
    }
    screen.input(Input::ImeCommit("é".into()));
    assert_eq!(events(&mut screen), [SurfaceEvent::ImeCommit("é".into())]);
}

#[test]
fn a_page_does_not_see_the_release_of_a_key_pressed_elsewhere() {
    let mut screen = Harness::new(7, browser);
    let enter = KeyInput::new(Key::Enter);
    screen.input(Input::KeyDown(enter.clone()));
    screen.click(role(Role::WebView));
    events(&mut screen);
    screen.input(Input::KeyUp(enter));
    assert_eq!(events(&mut screen), []);
}

#[test]
fn a_page_sees_the_release_of_a_key_whose_meaning_changed() {
    let physical = |key: char, modifiers| KeyInput {
        native: NativeKey {
            virtual_key: 65,
            scan_code: 30,
        },
        ..KeyInput::new((modifiers, Key::from(key)))
    };
    let mut screen = Harness::new(7, browser);
    screen.click(role(Role::WebView));
    screen.input(Input::KeyDown(physical('A', Modifiers::SHIFT)));
    events(&mut screen);
    let up = physical('a', Modifiers::NONE);
    screen.input(Input::KeyUp(up.clone()));
    assert_eq!(events(&mut screen), [SurfaceEvent::KeyUp(up)]);
}

#[test]
fn a_page_keeps_the_focus_when_a_button_is_clicked() {
    let mut screen = Harness::new(7, browser);
    screen.click(role(Role::WebView));
    events(&mut screen);
    screen.click(button("Back"));
    assert_eq!(screen.messages(), ["back"]);
    assert!(!events(&mut screen).contains(&SurfaceEvent::Focused(false)));
}

#[test]
fn pages_know_when_the_window_or_another_page_has_the_focus() {
    let mut screen = Harness::new(7, browser);
    screen.click(role(Role::WebView));
    events(&mut screen);
    screen.input(Input::WindowFocused(false));
    assert_eq!(events(&mut screen), [SurfaceEvent::Focused(false)]);
    screen.input(Input::WindowFocused(true));
    assert_eq!(events(&mut screen), [SurfaceEvent::Focused(true)]);

    screen.leave();
    screen.take_passthrough();
    screen.set(|page| *page = 8);
    let change = |surface: u64, focused: bool| Passthrough {
        surface,
        event: SurfaceEvent::Focused(focused),
    };
    assert_eq!(
        screen.take_passthrough(),
        [change(7, false), change(8, true)]
    );
}

#[test]
fn the_wheel_over_a_page_belongs_to_the_page() {
    let mut screen = Harness::new(7, browser);
    screen.swipe(role(Role::WebView), 0.0, -12.0);
    let received = events(&mut screen);
    let expected = SurfaceEvent::Wheel {
        position: Point::new(300.0, 300.0),
        delta: Point::new(0.0, -12.0),
        precise: true,
        modifiers: Modifiers::NONE,
    };
    assert_eq!(received.last(), Some(&expected));
}

#[test]
fn a_page_knows_when_fingers_rest_on_the_touchpad() {
    let mut screen = Harness::new(7, browser);
    screen.hover(role(Role::WebView));
    events(&mut screen);
    screen.input(Input::FingersResting(true));
    screen.input(Input::FingersResting(false));
    let expected = [true, false].map(SurfaceEvent::FingersResting);
    assert_eq!(events(&mut screen), expected);
}

#[test]
fn a_pinch_over_a_page_is_the_wheel_that_pages_zoom_with() {
    let mut screen = Harness::new(7, browser);
    screen.hover(role(Role::WebView));
    events(&mut screen);
    screen.input(Input::Pinch(1.0));
    screen.input(Input::Pinch(-0.5));
    let turns: Vec<_> = events(&mut screen)
        .into_iter()
        .map(|event| match event {
            SurfaceEvent::Wheel {
                delta,
                precise: true,
                modifiers: Modifiers::CONTROL,
                ..
            } => delta.y,
            other => panic!("{other:?} is not a zoom"),
        })
        .collect();
    // Twice as large, then half as large.
    assert!((turns[0] - 69.3).abs() < 0.1, "{turns:?}");
    assert!((turns[0] + turns[1]).abs() < 0.001, "{turns:?}");
    // Nobody holds Control.
    screen.swipe(role(Role::WebView), 0.0, -12.0);
    assert!(matches!(
        events(&mut screen).last(),
        Some(SurfaceEvent::Wheel {
            modifiers: Modifiers::NONE,
            ..
        })
    ));
}

#[test]
fn what_floats_over_a_page_receives_the_pointer_instead() {
    let mut screen = Harness::<_, Msg>::of(|| {
        column().child(
            page_surface(1).fill_space().child(
                row()
                    .label("Find")
                    .absolute()
                    .right(0.0)
                    .size(100.0, 40.0)
                    .fill(Color::WHITE)
                    .on_click("find"),
            ),
        )
    });
    screen.click(button("Find"));
    assert_eq!(screen.messages(), ["find"]);
    assert_eq!(events(&mut screen), []);
}

#[test]
fn a_shrunken_page_still_receives_its_own_coordinates() {
    let mut screen =
        Harness::<_, Msg>::of(|| column().child(page_surface(1).size(800.0, 600.0).scale(0.5)));
    screen.move_pointer(200.0, 150.0);
    assert_eq!(events(&mut screen), [moved(0.0, 0.0, Buttons::default())]);
}

#[test]
fn the_shell_learns_the_place_of_each_page() {
    let screen = Harness::new(7, browser);
    let surfaces = &screen.frame().surfaces;
    assert_eq!(surfaces.len(), 1);
    assert_eq!((surfaces[0].surface, surfaces[0].visible), (7, true));
    assert_rect(surfaces[0].rect, 200.0, 0.0, 600.0, 600.0);
}
