//! One to three colours: where they are on the wheel, and how light they are.

use super::{Editor, light, wheel};
use crate::Element;
use crate::look::opaque;
use crate::sidebar::small_button;
use solstice_domain::theme::{Rgb, WheelPosition, companion};
use solstice_ui::controls::{ButtonLook, button, with_icon};
use solstice_ui::prelude::*;

/// Beyond these, a screen shows no hue.
const LIGHTNESS: std::ops::RangeInclusive<f32> = 0.2..=0.96;
const THUMB: f32 = 16.0;
const TRACK: f32 = 8.0;
/// The least width of what stands beside the wheel.
const BESIDE: f32 = 120.0;

pub(super) fn view(editor: &Editor<'_>) -> Element {
    let words = editor.view.words;
    let known = &editor.draft.theme.colors;
    let several = known.len() > 1;
    let lines = known.iter().enumerate();
    let lines = lines.map(|(rank, color)| line(editor, rank, *color, several));
    let add = companion(known).map(|color| {
        let add = button(&editor.tokens, ButtonLook::Quiet, words.space_add_color());
        with_icon(&editor.tokens, add, "plus")
            .key("add")
            .align_self(Align::Start)
            .margin_left(-8.0)
            .on_click(editor.with(|draft| draft.theme.colors.push(color)))
    });
    // Beside the wheel, or under it when there is no room.
    let side = column()
        .grow(1.0)
        .basis(BESIDE)
        .min_width(0.0)
        .align_self(Align::Stretch)
        .justify(Justify::SpaceBetween)
        .child(column().gap(4.0).children(lines).children(add))
        .child(light::direction(editor));
    editor.section(words.space_colors()).child(
        row()
            .shrink(0.0)
            .wrap()
            .gap(18.0)
            .child(wheel::view(editor))
            .child(side),
    )
}

/// How light a colour is, and the way to take it out.
fn line(editor: &Editor<'_>, rank: usize, color: Rgb, several: bool) -> Element {
    let words = editor.view.words;
    let remove = several.then(|| {
        small_button(&editor.tokens, "close", words.space_remove_color(rank + 1))
            .key("remove")
            .on_click(editor.with(|draft| {
                draft.theme.colors.remove(rank);
            }))
    });
    row()
        .key(("line", rank as u64))
        .shrink(0.0)
        .height(26.0)
        .gap(6.0)
        .presence(Presence::fade().collapse(), motion::ROWS)
        .child(lightness(editor, rank, color).fill_space())
        .children(remove)
}

fn lightness(editor: &Editor<'_>, rank: usize, color: Rgb) -> Element {
    let colors = editor.tokens.colors;
    let hue = WheelPosition::of(color);
    let value = Adjustable::new(color.lightness(), LIGHTNESS);
    let change = editor.changing(move |draft, lightness| {
        if let Some(color) = draft.theme.colors.get_mut(rank) {
            *color = hue.color(lightness);
        }
    });
    let (dark, light) = (*LIGHTNESS.start(), *LIGHTNESS.end());
    let stops = [0.0, 0.35, 0.7, 1.0]
        .map(|share| (share, opaque(hue.color(dark + share * (light - dark)))));
    let track = row()
        .absolute()
        .left(-THUMB / 2.0)
        .right(-THUMB / 2.0)
        .top((THUMB - TRACK) / 2.0)
        .height(TRACK)
        .radius(TRACK / 2.0)
        .fill(linear_gradient(90.0, stops))
        .border(1.0, colors.separator);
    let thumb = row()
        .absolute()
        .top(0.0)
        .left(percent(value.share() * 100.0))
        .margin_left(-THUMB / 2.0)
        .square(THUMB)
        .radius(THUMB / 2.0)
        .fill(opaque(color))
        .border(2.5, Color::WHITE)
        .shadow(Shadow {
            color: Color::BLACK.alpha(0.35),
            blur: 4.0,
            spread: 0.5,
            offset: [0.0, 1.0],
        })
        .transition_of([Property::Scale], motion::TOUCH)
        .when_group_hovered(|s| s.scale(1.12));
    row()
        .label(editor.view.words.space_lightness(rank + 1))
        .adjustable(value.inset(THUMB / 2.0), change)
        .hover_group()
        .height(THUMB + 6.0)
        .min_width(0.0)
        .padding_x(THUMB / 2.0)
        .radius(editor.tokens.shapes.control_radius)
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .child(row().fill_space().height(THUMB).child(track).child(thumb))
}
