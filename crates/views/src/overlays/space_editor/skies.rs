//! The skies of the domain, ready to use.

use super::Editor;
use crate::Element;
use crate::look::opaque;
use solstice_domain::theme::{PRESETS, Preset};
use solstice_ui::prelude::*;

const SIDE: f32 = 24.0;
/// Around the sky that holds.
const RING: f32 = 3.0;

pub(super) fn view(editor: &Editor<'_>) -> Element {
    let words = editor.view.words;
    let held = Preset::matching(&editor.draft.theme);
    let held = held.and_then(|held| PRESETS.iter().position(|preset| preset.id == held.id));
    let discs = PRESETS.iter().enumerate().map(|(rank, preset)| {
        disc(editor, preset, held == Some(rank))
            .position(rank + 1, PRESETS.len())
            // Tab reaches the group once.
            .skip_tab(held.unwrap_or(0) != rank)
    });
    let group = row()
        .role(Role::RadioGroup)
        .label(words.space_presets())
        .arrow_keys(ArrowKeys::HORIZONTAL.choosing())
        .justify(Justify::SpaceBetween)
        .wrap()
        .gap_y(4.0)
        .margin_x(-RING)
        .children(discs);
    editor.section(words.space_presets()).child(group)
}

fn disc(editor: &Editor<'_>, preset: &Preset, held: bool) -> Element {
    let colors = editor.tokens.colors;
    let name = editor.view.words.sky(preset.id).unwrap_or_default();
    let last = preset.colors.len().saturating_sub(1).max(1) as f32;
    let stops = preset.colors.iter().enumerate();
    let stops: Vec<_> = stops
        .map(|(rank, color)| (rank as f32 / last, opaque(*color)))
        .collect();
    let sky = row().square(SIDE).radius(SIDE / 2.0);
    let sky = match stops.as_slice() {
        [(_, only)] => sky.fill(*only),
        _ => sky.fill(linear_gradient(preset.angle, stops)),
    };
    let ring = if held {
        colors.text
    } else {
        Color::TRANSPARENT
    };
    row()
        .key(preset.id)
        .square(SIDE + 2.0 * RING)
        .centered()
        .radius(SIDE / 2.0 + RING)
        .border(1.5, ring)
        .role(Role::RadioButton)
        .label(name.clone())
        .tooltip(name)
        .checked(held)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.scale(1.12))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(editor.with(|draft| draft.theme = preset.theme()))
        .child(sky)
}
