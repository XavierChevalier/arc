//! The ready-made controls, used as a person would.

use crate::support::{quad_filled, quads, runs};
use solstice_ui::accesskit::Action;
use solstice_ui::controls::{
    ButtonLook, Tokens, Tone, badge, button, checkbox, icon_button, progress_bar, progress_ring,
    segmented, slider, switch, text_input, toast, toasts, tooltip, with_icon, with_problem,
};
use solstice_ui::gallery;
use solstice_ui::prelude::*;
use solstice_ui::scene::Command;
use solstice_ui::testing::{Harness, button as named, label, role};

fn tokens() -> Tokens {
    gallery::light()
}

fn page<M>(child: Element<M>) -> Element<M> {
    column().align(Align::Start).padding(20.0).child(child)
}

#[test]
fn a_button_says_what_it_does_and_does_it() {
    let mut screen = Harness::of(|| {
        let save = button(&tokens(), ButtonLook::Primary, "Save").on_click("save");
        page(with_icon(&tokens(), save, "check"))
    });
    screen.click(named("Save"));
    screen.press_key(Key::Tab);
    screen.press_key(Key::Enter);
    assert_eq!(screen.messages(), ["save", "save"]);
    assert_eq!(screen.dump(), "Button \"Save\" focused\n");
}

#[test]
fn a_disabled_button_does_nothing_and_looks_so() {
    let mut screen = Harness::of(|| {
        page(
            button(&tokens(), ButtonLook::Primary, "Save")
                .on_click("save")
                .disabled(true),
        )
    });
    let bounds = screen.bounds(named("Save"));
    screen.click_at(bounds.x + 5.0, bounds.y + 5.0);
    screen.press_key(Key::Tab);
    assert!(screen.focused().is_none());
    assert_eq!(screen.messages(), [] as [&str; 0]);
    assert!(quad_filled(screen.scene(), tokens().colors.accent).is_none());
}

#[test]
fn an_icon_button_explains_itself() {
    let mut screen = Harness::of(|| page(icon_button(&tokens(), "reload", "Reload").on_click(())));
    screen.ui().set_tooltip_view(tooltip(&tokens()));
    screen.hover(named("Reload"));
    screen.advance(1000.0);
    assert_eq!(screen.tooltip(), Some("Reload"));
    let words = runs(screen.scene());
    assert_eq!(
        words.last().map(|run| run.color),
        Some(tokens().colors.text)
    );
}

#[test]
fn the_keyboard_shows_where_the_focus_is_on_every_control() {
    type Build = fn() -> Element<f32>;
    let controls: [Build; 7] = [
        || button(&tokens(), ButtonLook::Primary, "A").on_click(0.0),
        || button(&tokens(), ButtonLook::Quiet, "A").on_click(0.0),
        || switch(&tokens(), "A", true, 0.0),
        || checkbox(&tokens(), "A", true, 0.0),
        || segmented(&tokens(), "A", [("One", 0.0), ("Two", 1.0)], 0),
        || {
            slider(&tokens(), "A", Adjustable::new(0.5, 0.0..=1.0), |value| {
                value
            })
        },
        || text_input(&tokens(), "A", text_field("")),
    ];
    for (rank, build) in controls.into_iter().enumerate() {
        let mut screen = Harness::of(move || page(build()));
        let before = screen.scene().clone();
        screen.press_key(Key::Tab);
        screen.settle();
        let shapes = |scene| quads(scene).into_iter().cloned().collect::<Vec<_>>();
        assert_ne!(shapes(&before), shapes(screen.scene()), "control {rank}");
    }
}

#[test]
fn a_switch_slides_from_off_to_on() {
    let view = |on: &bool| page(switch(&tokens(), "Sounds", *on, ()));
    let mut screen = Harness::new(false, view).on_message(|on, ()| *on = !*on);
    let thumb = |screen: &Harness<bool, ()>| quads(screen.scene())[1].rect.x;
    let start = thumb(&screen);
    screen.click(role(Role::Switch));
    screen.advance(40.0);
    let halfway = thumb(&screen);
    screen.settle();
    let end = thumb(&screen);
    assert!(start < halfway && halfway < end, "{start} {halfway} {end}");
    assert_eq!(screen.find("Sounds").checked, Some(true));
    screen.press_key(Key::Tab);
    screen.press_key(Key::Space);
    assert!(!screen.state());
}

