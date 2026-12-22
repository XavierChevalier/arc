//! Styles that go from one value to another.

use crate::support::{RED, quad_filled, quads, runs};
use proptest::prelude::*;
use solstice_ui::prelude::*;
use solstice_ui::scene::{Command, Fill};
use solstice_ui::testing::{Harness, button, key};

/// The colour of the only box on screen.
fn fill<S>(screen: &Harness<S, ()>) -> Option<Color> {
    match quads(screen.scene()).first()?.fill {
        Fill::Solid(color) => Some(color),
        Fill::Linear { .. } => None,
    }
}

fn width_of(width: &f32) -> Element<()> {
    let bar = row().key("bar").height(10.0).fill(RED);
    row().child(bar.width(*width).transition(motion::ROWS))
}

fn bar(screen: &Harness<f32, ()>) -> f32 {
    screen.bounds(key("bar")).width
}

#[test]
fn a_size_reaches_its_new_value_little_by_little() {
    let mut screen = Harness::new(100.0, width_of);
    assert!(
        (bar(&screen) - 100.0).abs() < 0.01,
        "nothing moves at first"
    );
    assert!(screen.is_idle());

    screen.set(|width| *width = 200.0);
    let mut last = bar(&screen);
    assert!(last < 120.0, "{last}");
    for _ in 0..5 {
        screen.advance(17.0);
        assert!(bar(&screen) > last);
        last = bar(&screen);
    }
    screen.settle();
    assert!((bar(&screen) - 200.0).abs() < f32::EPSILON);
}

#[test]
fn a_movement_can_be_turned_back_on_the_way() {
    let mut screen = Harness::new(100.0, width_of);
    screen.set(|width| *width = 200.0);
    screen.advance(60.0);
    let turning = bar(&screen);
    screen.set(|width| *width = 100.0);
    assert!((bar(&screen) - turning).abs() < 1.5, "no jump");
    screen.settle();
    assert!((bar(&screen) - 100.0).abs() < f32::EPSILON);
}

#[test]
fn hovering_blends_the_colour_in_and_out() {
    let mut screen = Harness::of(|| {
        let action = row()
            .label("Go")
            .size(80.0, 30.0)
            .on_click(())
            .when_hovered(|s| s.fill(RED))
            .transition(motion::TOUCH);
        column().align(Align::Start).child(action)
    });
    assert_eq!(fill(&screen), None);
    screen.hover(button("Go"));
    screen.advance(50.0);
    let color = fill(&screen).unwrap();
    assert!(color.a > 0.05 && color.a < 0.95, "{color:?}");
    assert!(
        (color.r - 1.0).abs() < 0.01,
        "it is red from the start: {color:?}"
    );
    screen.settle();
    assert_eq!(fill(&screen), Some(RED));

    screen.leave();
    screen.advance(50.0);
    assert!(fill(&screen).unwrap().a < 0.95);
    screen.settle();
    assert_eq!(fill(&screen), None);
}

#[test]
fn only_the_chosen_properties_are_animated() {
    let mut screen = Harness::<_, ()>::new(false, |wide: &bool| {
        let (width, height) = if *wide { (200.0, 50.0) } else { (100.0, 10.0) };
        let bar = row().key("bar").size(width, height);
        row().child(bar.transition_of([Property::Width], motion::ROWS))
    });
    screen.set(|wide| *wide = true);
    let bounds = screen.bounds(key("bar"));
    assert!(bounds.width < 150.0 && (bounds.height - 50.0).abs() < 0.01);
}

#[test]
fn the_latest_motion_given_to_a_property_wins() {
    let mut screen = Harness::<_, ()>::new(100.0, |width: &f32| {
        let bar = row().key("bar").size(*width, 10.0);
        let bar = bar
            .transition(motion::ROWS)
            .transition_of([Property::Width], solstice_ui::motion::Motion::Instant);
        row().child(bar)
    });
    screen.set(|width| *width = 200.0);
    assert!((bar(&screen) - 200.0).abs() < 0.01);
}

#[test]
fn a_text_does_not_lag_behind_the_colour_of_its_parent() {
    let mut screen = Harness::<_, ()>::new(Color::BLACK, |color: &Color| {
        let label = text("Label").transition(motion::TOUCH);
        column().child(
            row()
                .color(*color)
                .transition(motion::TOUCH)
                .child(label)
                .child("plain"),
        )
    });
    screen.set(|color| *color = Color::WHITE);
    for _ in 0..10 {
        screen.advance(17.0);
        let runs = runs(screen.scene());
        assert_eq!(runs[0].color, runs[1].color);
    }
}

