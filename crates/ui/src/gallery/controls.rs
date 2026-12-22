//! Controls that stay in their place.

use super::{Stage, Story};
use crate::controls::{
    ButtonLook, Tokens, Tone, badge, button, checkbox, icon_button, progress_bar, progress_ring,
    segmented, separator, shortcut_hint, slider, switch, text_input, vertical_separator, with_icon,
    with_problem,
};
use crate::element::{Adjustable, Element, column, row, text, text_field};
use crate::input::{Key, Modifiers, PointerButton};
use crate::style::LayoutStyle;

pub(super) fn stories() -> Vec<Story> {
    vec![
        Story::new("buttons", 480.0, 116.0, buttons),
        Story::new("button-hovered", 480.0, 116.0, buttons).posed(|stage| stage.hover("Save")),
        Story::new("button-pressed", 480.0, 116.0, buttons).posed(|stage| {
            stage.hover("Cancel");
            stage.press_button(PointerButton::Primary);
        }),
        Story::new("button-focused", 480.0, 116.0, buttons).posed(tabs(1)),
        Story::new("icon-buttons", 200.0, 96.0, icon_buttons).posed(|stage| {
            stage.hover("Reload");
            stage.advance(1000.0);
        }),
        Story::new("toggles", 360.0, 170.0, toggles),
        Story::new("toggles-focused", 360.0, 170.0, toggles).posed(tabs(3)),
        Story::new("segmented", 320.0, 110.0, segments).posed(tabs(1)),
        Story::new("sliders", 240.0, 160.0, sliders).posed(|stage| stage.hover("Zoom")),
        Story::new("progress", 240.0, 90.0, progress),
        Story::new("progress-unknown", 240.0, 60.0, waiting)
            .posed(|stage| stage.advance(1000.0))
            .moving(),
        Story::new("marks", 420.0, 120.0, marks),
        Story::new("text-inputs", 320.0, 250.0, inputs),
        Story::new("text-input-hovered", 320.0, 250.0, inputs).posed(|stage| stage.hover("Name")),
        Story::new("text-input-selection", 320.0, 250.0, inputs).posed(|stage| {
            stage.click("Name");
            stage.press_key((Modifiers::CONTROL, Key::Character('a'.into())));
        }),
        Story::new("text-input-completion", 320.0, 64.0, completion).posed(|stage| {
            stage.click("Address");
            stage.press_key(Key::End);
        }),
        Story::new("text-input-composition", 320.0, 250.0, inputs).posed(|stage| {
            stage.click("Empty");
            stage.compose("kyo");
        }),
        Story::new("text-area", 320.0, 130.0, area).posed(|stage| {
            stage.click("Notes");
            stage.press_key((Modifiers::CONTROL, Key::Home));
            stage.press_key((Modifiers::SHIFT, Key::ArrowDown));
        }),
    ]
}

/// Presses Tab a few times.
fn tabs(count: usize) -> impl Fn(&mut Stage) {
    move |stage| {
        for _ in 0..count {
            stage.press_key(Key::Tab);
        }
    }
}

const LOOKS: [(ButtonLook, &str); 4] = [
    (ButtonLook::Primary, "Save"),
    (ButtonLook::Plain, "Cancel"),
    (ButtonLook::Quiet, "Skip"),
    (ButtonLook::Danger, "Delete"),
];

fn buttons(tokens: &Tokens) -> Element<()> {
    let line = |disabled: bool| {
        let buttons = LOOKS.map(|(look, words)| button(tokens, look, words));
        let new = with_icon(tokens, button(tokens, ButtonLook::Plain, "New tab"), "plus");
        let buttons = buttons.into_iter().chain([new]);
        let buttons = buttons.map(move |button| button.on_click(()).disabled(disabled));
        row().gap(10.0).children(buttons)
    };
    // Only the first line can be found by name.
    column()
        .gap(16.0)
        .child(line(false))
        .child(line(true).decorative())
}

fn icon_buttons(tokens: &Tokens) -> Element<()> {
    let buttons = [("back", "Back"), ("reload", "Reload"), ("dots", "More")];
    let buttons = buttons.map(|(name, words)| icon_button(tokens, name, words).on_click(()));
    let last = icon_button(tokens, "forward", "Forward")
        .on_click(())
        .disabled(true);
    row().gap(4.0).children(buttons).child(last)
}

