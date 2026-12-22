//! The whole window.

use crate::images::Images;
use crate::look::Look;
use crate::view::View;
use crate::words::Words;
use crate::{Element, overlays, sidebar, stage};
use solstice_application::State;
use solstice_application::state::WindowKind;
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
    let look = Look::new(state.palette(window));
    let layout = state.layout(window);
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
        .fill(look.sky())
        .grain(look.palette.sky.grain)
        .child(stage::view(&view))
        .when(window.kind != WindowKind::Mini, |frame| {
            frame.child(sidebar::view(&view))
        })
        .child(overlays::view(&view))
}