#[test]
fn a_gradient_can_become_another() {
    let sky = |evening: &bool| {
        let (from, to) = if *evening { (0.8, 0.2) } else { (0.2, 0.8) };
        let grey = |level| Color {
            r: level,
            g: level,
            b: level,
            a: 1.0,
        };
        let stops = [(0.0, grey(from)), (1.0, grey(to))];
        column().child(
            row()
                .size(50.0, 50.0)
                .fill(linear_gradient(180.0, stops))
                .transition(motion::SIDEBAR),
        )
    };
    let mut screen = Harness::<_, ()>::new(false, sky);
    screen.set(|evening| *evening = true);
    screen.advance(80.0);
    let Fill::Linear { stops, .. } = &quads(screen.scene())[0].fill else {
        panic!("the gradient is gone");
    };
    assert!(
        stops[0].color.r > 0.25 && stops[0].color.r < 0.75,
        "{stops:?}"
    );
}

#[test]
fn units_without_anything_in_between_change_at_once() {
    let mut screen = Harness::<_, ()>::new(false, |half: &bool| {
        let bar = row().key("bar").height(10.0).transition(motion::ROWS);
        row().child(if *half {
            bar.width(percent(50.0))
        } else {
            bar.width(100.0)
        })
    });
    screen.set(|half| *half = true);
    assert!((screen.bounds(key("bar")).width - 400.0).abs() < 0.01);
}

#[test]
fn less_motion_keeps_only_a_short_fade() {
    let mut screen = Harness::<_, ()>::new(false, |changed: &bool| {
        let bar = row()
            .key("bar")
            .height(10.0)
            .fill(RED)
            .transition(motion::ROWS);
        row().child(if *changed {
            bar.width(200.0).opacity(0.5)
        } else {
            bar.width(100.0)
        })
    });
    screen.ui().set_reduced_motion(true);
    screen.set(|changed| *changed = true);
    assert!((screen.bounds(key("bar")).width - 200.0).abs() < 0.01);
    screen.advance(60.0);
    let halfway = fill_alpha(&screen);
    assert!(halfway > 0.5 && halfway < 1.0, "{halfway}");
    screen.advance(70.0);
    assert!(screen.is_idle());
    assert!((fill_alpha(&screen) - 0.5).abs() < 1e-3);
}

fn fill_alpha(screen: &Harness<bool, ()>) -> f32 {
    fill(screen).map_or(0.0, |color| color.a)
}

#[test]
fn a_gauge_goes_through_the_values_in_between() {
    let mut screen = Harness::<_, ()>::new(0.0, |value: &f32| {
        let paint = |value: f32, area: Rect, scene: &mut solstice_ui::scene::Scene| {
            scene.push(Command::Icon(solstice_ui::scene::Icon {
                name: "level",
                rect: Rect::new(area.x, area.y, value, 1.0),
                color: RED,
            }));
        };
        column().child(gauge(*value, motion::PANELS, paint).size(100.0, 10.0))
    });
    let level = |screen: &Harness<f32, ()>| {
        let mut commands = screen.scene().commands.iter();
        let level = commands.find_map(|command| match command {
            Command::Icon(icon) => Some(icon.rect.width),
            _ => None,
        });
        level.unwrap()
    };
    screen.set(|value| *value = 80.0);
    screen.advance(60.0);
    assert!(level(&screen) > 1.0 && level(&screen) < 79.0);
    screen.settle();
    assert!((level(&screen) - 80.0).abs() < 0.01);
}

#[test]
fn clockwork_never_rests_unless_nobody_sees_it() {
    let spinner = || clockwork::<()>(|_, _, _| ()).square(20.0);
    let mut screen = Harness::<_, ()>::new(0.0, move |top: &f32| {
        column().child(spinner().margin_top(*top))
    });
    assert!(!screen.is_idle());
    screen.set(|top| *top = 5000.0);
    assert!(screen.is_idle(), "out of the window");
    screen.set(|top| *top = 0.0);
    screen.ui().set_reduced_motion(true);
    screen.refresh();
    assert!(screen.is_idle(), "less motion");
}

