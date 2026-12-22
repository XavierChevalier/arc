//! Between the rectangles of the layout and those of the toolkit.

use crate::Element;
use solstice_domain::geometry;
use solstice_ui::prelude::*;

/// Puts an element where the layout says, inside a parent whose corner is `origin`.
pub(crate) fn placed_in(
    origin: geometry::Rect,
    element: Element,
    rect: geometry::Rect,
) -> Element {
    element
        .absolute()
        .left(rect.x - origin.x)
        .top(rect.y - origin.y)
        .size(rect.width, rect.height)
}

/// Puts an element where the layout says, inside one that fills the window.
pub(crate) fn placed(element: Element, rect: geometry::Rect) -> Element {
    placed_in(geometry::Rect::default(), element, rect)
}

pub(crate) fn point(point: Point) -> geometry::Point {
    geometry::Point::new(point.x, point.y)
}

pub(crate) fn rect(rect: Rect) -> geometry::Rect {
    geometry::Rect::new(rect.x, rect.y, rect.width, rect.height)
}