fn toggles(tokens: &Tokens) -> Element<()> {
    let switches = row()
        .gap(16.0)
        .child(switch(tokens, "Sounds", false, ()))
        .child(switch(tokens, "Badges", true, ()))
        .child(switch(tokens, "Sync", false, ()).disabled(true))
        .child(switch(tokens, "Updates", true, ()).disabled(true));
    column()
        .gap(8.0)
        .child(switches)
        .child(checkbox(
            tokens,
            "Ask before closing several tabs",
            true,
            (),
        ))
        .child(checkbox(tokens, "Open links in the background", false, ()))
        .child(checkbox(tokens, "Managed by your organisation", true, ()).disabled(true))
}

fn segments(tokens: &Tokens) -> Element<()> {
    let themes = [("Light", ()), ("Dark", ()), ("System", ())];
    let sides = [("Left", ()), ("Right", ())];
    column()
        .gap(16.0)
        .align(crate::Align::Start)
        .child(segmented(tokens, "Appearance", themes, 1))
        .child(segmented(tokens, "Side", sides, 0))
}

fn sliders(tokens: &Tokens) -> Element<()> {
    let slide = |name: &'static str, value: f32| {
        slider(tokens, name, Adjustable::new(value, 0.0..=1.0), |_| ())
    };
    column()
        .gap(10.0)
        .child(slide("Empty", 0.0))
        .child(slide("Zoom", 0.4))
        .child(slide("Full", 1.0))
        .child(slide("Locked", 0.6).disabled(true))
}

fn progress(tokens: &Tokens) -> Element<()> {
    let rings = [0.0, 0.3, 0.75, 1.0].map(|done| progress_ring(tokens, "Update", Some(done)));
    column()
        .gap(12.0)
        .width(200.0)
        .child(progress_bar(tokens, "Download", Some(0.62)))
        .child(progress_bar(tokens, "Upload", Some(0.0)))
        .child(row().gap(10.0).children(rings))
}

fn waiting(tokens: &Tokens) -> Element<()> {
    let bar = progress_bar(tokens, "Loading", None).width(150.0);
    row()
        .gap(12.0)
        .child(bar)
        .child(progress_ring(tokens, "Loading", None))
}

fn marks(tokens: &Tokens) -> Element<()> {
    let badges = [
        (Tone::Neutral, "3"),
        (Tone::Accent, "New"),
        (Tone::Info, "12"),
        (Tone::Success, "Secure"),
        (Tone::Warning, "Beta"),
        (Tone::Danger, "99+"),
    ];
    let badges = badges.map(|(tone, words)| badge(tokens, tone, words));
    let hints = ["Ctrl+T", "Ctrl+Shift+N", "Esc"].map(|keys| shortcut_hint(tokens, keys));
    column()
        .gap(12.0)
        .child(row().gap(6.0).children(badges))
        .child(separator(tokens))
        .child(
            row()
                .gap(8.0)
                .children(hints)
                .child(vertical_separator(tokens))
                .child(text("beside")),
        )
}

fn inputs(tokens: &Tokens) -> Element<()> {
    let field = |value: &'static str| text_field(value).on_change(|_| ());
    let name = text_input(tokens, "Name", field("Reading list"));
    let empty = text_input(tokens, "Empty", field("").placeholder("Name of the space"));
    let secret = text_input(tokens, "Password", field("secret").password(true));
    let locked = text_input(tokens, "Locked", field("Fixed")).disabled(true);
    let wrong = text_input(tokens, "Wrong", field("htp://"));
    let wrong = with_problem(tokens, wrong, Some("This is not an address"));
    let fields = [name, empty, secret, locked, wrong];
    column().gap(8.0).width(280.0).children(fields)
}

fn completion(tokens: &Tokens) -> Element<()> {
    let field = text_field("exam").completion("ple.org").on_change(|_| ());
    text_input(tokens, "Address", field).width(280.0)
}

fn area(tokens: &Tokens) -> Element<()> {
    let words = "First line of the note\nThe second one is long enough to be broken\nLast";
    let field = text_field(words).multiline().on_change(|_| ());
    text_input(tokens, "Notes", field).width(280.0)
}