#[test]
fn the_words_of_a_checkbox_tick_it_too() {
    let view = |on: &bool| page(checkbox(&tokens(), "Remember", *on, ()));
    let mut screen = Harness::new(false, view).on_message(|on, ()| *on = !*on);
    let bounds = screen.bounds(role(Role::CheckBox));
    screen.click_at(bounds.right() - 10.0, bounds.y + 8.0);
    assert_eq!(screen.find("Remember").checked, Some(true));
    assert_eq!(screen.dump(), "CheckBox \"Remember\" on\n");
}

#[test]
fn a_segmented_control_is_a_single_stop_moved_with_arrows() {
    let view = |chosen: &usize| {
        let choices = ["Day", "Week", "Month"].into_iter().zip(0..);
        let period = segmented(&tokens(), "Period", choices, *chosen);
        column()
            .align(Align::Start)
            .child(period)
            .child(row().key("end").size(9.0, 9.0).focusable())
    };
    let mut screen = Harness::new(0, view).on_message(|chosen, rank: usize| *chosen = rank);
    let widths = ["Day", "Week", "Month"].map(|name| screen.bounds(name).width);
    assert!(
        widths.iter().all(|width| (width - widths[2]).abs() < 1.0),
        "{widths:?}"
    );
    screen.press_key(Key::Tab);
    screen.press_key(Key::ArrowRight);
    screen.press_key(Key::ArrowRight);
    assert_eq!(*screen.state(), 2);
    assert!(screen.is_focused("Month"));
    assert_eq!(screen.find("Month").checked, Some(true));
    screen.settle();
    let pill = quad_filled(screen.scene(), tokens().colors.selected)
        .unwrap()
        .rect;
    assert!((pill.x - screen.bounds("Month").x).abs() < 1.0);
    screen.press_key(Key::Tab);
    assert!(!screen.is_focused("Month"));
}

#[test]
fn the_thumb_of_a_slider_is_under_the_pointer() {
    let view = |value: &f32| {
        let value = Adjustable::new(*value, 0.0..=1.0).step(0.01);
        page(slider(&tokens(), "Zoom", value, |value| value))
    };
    let mut screen = Harness::new(0.0, view).on_message(|value, new| *value = new);
    let bounds = screen.bounds(role(Role::Slider));
    for share in [0.25, 0.5, 0.9] {
        let x = bounds.x + 8.0 + share * (bounds.width - 16.0);
        screen.click_at(x, bounds.y + 10.0);
        assert!((screen.state() - share).abs() < 0.011);
        let thumb = quads(screen.scene()).last().unwrap().rect;
        assert!((thumb.center()[0] - x).abs() < 1.6, "{thumb:?} for {x}");
    }
}

#[test]
fn a_text_input_says_what_is_wrong() {
    let view = |text: &String| {
        let field = text_field(text.clone())
            .placeholder("Name")
            .on_change(|text| text);
        let problem = text.is_empty().then_some("Give it a name");
        page(with_problem(
            &tokens(),
            text_input(&tokens(), "Name", field),
            problem,
        ))
    };
    let mut screen = Harness::new(String::new(), view).on_message(|state, text| *state = text);
    assert!(screen.exists(label("Give it a name")));
    assert_eq!(
        screen.find("Name").description.as_deref(),
        Some("Give it a name")
    );
    screen.click("Name");
    screen.type_text("Sol");
    screen.settle();
    assert!(!screen.exists(label("Give it a name")));
    assert_eq!(screen.state(), "Sol");
}

#[test]
fn a_progress_bar_grows_and_tells_how_far_it_is() {
    let view = |done: &Option<f32>| {
        let bar = progress_bar(&tokens(), "Download", *done);
        column()
            .child(bar)
            .child(progress_ring(&tokens(), "Upload", *done))
    };
    let mut screen = Harness::<_, ()>::new(Some(0.0), view);
    screen.set(|done| *done = Some(0.5));
    assert!(!screen.is_idle());
    screen.settle();
    let bar = quad_filled(screen.scene(), tokens().colors.accent)
        .unwrap()
        .rect;
    assert!((bar.width - 400.0).abs() < 1.0, "{bar:?}");
    let update = screen.ui().accessibility_tree();
    let described = update
        .nodes
        .iter()
        .filter(|(_, node)| node.numeric_value() == Some(0.5));
    assert_eq!(described.count(), 2);

    // Nobody knows how long: it moves as long as it is there.
    screen.set(|done| *done = None);
    screen.advance(500.0);
    assert!(!screen.is_idle());
}