#[test]
fn the_application_can_animate_a_number_by_name() {
    use solstice_ui::{Fonts, Time, Ui, Viewport, Wake};
    let mut ui = Ui::<()>::new(Fonts::embedded());
    let window = Viewport::new(100.0, 100.0, 1.0);
    let mut draw = |goal: f32, millis: f64| {
        let now = Time::from_millis(millis);
        let value = ui.animate("sidebar", goal, motion::SIDEBAR, now);
        (value, ui.frame(column(), window, now).wake)
    };
    assert_eq!(draw(1.0, 0.0), (1.0, Wake::Idle));
    let (value, wake) = draw(0.0, 10.0);
    assert!((value - 1.0).abs() < 0.01 && wake == Wake::Now);
    let (value, _) = draw(0.0, 100.0);
    assert!(value > 0.1 && value < 0.9, "{value}");
    assert_eq!(draw(0.0, 3000.0), (0.0, Wake::Idle));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn the_frame_rate_does_not_change_the_movement(
        frames in prop::collection::vec(1.0_f64..40.0, 1..12),
        from in 20.0_f32..300.0, to in 20.0_f32..300.0,
    ) {
        let total: f64 = frames.iter().sum();
        let widths = [frames, vec![total]].map(|frames| {
            use solstice_ui::{Fonts, Time, Ui, Viewport};
            let mut ui = Ui::<()>::new(Fonts::embedded());
            let window = Viewport::new(400.0, 100.0, 4.0);
            ui.frame(width_of(&from), window, Time::ZERO);
            ui.frame(width_of(&to), window, Time::ZERO);
            let mut now = Time::ZERO;
            let mut scene = None;
            for frame in frames {
                now = now + frame;
                scene = Some(ui.frame(width_of(&to), window, now).scene);
            }
            quad_filled(&scene.unwrap(), RED).unwrap().rect.width
        });
        prop_assert!((widths[0] - widths[1]).abs() < 0.3, "{widths:?}");
    }
}

#[test]
fn a_gradient_turns_the_shortest_way() {
    let sky = |angle: &f32| {
        let stops = [(0.0, Color::BLACK), (1.0, Color::WHITE)];
        let sky = row().size(50.0, 50.0).fill(linear_gradient(*angle, stops));
        column().child(sky.transition(motion::SIDEBAR))
    };
    let mut screen = Harness::<_, ()>::new(350.0, sky);
    screen.set(|angle| *angle = 20.0);
    for _ in 0..60 {
        let Fill::Linear { angle, .. } = quads(screen.scene())[0].fill else {
            panic!("the sky is a gradient");
        };
        // 350, 360, 380 and so on, or -10, 0, 20: never through the other side.
        let from_noon = (angle + 180.0).rem_euclid(360.0) - 180.0;
        assert!((-12.0..=24.0).contains(&from_noon), "{angle}");
        screen.advance(17.0);
    }
}

/// A sheet moved by a finger while `Some`, and by a spring towards its place otherwise.
#[expect(
    clippy::ref_option,
    reason = "a view borrows the whole state of its screen"
)]
fn held_sheet(finger: &Option<f32>) -> Element<()> {
    let motion = match finger {
        Some(_) => motion::Motion::Held,
        None => motion::SIDEBAR,
    };
    let sheet = row().key("sheet").square(10.0).fill(RED);
    let sheet = sheet.offset(finger.unwrap_or(0.0), 0.0);
    row().child(sheet.transition_of([Property::Offset], motion))
}

fn sheet_at(screen: &Harness<Option<f32>, ()>) -> f32 {
    screen.bounds(key("sheet")).x
}

#[test]
fn what_a_finger_holds_is_exactly_under_it() {
    let mut screen = Harness::new(None, held_sheet);
    for step in 1..6_u8 {
        let finger = f32::from(step) * 12.0;
        screen.set(|held| *held = Some(finger));
        assert!((sheet_at(&screen) - finger).abs() < 0.01);
        screen.advance(16.0);
    }
    assert!(screen.is_idle(), "a finger at rest moves nothing");
}

#[test]
fn a_finger_takes_a_moving_sheet_where_it_is() {
    let mut screen = Harness::new(Some(200.0), held_sheet);
    screen.set(|held| *held = None);
    screen.advance(80.0);
    let caught = sheet_at(&screen);
    assert!(caught > 20.0 && caught < 180.0, "on its way: {caught}");
    screen.set(|held| *held = Some(2.0));
    assert!((sheet_at(&screen) - caught).abs() < 4.0, "it jumped");
    screen.settle();
    assert!((sheet_at(&screen) - 2.0).abs() < 0.1);
}

#[test]
fn a_sheet_that_is_thrown_goes_on_at_the_speed_of_the_finger() {
    let mut screen = Harness::new(Some(0.0), held_sheet);
    for step in 1..=5_u8 {
        screen.advance(16.0);
        screen.set(|held| *held = Some(f32::from(step) * 16.0));
    }
    screen.advance(16.0);
    let released = sheet_at(&screen);
    screen.set(|held| *held = None);
    screen.advance(16.0);
    assert!(sheet_at(&screen) > released + 6.0, "it stopped dead");
    screen.settle();
    assert!(sheet_at(&screen).abs() < 0.1);
}
