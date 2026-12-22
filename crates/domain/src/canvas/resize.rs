//! The handles around a selection.

use crate::geometry::{Point, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

/// Nothing is made smaller than this, unless it was already.
pub(super) const SMALLEST: f32 = 8.0;

impl Handle {
    /// Corners first: on a tiny shape they are the most useful.
    pub const ALL: [Self; 8] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomRight,
        Self::BottomLeft,
        Self::Top,
        Self::Right,
        Self::Bottom,
        Self::Left,
    ];

    /// The edges it moves: -1 for left or top, 1 for right or bottom, 0 for none.
    pub(super) const fn pull(self) -> (f32, f32) {
        match self {
            Self::TopLeft => (-1.0, -1.0),
            Self::Top => (0.0, -1.0),
            Self::TopRight => (1.0, -1.0),
            Self::Right => (1.0, 0.0),
            Self::BottomRight => (1.0, 1.0),
            Self::Bottom => (0.0, 1.0),
            Self::BottomLeft => (-1.0, 1.0),
            Self::Left => (-1.0, 0.0),
        }
    }

    pub fn position(self, frame: Rect) -> Point {
        let (x, y) = self.pull();
        let center = frame.center();
        Point::new(
            center.x + x * frame.width / 2.0,
            center.y + y * frame.height / 2.0,
        )
    }

    /// The handle of `frame` under `point`, if one is within `reach`.
    pub fn at(frame: Rect, point: Point, reach: f32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .map(|handle| (handle.position(frame).distance(point), handle))
            .filter(|(distance, _)| *distance <= reach)
            .min_by(|(a, _), (b, _)| a.total_cmp(b))
            .map(|(_, handle)| handle)
    }

    /// `frame` once this handle has been dragged `by` some distance. The opposite side does not
    /// move, and a frame never turns inside out.
    pub fn drag(self, frame: Rect, by: Point, keep_ratio: bool) -> Rect {
        let (x, y) = self.pull();
        let stretched = |length: f32, by: f32| {
            let length = length.max(0.0);
            (length + by).max(SMALLEST.min(length))
        };
        let width = stretched(frame.width, by.x * x);
        let height = stretched(frame.height, by.y * y);
        let (width, height) = if keep_ratio {
            self.in_proportion(frame, width, height)
        } else {
            (width, height)
        };
        Rect::new(
            anchored(frame.x, frame.width, width, x),
            anchored(frame.y, frame.height, height, y),
            width,
            height,
        )
    }

    fn in_proportion(self, frame: Rect, width: f32, height: f32) -> (f32, f32) {
        if frame.width <= 0.0 || frame.height <= 0.0 {
            return (width, height);
        }
        let (across, down) = (width / frame.width, height / frame.height);
        let wanted = match self {
            Self::Left | Self::Right => across,
            Self::Top | Self::Bottom => down,
            _ => across.max(down),
        };
        let least = (SMALLEST / frame.width.min(frame.height)).min(1.0);
        let scale = wanted.max(least);
        (frame.width * scale, frame.height * scale)
    }
}

/// Where a side starts once it has its new length: the end that is not pulled stays in place, and
/// a side that only follows the other one grows both ways.
fn anchored(start: f32, length: f32, new_length: f32, pull: f32) -> f32 {
    let grown = new_length - length;
    if pull < 0.0 {
        start - grown
    } else if pull > 0.0 {
        start
    } else {
        start - grown / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const FRAME: Rect = Rect::new(10.0, 10.0, 100.0, 50.0);

    #[test]
    fn a_corner_moves_two_sides_and_leaves_the_others() {
        let dragged = Handle::TopLeft.drag(FRAME, Point::new(-10.0, 5.0), false);
        assert_eq!(dragged, Rect::new(0.0, 15.0, 110.0, 45.0));
    }

    #[test]
    fn a_side_ignores_the_other_direction() {
        let dragged = Handle::Right.drag(FRAME, Point::new(20.0, 99.0), false);
        assert_eq!(dragged, Rect::new(10.0, 10.0, 120.0, 50.0));
    }

    #[test]
    fn keeping_proportions_from_a_side_grows_around_the_middle() {
        let dragged = Handle::Right.drag(FRAME, Point::new(100.0, 0.0), true);
        assert_eq!(dragged, Rect::new(10.0, -15.0, 200.0, 100.0));
    }

    #[test]
    fn a_flat_shape_has_no_proportions_to_keep() {
        let flat = Rect::new(0.0, 10.0, 100.0, 0.0);
        let dragged = Handle::BottomRight.drag(flat, Point::new(50.0, 20.0), true);
        assert_eq!(dragged, Rect::new(0.0, 10.0, 150.0, 20.0));
    }

    #[test]
    fn dragging_through_the_opposite_side_stops_at_the_smallest_size() {
        let dragged = Handle::Left.drag(FRAME, Point::new(500.0, 0.0), false);
        assert_eq!(dragged, Rect::new(102.0, 10.0, 8.0, 50.0));
    }

    #[test]
    fn the_nearest_handle_is_caught() {
        assert_eq!(
            Handle::at(FRAME, Point::new(108.0, 12.0), 6.0),
            Some(Handle::TopRight)
        );
        assert_eq!(Handle::at(FRAME, FRAME.center(), 6.0), None);
    }

    proptest! {
        #[test]
        fn the_opposite_handle_stays_in_place(
            index in 0_usize..8,
            dx in -300.0_f32..300.0,
            dy in -300.0_f32..300.0,
            keep_ratio in any::<bool>(),
        ) {
            let handle = Handle::ALL[index];
            let (x, y) = handle.pull();
            let opposite = Handle::ALL
                .into_iter()
                .find(|other| other.pull() == (-x, -y))
                .unwrap();
            let dragged = handle.drag(FRAME, Point::new(dx, dy), keep_ratio);
            let moved = opposite.position(FRAME).distance(opposite.position(dragged));
            prop_assert!(moved < 0.01, "moved by {moved}");
            prop_assert!(dragged.width >= 7.99 && dragged.height >= 7.99);
            if keep_ratio {
                prop_assert!((dragged.width / dragged.height - 2.0).abs() < 0.01);
            }
        }
    }
}