#[test]
fn a_ring_draws_the_part_that_is_done() {
    let arc = |done: f32| {
        let screen = Harness::<(), ()>::of(move || page(progress_ring(&tokens(), "A", Some(done))));
        let strokes = screen
            .scene()
            .commands
            .iter()
            .filter_map(|command| match command {
                Command::Stroke(stroke) => Some(stroke.points.len()),
                _ => None,
            });
        strokes.collect::<Vec<_>>()
    };
    assert_eq!(arc(0.0).len(), 1, "only the groove");
    let (half, whole) = (arc(0.5), arc(1.0));
    assert!(half[1] < whole[1] && whole[1] == whole[0]);
}

#[test]
fn a_badge_is_at_least_a_disc() {
    let screen = Harness::<(), ()>::of(|| page(badge(&tokens(), Tone::Accent, "1").key("badge")));
    let bounds = screen.bounds(solstice_ui::testing::key("badge"));
    assert!((bounds.width - 18.0).abs() < 0.01 && (bounds.height - 18.0).abs() < 0.01);
}

#[test]
fn messages_stack_and_leave_the_rest_reachable() {
    let view = |shown: &Vec<&'static str>| {
        let messages = shown.iter().map(|words| {
            let undo = button(&tokens(), ButtonLook::Quiet, "Undo").on_click("undo");
            let toast = toast(&tokens(), Tone::Success, *words)
                .key(*words)
                .child(undo);
            toast.expires_after(4000.0, words)
        });
        let behind = row().label("Page").full().on_click("page");
        column().child(behind).child(toasts(messages))
    };
    let mut screen = Harness::new(vec!["Archived", "Moved"], view)
        .on_message(|shown, gone| shown.retain(|words| *words != gone));
    let (first, second) = (screen.bounds("Archived"), screen.bounds("Moved"));
    assert!(first.bottom() < second.y && second.bottom() < 600.0);
    screen.click_at(20.0, first.y);
    assert_eq!(screen.take_messages(), ["page"]);
    screen.click(named("Undo").within("Moved"));
    assert_eq!(screen.take_messages(), ["undo"]);
    screen.leave();
    screen.ui().clear_focus();
    screen.refresh();
    screen.advance(5000.0);
    assert!(screen.state().is_empty(), "{:?}", screen.state());
    assert!(screen.is_idle());
}

#[test]
fn controls_answer_assistive_technologies() {
    let view = |on: &bool| page(switch(&tokens(), "Sounds", *on, ()));
    let mut screen = Harness::new(false, view).on_message(|on, ()| *on = !*on);
    screen.assist("Sounds", Action::Click, None);
    assert!(*screen.state());
}

#[test]
fn a_message_is_as_wide_as_its_words() {
    let words = "No connection. Check the network, then try again.";
    let screen = Harness::<(), ()>::of(move || {
        let short = toast(&tokens(), Tone::Info, "Saved").key("short");
        let long = toast(&tokens(), Tone::Danger, words).key("long");
        column().child(toasts([short, long]))
    });
    let (short, long) = (screen.bounds("Saved"), screen.bounds(words));
    assert!(
        short.width < 120.0 && long.width > 300.0,
        "{short:?} {long:?}"
    );
    assert!(long.height < 60.0, "on one or two lines");
}

#[test]
fn the_thumb_of_a_switch_is_in_the_middle_of_its_height() {
    let screen = Harness::<(), ()>::of(|| page(switch(&tokens(), "Sounds", false, ())));
    let shapes = quads(screen.scene());
    let middles = [shapes[0].rect.center()[1], shapes[1].rect.center()[1]];
    assert!((middles[0] - middles[1]).abs() < 0.01, "{middles:?}");
}

#[test]
fn a_group_where_nothing_is_chosen_can_still_be_reached_and_used() {
    let mut screen = Harness::new(None, |chosen: &Option<usize>| {
        let sides = [("Left", 0), ("Middle", 1), ("Right", 2)];
        page(segmented(
            &tokens(),
            "Side",
            sides,
            chosen.unwrap_or(usize::MAX),
        ))
    })
    .on_message(|chosen, side| *chosen = Some(side));
    assert!(
        screen
            .find_all(role(Role::RadioButton))
            .iter()
            .all(|side| side.checked == Some(false))
    );
    screen.press_key(Key::Tab);
    assert!(screen.is_focused("Left"));
    screen.press_key(Key::ArrowRight);
    assert_eq!(*screen.state(), Some(1));
}
