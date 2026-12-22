//! Borders of windows that draw their own frame.

use solstice_ui::geometry::{Point, Size};
use solstice_ui::input::Cursor;
use winit::window::ResizeDirection;

/// Thick enough to be caught, thin enough not to steal clicks from what is inside.
const BORDER: f32 = 6.0;
/// Corners reach further along the borders.
const CORNER: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowEdge {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl WindowEdge {
    /// The part of the border under the pointer, if any. Ask only for windows that can be
    /// resized: neither maximized nor full screen.
    pub fn at(pointer: Point, window: Size) -> Option<Self> {
        let Point { x, y } = pointer;
        let (right, bottom) = (window.width - x, window.height - y);
        if x < 0.0 || y < 0.0 || right <= 0.0 || bottom <= 0.0 {
            return None;
        }
        if x >= BORDER && y >= BORDER && right > BORDER && bottom > BORDER {
            return None;
        }
        let (near_left, near_right) = (x < CORNER, right <= CORNER);
        let (near_top, near_bottom) = (y < CORNER, bottom <= CORNER);
        Some(match (near_left, near_right, near_top, near_bottom) {
            (true, _, true, _) => Self::TopLeft,
            (_, true, true, _) => Self::TopRight,
            (true, _, _, true) => Self::BottomLeft,
            (_, true, _, true) => Self::BottomRight,
            (true, ..) => Self::Left,
            (_, true, ..) => Self::Right,
            (_, _, true, _) => Self::Top,
            _ => Self::Bottom,
        })
    }

    pub const fn cursor(self) -> Cursor {
        match self {
            Self::Top | Self::Bottom => Cursor::ResizeVertical,
            Self::Left | Self::Right => Cursor::ResizeHorizontal,
            Self::TopLeft | Self::BottomRight => Cursor::ResizeDiagonalDown,
            Self::TopRight | Self::BottomLeft => Cursor::ResizeDiagonalUp,
        }
    }

    pub(super) const fn direction(self) -> ResizeDirection {
        match self {
            Self::Top => ResizeDirection::North,
            Self::Bottom => ResizeDirection::South,
            Self::Left => ResizeDirection::West,
            Self::Right => ResizeDirection::East,
            Self::TopLeft => ResizeDirection::NorthWest,
            Self::TopRight => ResizeDirection::NorthEast,
            Self::BottomLeft => ResizeDirection::SouthWest,
            Self::BottomRight => ResizeDirection::SouthEast,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Size = Size::new(800.0, 600.0);

    fn at(x: f32, y: f32) -> Option<WindowEdge> {
        WindowEdge::at(Point::new(x, y), WINDOW)
    }

    #[test]
    fn each_side_and_corner_can_be_caught() {
        assert_eq!(at(400.0, 1.0), Some(WindowEdge::Top));
        assert_eq!(at(400.0, 599.0), Some(WindowEdge::Bottom));
        assert_eq!(at(1.0, 300.0), Some(WindowEdge::Left));
        assert_eq!(at(799.0, 300.0), Some(WindowEdge::Right));
        assert_eq!(at(0.0, 0.0), Some(WindowEdge::TopLeft));
        assert_eq!(at(799.0, 0.0), Some(WindowEdge::TopRight));
        assert_eq!(at(0.0, 599.0), Some(WindowEdge::BottomLeft));
        assert_eq!(at(799.0, 599.0), Some(WindowEdge::BottomRight));
    }

    #[test]
    fn corners_extend_along_the_sides_but_not_inside() {
        assert_eq!(at(12.0, 2.0), Some(WindowEdge::TopLeft));
        assert_eq!(at(12.0, 12.0), None);
    }

    #[test]
    fn the_content_and_the_outside_are_not_borders() {
        assert_eq!(at(400.0, 300.0), None);
        assert_eq!(at(-1.0, 300.0), None);
        assert_eq!(at(400.0, 600.0), None);
    }
}
