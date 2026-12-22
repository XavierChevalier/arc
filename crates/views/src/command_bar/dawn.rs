//! The light of a sun about to rise above the panel.

use super::{FIELD, Place};
use crate::Element;
use crate::look::opaque;
use crate::view::View;
use solstice_domain::theme::Scheme;
use solstice_ui::prelude::*;

/// The colours far from the sun and close to it.
fn light(view: &View<'_>) -> [Color; 2] {
    let palette = &view.look.palette;
    match palette.scheme {
        Scheme::Light => {
            let [_, far, near] = palette.sky.stops;
            [opaque(far), opaque(near)]
        }
        // The night sky is too dark to shed any light.
        Scheme::Dark => [
            opaque(palette.accent).alpha(0.5),
            opaque(palette.signals.warning).alpha(0.55),
        ],
    }
}

pub(super) fn halo(view: &View<'_>, place: Place) -> Element {
    let [far, near] = light(view);
    let glow = |color: Color, spread: f32, blur: f32| {
        row()
            .absolute()
            .left(percent(50.0 - spread / 2.0))
            .width(percent(spread))
            .top(0.0)
            .height(28.0)
            .radius(14.0)
            .shadow(Shadow {
                color,
                blur,
                spread: 4.0,
                offset: [0.0, -10.0],
            })
    };
    row()
        .key("halo")
        .absolute()
        .left(place.left)
        .top(place.top)
        .width(place.width)
        .height(FIELD)
        .ignore_pointer()
        .decorative()
        .transform_origin(0.5, 0.5)
        .enter(
            Presence::fade().scale(0.6).slide(0.0, 24.0).with_parent(),
            motion::SIDEBAR,
        )
        .child(glow(far, 84.0, 80.0))
        .child(glow(near, 34.0, 64.0))
}

/// The line of light on the edge where the sun is about to appear.
pub(super) fn horizon(view: &View<'_>) -> Element {
    let accent = view.tokens().colors.accent;
    let dark = accent.alpha(0.0);
    row()
        .absolute()
        .top(0.0)
        .left(percent(18.0))
        .right(percent(18.0))
        .height(1.5)
        .fill(linear_gradient(
            90.0,
            [(0.0, dark), (0.5, accent), (1.0, dark)],
        ))
        .decorative()
        .ignore_pointer()
}
