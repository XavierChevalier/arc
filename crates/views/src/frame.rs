//! The whole window.

mod controls;

pub use controls::shows_system_buttons;
pub(crate) use controls::{toolbar_has_system_buttons, window_controls};

use crate::images::Images;
use crate::look::Look;
use crate::sidebar::Strip;
use crate::view::View;
use crate::words::Words;
use crate::{Element, overlays, sidebar, stage};
use solstice_application::features::windows::WindowCommand;
use solstice_application::state::WindowKind;
use solstice_application::{Command, State};
use solstice_domain::ids::WindowId;
use solstice_domain::time::Timestamp;
use solstice_ui::Ui;
use solstice_ui::controls::tooltip;
use solstice_ui::prelude::*;

/// Draws a window. An unknown window is empty: it is closing.
pub fn window(
    state: &State,
    id: WindowId,
    images: &dyn Images,
    now: Timestamp,
    utc_offset_minutes: i32,
) -> Element {
    let Some(window) = state.window(id) else {
        return column();
    };
    let layout = state.layout(window);
    let strip = Strip::of(state, window, &layout);
    let look = Look::new(strip.palette(state, window));
    let view = View {
        state,
        window,
        layout: &layout,
        look: &look,
        words: Words::new(state.language()),
        images,
        now,
        utc_offset_minutes,
    };
    column()
        .key("window")
        .full()
        .color(look.tokens.colors.text)
        .mood(look.mood(), strip.motion())
        .child(sky(&look, strip))
        .child(stage::view(&view))
        .child(match window.kind {
            WindowKind::Mini => controls::of_mini_window(&view),
            WindowKind::Main | WindowKind::Private => sidebar::view(&view, strip),
        })
        .child(overlays::view(&view))
}

/// Gives the colours of a window to what the toolkit shows by itself: explanations, and what the
/// pointer carries. To do before each frame, since the colours change with the space.
pub fn dress(ui: &mut Ui<Command>, state: &State, id: WindowId) {
    let Some(window) = state.window(id) else {
        return;
    };
    let strip = Strip::of(state, window, &state.layout(window));
    let tokens = Look::new(strip.palette(state, window)).tokens;
    ui.set_lift(sidebar::in_hand(&tokens));
    ui.set_tooltip_view(tooltip(&tokens));
}

/// The ground of the window, which moves the window like a title bar would. It lies behind the
/// rest instead of around it: a press on a page of the browser must not move anything.
fn sky(look: &Look, strip: Strip) -> Element {
    column()
        .key("sky")
        .absolute()
        .inset(0.0)
        .fill(look.sky())
        .grain(look.palette.sky.grain)
        .transition_of([Property::Fill, Property::Grain], strip.motion())
        .on_press(WindowCommand::StartMoving.into())
        .on_double_click(WindowCommand::ToggleMaximized.into())
}
