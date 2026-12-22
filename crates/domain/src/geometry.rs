//! Logical (scale-independent) pixels.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[must_use]
    pub fn offset(self, by: Self) -> Self {
        Self::new(self.x + by.x, self.y + by.y)
    }

    pub fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

impl Size {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    /// Left and top edges are inside, right and bottom edges are outside.
    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.x && point.x < self.right() && point.y >= self.y && point.y < self.bottom()
    }

    /// The smallest rectangle holding both points, in whatever order they come.
    pub fn spanning(a: Point, b: Point) -> Self {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Self::new(x, y, a.x.max(b.x) - x, a.y.max(b.y) - y)
    }

    pub fn center(&self) -> Point {
        Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    #[must_use]
    pub fn translated(&self, by: Point) -> Self {
        Self::new(self.x + by.x, self.y + by.y, self.width, self.height)
    }

    /// Moves every edge inwards, or outwards when `by` is negative. Never turns inside out.
    #[must_use]
    pub fn inset(&self, by: f32) -> Self {
        let (dx, dy) = (by.min(self.width / 2.0), by.min(self.height / 2.0));
        Self::new(
            self.x + dx,
            self.y + dy,
            self.width - 2.0 * dx,
            self.height - 2.0 * dy,
        )
    }

    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        Self::spanning(
            Point::new(self.x.min(other.x), self.y.min(other.y)),
            Point::new(
                self.right().max(other.right()),
                self.bottom().max(other.bottom()),
            ),
        )
    }

    /// Sharing an edge is not enough.
    pub fn intersects(&self, other: &Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_sharing_an_edge_do_not_intersect() {
        let left = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert!(!left.intersects(&Rect::new(10.0, 0.0, 10.0, 10.0)));
        assert!(left.intersects(&Rect::new(9.0, 9.0, 10.0, 10.0)));
    }

    #[test]
    fn insetting_more_than_half_the_size_stops_at_the_centre() {
        let inset = Rect::new(0.0, 0.0, 10.0, 40.0).inset(8.0);
        assert_eq!(inset, Rect::new(5.0, 8.0, 0.0, 24.0));
    }

    #[test]
    fn a_union_holds_both_rectangles() {
        let union = Rect::new(5.0, 5.0, 5.0, 5.0).union(&Rect::new(0.0, 8.0, 2.0, 10.0));
        assert_eq!(union, Rect::new(0.0, 5.0, 10.0, 13.0));
    }
}
