//! The gap between two panes, which can be dragged.

use super::frames;
use crate::Element;
use crate::view::View;
use solstice_application::features::splits::SplitCommand;
use solstice_domain::layout::{Divider, PANE_MIN, drag_divider, normalized_ratios};
use solstice_domain::workspace::{Split, SplitAxis};
use solstice_ui::motion;
use solstice_ui::prelude::*;

/// What an arrow key moves a divider by, as a share of the card.
const STEP: f32 = 0.05;

pub(super) fn view(view: &View<'_>, split: &Split, divider: &Divider) -> Element {
    let card = view.layout.card;
    let (axis, index) = (split.axis, divider.index);
    let ratios = normalized_ratios(&split.ratios);
    let position = shares_before(&ratios, index);
    let pair = ratios.get(index).copied().unwrap_or_default()
        + ratios.get(index + 1).copied().unwrap_or_default();
    let start = position - ratios.get(index).copied().unwrap_or_default();
    let split = split.id;
    let to = move |position: f32| SplitCommand::ResizeDivider {
        split,
        divider: index,
        position,
    };
    let is_row = axis == SplitAxis::Row;
    let (cursor, label, [less, more]) = if is_row {
        let keys = [Key::ArrowLeft, Key::ArrowRight];
        (Cursor::ResizeHorizontal, view.words.pane_divider(), keys)
    } else {
        let keys = [Key::ArrowUp, Key::ArrowDown];
        let label = view.words.pane_divider_stacked();
        (Cursor::ResizeVertical, label, keys)
    };
    let within = |wanted: f32| wanted.clamp(start, start + pair);
    let handle = row()
        .key(("divider", index as u64))
        .role(Role::Splitter)
        .label(label)
        .amount(position, 0.0..=1.0)
        .focusable()
        .cursor(cursor)
        .hover_group()
        .centered()
        .on_drag(move |drag| {
            let pointer = frames::point(drag.position);
            let ratios = drag_divider(card, axis, &ratios, index, pointer, PANE_MIN);
            to(shares_before(&ratios, index)).into()
        })
        .on_double_click(to(start + pair / 2.0).into())
        .on_key(less, to(within(position - STEP)).into())
        .on_key(more, to(within(position + STEP)).into())
        .child(grip(view, is_row));
    frames::placed_in(card, handle, divider.handle)
}

/// The share of the card before a divider.
fn shares_before(ratios: &[f32], divider: usize) -> f32 {
    ratios.iter().take(divider + 1).sum()
}

/// A short line that grows under the pointer.
fn grip(view: &View<'_>, is_row: bool) -> Element {
    let colors = &view.tokens().colors;
    let (thin, short, long) = (3.0, 28.0, 56.0);
    let sized = |length: f32| {
        if is_row {
            (thin, length)
        } else {
            (length, thin)
        }
    };
    let ((width, height), (wide, high)) = (sized(short), sized(long));
    row()
        .size(width, height)
        .radius(thin / 2.0)
        .fill(colors.text_muted.alpha(0.35))
        .transition(motion::TOUCH)
        .when_group_hovered(|s| s.size(wide, high).fill(colors.accent))
}
