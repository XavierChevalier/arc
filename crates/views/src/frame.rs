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
use solstice_application::State;
use solstice_application::features::windows::WindowCommand;
use solstice_application::state::{Window, WindowKind};
use solstice_domain::ids::WindowId;
use solstice_domain::time::Timestamp;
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
        .child(sky(&look, strip))
        .child(stage::view(&view))
        .child(match window.kind {
            WindowKind::Mini => controls::of_mini_window(&view),
            WindowKind::Main | WindowKind::Private => sidebar::view(&view, strip),
        })
        .child(overlays::view(&view))
}

/// The bubble around an explanation. The toolkit says when and where it shows.
pub fn tooltip(state: &State, window: &Window) -> impl Fn(&str) -> Element + use<> {
    solstice_ui::controls::tooltip(&Look::new(state.palette(window)).tokens)
}

/// The ground of the window, which moves the window like a title bar would. It lies behind the
/// rest instead of around it: a press on a page of the browser must not move anything.
fn sky(look: &Look, strip: Strip) -> Element {
    let sky = column()
        .key("sky")
        .absolute()
        .inset(0.0)
        .fill(look.sky())
        .grain(look.palette.sky.grain)
        .on_press(WindowCommand::StartMoving.into())
        .on_double_click(WindowCommand::ToggleMaximized.into());
    // Under the fingers, the colours are already on their way.
    sky.when(!strip.held, |sky| {
        sky.transition_of([Property::Fill, Property::Grain], motion::SIDEBAR)
    })
}
