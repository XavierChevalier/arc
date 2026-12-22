//! What boards are drawn with. These colours belong to the board, not to the space: a drawing is
//! the same whatever the sky around it.

use crate::Element;
use crate::library::parts::focus_ring;
use crate::look::opaque;
use crate::words::Words;
use solstice_application::Command;
use solstice_domain::theme::{Rgb, brand};
use solstice_ui::controls::Tokens;
use solstice_ui::prelude::*;
use std::borrow::Cow;

const STONE: Rgb = Rgb::hex(0x8b_8d_a3);
const LEAF: Rgb = Rgb::hex(0x7f_b0_4c);
const LAKE: Rgb = Rgb::hex(0x3f_8f_d6);

/// How much of the colour is left in a light fill.
const LIGHT: f32 = 0.26;

const COUNT: usize = 10;

pub(super) type Named = (Cow<'static, str>, Rgb);

/// From dark to light, by way of the hues of a day.
pub(super) fn colours(words: Words) -> [Named; COUNT] {
    [
        (words.colour_ink(), brand::INK),
        (words.colour_stone(), STONE),
        (words.colour_rose(), brand::ROSE),
        (words.colour_ember(), brand::EMBER),
        (words.colour_dawn(), brand::DAWN),
        (words.colour_leaf(), LEAF),
        (words.colour_tide(), brand::TIDE),
        (words.colour_lake(), LAKE),
        (words.colour_dusk(), brand::DUSK),
        (words.colour_frost(), brand::FROST),
    ]
}

/// The same, as pale as paper: they fill a shape without hiding what is written on it.
pub(super) fn light_colours(words: Words) -> impl Iterator<Item = Named> {
    let colours = colours(words).into_iter().take(COUNT - 1);
    colours.map(move |(name, colour)| {
        let light = brand::FROST.mix(colour, LIGHT);
        (words.light_colour(&name), light)
    })
}

/// For the board itself.
pub(super) fn papers(words: Words) -> [Named; 6] {
    [
        (words.colour_frost(), brand::FROST),
        (words.paper_white(), Rgb::hex(0xff_ff_ff)),
        (words.paper_sand(), Rgb::hex(0xfb_f3_e4)),
        (words.paper_mint(), Rgb::hex(0xe8_f4_ee)),
        (words.paper_slate(), Rgb::hex(0x2b_2d_45)),
        (words.colour_ink(), brand::INK),
    ]
}

/// One choice among colours: a disc, inside a ring when it holds. Without a colour, it is crossed
/// out.
pub(super) fn swatch(
    tokens: &Tokens,
    name: Cow<'static, str>,
    colour: Option<Rgb>,
    holds: bool,
    choose: Command,
) -> Element {
    let colors = tokens.colors;
    let disc = row().square(18.0).radius(9.0).centered().decorative();
    let disc = match colour {
        // The edge shows a colour close to the one of the panel.
        Some(colour) => disc
            .fill(opaque(colour))
            .border(1.0, colors.text_muted.alpha(0.4)),
        None => disc
            .border(1.5, colors.text_muted)
            .child(crossed_out(colors.text_muted)),
    };
    let ring = if holds {
        colors.accent
    } else {
        Color::TRANSPARENT
    };
    let swatch = row()
        .role(Role::RadioButton)
        .label(name.clone())
        .tooltip(name)
        .checked(holds)
        .square(26.0)
        .shrink(0.0)
        .radius(13.0)
        .centered()
        .border(2.0, ring)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.scale(1.1))
        .when_pressed(|s| s.scale(0.94))
        .on_click(choose)
        .child(disc);
    focus_ring(tokens, swatch)
}

fn crossed_out(color: Color) -> Element {
    custom(move |area, scene| {
        let (reach, [x, y]) = (area.width * 0.3, area.center());
        let points = vec![[x - reach, y + reach], [x + reach, y - reach]];
        super::paint::line(points, 1.5, color, scene);
    })
    .absolute()
    .inset(0.0)
}

/// A row of swatches. The arrows go from one to the next, and Tab stops once.
pub(super) fn swatches(
    label: Cow<'static, str>,
    holds: Option<usize>,
    swatches: impl IntoIterator<Item = Element>,
) -> Element {
    let swatches: Vec<_> = swatches.into_iter().collect();
    let count = swatches.len();
    let entrance = holds.unwrap_or(0);
    let swatches = swatches.into_iter().enumerate().map(|(rank, swatch)| {
        swatch
            .key(("swatch", rank as u64))
            .position(rank + 1, count)
            .skip_tab(rank != entrance)
    });
    row()
        .role(Role::RadioGroup)
        .label(label)
        .arrow_keys(ArrowKeys::HORIZONTAL)
        .shrink(0.0)
        .children(swatches)
}
