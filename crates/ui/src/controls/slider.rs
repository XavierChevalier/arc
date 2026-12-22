use super::Tokens;
use crate::element::{Adjustable, Element, row};
use crate::motion;
use crate::scene::Shadow;
use crate::style::{LayoutStyle, PaintStyle, percent};
use std::borrow::Cow;

const THUMB: f32 = 16.0;
const TRACK: f32 = 4.0;

/// A value to slide between two limits. It takes the width it is given, 160 pixels by default.
pub fn slider<M>(
    tokens: &Tokens,
    label: impl Into<Cow<'static, str>>,
    value: Adjustable,
    change: impl Fn(f32) -> M + 'static,
) -> Element<M> {
    let colors = tokens.colors;
    let reached = percent(value.share() * 100.0);
    let line = |height: f32| {
        row()
            .absolute()
            .left(0.0)
            .top((THUMB - height) / 2.0)
            .height(height)
            .radius(height / 2.0)
    };
    let thumb = row()
        .absolute()
        .top(0.0)
        .left(reached)
        .margin_left(-THUMB / 2.0)
        .square(THUMB)
        .radius(THUMB / 2.0)
        .fill(colors.panel)
        .border(2.0, colors.accent)
        .shadow(Shadow {
            color: colors.shadow,
            blur: 4.0,
            spread: 0.0,
            offset: [0.0, 1.0],
        })
        .transition_of([crate::Property::Scale], motion::TOUCH)
        .when_group_hovered(|s| s.scale(1.12));
    let rail = row()
        .fill_space()
        .height(THUMB)
        .child(line(TRACK).right(0.0).fill(colors.separator))
        .child(line(TRACK).width(reached).fill(colors.accent))
        .child(thumb);
    row()
        .label(label)
        .adjustable(value.inset(THUMB / 2.0), change)
        .hover_group()
        .width(160.0)
        .height(THUMB + 8.0)
        .padding_x(THUMB / 2.0)
        .radius(tokens.shapes.control_radius)
        .when_disabled(|s| s.opacity(0.45))
        .focus_ring(tokens)
        .child(rail)
}
