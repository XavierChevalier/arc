//! The sky of the space over the horizon, and the sun on its way from dawn to noon.

use super::STEPS;
use crate::Element;
use crate::look::opaque;
use crate::view::View;
use solstice_application::features::import::WelcomeStep;
use solstice_domain::theme::{Scheme, brand};
use solstice_ui::prelude::*;
use solstice_ui::scene::Fill;
use std::f32::consts::FRAC_PI_2;

const SUN: f32 = 76.0;
/// At night the same colours, further from the sun.
const DIMMED: f32 = 0.34;

pub(super) fn view(view: &View<'_>, step: WelcomeStep) -> Element {
    // The less there is to say under it, the more there is to see.
    let share = match step {
        WelcomeStep::Hello => 0.58,
        WelcomeStep::Ready => 0.34,
        _ => 0.24,
    };
    let height = (view.layout.card.height * share).clamp(120.0, 520.0);
    column()
        .key("sky")
        .full_width()
        .height(height)
        .shrink(0.0)
        .clip()
        .fill(sky(view))
        .grain(0.06)
        .transition(motion::SIDEBAR)
        .decorative()
        .child(sun(step, height))
        .child(horizon(view))
}

/// The colours the user chose, as they are: elsewhere they are softened to be read upon.
fn sky(view: &View<'_>) -> Fill {
    let space = view
        .state
        .workspace_of(view.window)
        .space(view.window.space);
    let theme = space.map(|space| space.theme.clone()).unwrap_or_default();
    let colors: Vec<Color> = theme.colors.iter().copied().map(opaque).collect();
    let (top, foot) = match (colors.first(), colors.last()) {
        (Some(top), Some(foot)) => (*top, *foot),
        _ => (opaque(brand::DUSK), opaque(brand::DAWN)),
    };
    // Always three stops: one sky melts into the next.
    let middle = match colors.as_slice() {
        [_, middle, _] => *middle,
        _ => top.mix(foot, 0.5),
    };
    let dimmed = if view.look.palette.scheme == Scheme::Dark {
        DIMMED
    } else {
        0.0
    };
    let night = opaque(brand::INK);
    let stops = [(0.0, top), (0.6, middle), (1.0, foot)];
    linear_gradient(
        180.0,
        stops.map(|(at, color)| (at, color.mix(night, dimmed))),
    )
}

fn sun(step: WelcomeStep, height: f32) -> Element {
    let rank = STEPS.iter().position(|it| *it == step).unwrap_or(0);
    let hour = rank as f32 / (STEPS.len() - 1) as f32 * FRAC_PI_2;
    let across = 50.0 - 36.0 * hour.cos();
    let above = hour.sin() * height * 0.5;
    let [dawn, ember] = [brand::DAWN, brand::EMBER].map(opaque);
    let light = Color::WHITE.mix(dawn, 0.35);
    // Brighter than any sky it crosses.
    let crown = Color::WHITE.mix(dawn, 0.6);
    row()
        .absolute()
        .left(percent(across))
        .bottom(above - SUN / 2.0)
        .margin_left(-SUN / 2.0)
        .square(SUN)
        .radius(SUN / 2.0)
        .fill(linear_gradient(
            180.0,
            [(0.0, crown), (0.55, dawn), (1.0, ember)],
        ))
        .shadow(Shadow {
            color: light.alpha(0.7),
            blur: 90.0,
            spread: 14.0,
            offset: [0.0, 0.0],
        })
        .transition(motion::SIDEBAR)
}

/// Where the sky ends.
fn horizon(view: &View<'_>) -> Element {
    row()
        .absolute()
        .left(0.0)
        .right(0.0)
        .bottom(0.0)
        .height(1.0)
        .fill(view.tokens().colors.separator)
}
