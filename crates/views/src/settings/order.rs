//! Rows that the user puts in order: carried by the pointer, or moved one step at a time.

use crate::Element;
use crate::words::Words;
use solstice_application::Command;
use solstice_ui::controls::MenuItem;
use solstice_ui::prelude::*;
use solstice_ui::scene::{Command as Paint, Quad};

/// Makes the command that puts something at a rank, counted before it leaves its place.
pub(super) type Place<T> = fn(T, usize) -> Command;

/// `item` tells the rows of a list from those of another.
pub(super) fn carried<T: Copy + 'static>(
    row: Element,
    rank: usize,
    item: T,
    place: Place<T>,
    color: Color,
) -> Element {
    let is_below = |carried: &Carried<'_, T>| carried.spot.share().y >= 0.5;
    row.cursor(Cursor::Grab)
        .glide(motion::ROWS)
        .when_dragged(|s| s.opacity(0.35))
        .draggable(item)
        .drop_line(move |carried: Carried<'_, T>, scene| {
            let bounds = carried.spot.bounds;
            let y = if is_below(&carried) {
                bounds.bottom()
            } else {
                bounds.y
            };
            scene.push(Paint::Quad(Quad {
                rect: Rect::new(bounds.x, y - 1.0, bounds.width, 2.0),
                corners: Corners::all(1.0),
                fill: color.into(),
                border: None,
                shadow: None,
            }));
        })
        .on_drop(move |carried: Carried<'_, T>| {
            place(*carried.payload, rank + usize::from(is_below(&carried)))
        })
}

/// Tells that a row can be carried.
pub(super) fn handle(color: Color) -> Element {
    icon("drag-handle")
        .square(16.0)
        .shrink(0.0)
        .margin_x(-3.0)
        .color(color)
        .opacity(0.75)
        .decorative()
}

/// The same for the keyboard, in the menu of the row.
pub(super) fn steps<T: Copy>(
    words: Words,
    [rank, count]: [usize; 2],
    item: T,
    place: Place<T>,
) -> [MenuItem<Command>; 2] {
    [
        MenuItem::new(
            words.settings_move_up(),
            place(item, rank.saturating_sub(1)),
        )
        .icon("chevron-up")
        .disabled(rank == 0),
        MenuItem::new(words.settings_move_down(), place(item, rank + 2))
            .icon("chevron-down")
            .disabled(rank + 1 == count),
    ]
}
