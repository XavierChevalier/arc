//! The sky of the first space, and whether the browser is light or dark.

use crate::Element;
use crate::library::parts::styled;
use crate::look::opaque;
use crate::settings::change;
use crate::view::View;
use solstice_application::features::spaces::SpaceCommand;
use solstice_domain::theme::{Appearance, PRESETS, Preset};
use solstice_ui::controls::{TypeStyle, segmented};
use solstice_ui::prelude::*;

const DISC: f32 = 52.0;
/// Around the sky that holds, with a little air.
const RING: f32 = 5.0;
const NAME: TypeStyle = TypeStyle {
    size: 11.5,
    line_height: 15.0,
    weight: 400,
};

pub(super) fn view(view: &View<'_>) -> Vec<Element> {
    let light = row().justify(Justify::Center).child(light(view));
    vec![skies(view), light]
}

fn skies(view: &View<'_>) -> Element {
    let space = view.state.workspace.space(view.window.space);
    let held = space.and_then(|space| Preset::matching(&space.theme));
    let held = held.and_then(|held| PRESETS.iter().position(|preset| preset.id == held.id));
    let discs = PRESETS.iter().enumerate().map(|(rank, preset)| {
        sky(view, preset, held == Some(rank))
            .position(rank + 1, PRESETS.len())
            // Tab reaches the group once.
            .skip_tab(held.unwrap_or(0) != rank)
    });
    row()
        .role(Role::RadioGroup)
        .label(view.words.space_presets())
        .arrow_keys(ArrowKeys::GRID.choosing())
        .wrap()
        .justify(Justify::Center)
        .gap_y(10.0)
        .children(discs)
}

fn sky(view: &View<'_>, preset: &Preset, is_held: bool) -> Element {
    let colors = view.tokens().colors;
    let name = view.words.sky(preset.id).unwrap_or_default();
    let last = preset.colors.len().saturating_sub(1).max(1) as f32;
    let stops = preset.colors.iter().enumerate();
    let stops: Vec<_> = stops
        .map(|(rank, color)| (rank as f32 / last, opaque(*color)))
        .collect();
    // The line keeps the darkest skies apart from the page at night.
    let disc = row()
        .square(DISC)
        .radius(DISC / 2.0)
        .border(1.0, colors.separator)
        .decorative();
    let disc = match stops.as_slice() {
        [(_, only)] => disc.fill(*only),
        _ => disc.fill(linear_gradient(preset.angle, stops)),
    };
    let (ring, ink) = if is_held {
        (colors.accent, colors.text)
    } else {
        (Color::TRANSPARENT, colors.text_muted)
    };
    let framed = row()
        .square(DISC + 2.0 * RING)
        .centered()
        .radius(DISC / 2.0 + RING)
        .border(2.0, ring)
        .transition(motion::ROWS)
        .when_group_hovered(|s| s.scale(1.06))
        .child(disc);
    let caption = styled(text(name.clone()), NAME, ink)
        .weight(if is_held { 600 } else { 400 })
        .text_align(TextAlign::Center)
        .full_width()
        .truncate()
        .decorative();
    let space = view.window.space;
    let paint = SpaceCommand::Paint {
        space,
        theme: preset.theme(),
    };
    column()
        .key(preset.id)
        .role(Role::RadioButton)
        .label(name)
        .checked(is_held)
        .hover_group()
        .width(103.0)
        .align(Align::Center)
        .gap(5.0)
        .padding_y(4.0)
        .radius(12.0)
        .cursor(Cursor::Pointer)
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(paint.into())
        .child(framed)
        .child(caption)
}

fn light(view: &View<'_>) -> Element {
    let words = view.words;
    let choices = [
        (Appearance::Auto, words.settings_light_auto()),
        (Appearance::Light, words.settings_light_day()),
        (Appearance::Dark, words.settings_light_night()),
    ];
    let held = view.state.settings.appearance;
    let chosen = choices.iter().position(|(light, _)| *light == held);
    let choices = choices.map(|(light, name)| (name, change(view, |s| s.appearance = light)));
    let tokens = &view.look.on_panel();
    segmented(tokens, words.settings_light(), choices, chosen.unwrap_or(0)).min_width(400.0)
}
