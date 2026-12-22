//! Points, sizes and the only kind of transform the scene knows: a uniform scale and an offset.

use crate::scene::Rect;
use std::ops::{Add, Sub};

/// A position or a displacement, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

impl Add for Point {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// The drawing area of a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub size: Size,
    /// Physical pixels per logical pixel.
    pub scale: f32,
}

impl Viewport {
    pub const fn new(width: f32, height: f32, scale: f32) -> Self {
        Self {
            size: Size::new(width, height),
            scale,
        }
    }

    pub fn rect(&self) -> Rect {
        Rect::new(0.0, 0.0, self.size.width, self.size.height)
    }

    /// The closest edge of the physical pixel grid.
    pub(crate) fn snap(&self, value: f32) -> f32 {
        (value * self.scale).round() / self.scale
    }

    /// The next edge of the physical pixel grid, ignoring rounding noise.
    pub(crate) fn snap_up(&self, value: f32) -> f32 {
        const NOISE: f32 = 1e-3;
        (value * self.scale - NOISE).ceil() / self.scale
    }
}

/// Maps coordinates of an element to the window: scale first, then offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub scale: f32,
    pub offset: Point,
}

impl Transform {
    pub const IDENTITY: Self = Self {
        scale: 1.0,
        offset: Point::new(0.0, 0.0),
    };

    /// Scale around `origin`, then move by `offset`.
    pub fn around(origin: Point, scale: f32, offset: Point) -> Self {
        Self {
            scale,
            offset: Point::new(
                origin.x - origin.x * scale + offset.x,
                origin.y - origin.y * scale + offset.y,
            ),
        }
    }

    pub fn is_identity(&self) -> bool {
        *self == Self::IDENTITY
    }

    /// Applies `inner` first, then `self`.
    #[must_use]
    pub fn then_inner(&self, inner: &Self) -> Self {
        Self {
            scale: self.scale * inner.scale,
            offset: self.apply(inner.offset),
        }
    }

    pub fn apply(&self, point: Point) -> Point {
        Point::new(
            point.x * self.scale + self.offset.x,
            point.y * self.scale + self.offset.y,
        )
    }

    /// `None` when the scale is zero: nothing can be reached inside.
    pub fn invert(&self, point: Point) -> Option<Point> {
        (self.scale.abs() > f32::EPSILON).then(|| {
            Point::new(
                (point.x - self.offset.x) / self.scale,
                (point.y - self.offset.y) / self.scale,
            )
        })
    }

    pub fn apply_rect(&self, rect: Rect) -> Rect {
        let origin = self.apply(Point::new(rect.x, rect.y));
        Rect::new(
            origin.x,
            origin.y,
            rect.width * self.scale,
            rect.height * self.scale,
        )
    }
}

/// Whether `point` is inside `rect` once its corners are rounded.
pub(crate) fn rounded_contains(rect: Rect, radii: [f32; 4], point: Point) -> bool {
    if !rect.contains(point.x, point.y) {
        return false;
    }
    let right = point.x > rect.x + rect.width / 2.0;
    let bottom = point.y > rect.y + rect.height / 2.0;
    let radius = match (right, bottom) {
        (false, false) => radii[0],
        (true, false) => radii[1],
        (true, true) => radii[2],
        (false, true) => radii[3],
    };
    let radius = radius.min(rect.width / 2.0).min(rect.height / 2.0);
    let from_side = if right {
        rect.right() - point.x
    } else {
        point.x - rect.x
    };
    let from_edge = if bottom {
        rect.bottom() - point.y
    } else {
        point.y - rect.y
    };
    from_side >= radius
        || from_edge >= radius
        || (radius - from_side).hypot(radius - from_edge) <= radius
}

/// The smallest rectangle holding both; empty rectangles do not count.
pub(crate) fn union(a: Rect, b: Rect) -> Rect {
    if is_empty(a) {
        return b;
    }
    if is_empty(b) {
        return a;
    }
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(
        x,
        y,
        a.right().max(b.right()) - x,
        a.bottom().max(b.bottom()) - y,
    )
}

pub(crate) fn is_empty(rect: Rect) -> bool {
    rect.width <= 0.0 || rect.height <= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn close(a: Point, b: Point) -> bool {
        a.distance(b) < 0.05
    }

    proptest! {
        #[test]
        fn inverting_a_transform_gives_the_point_back(
            x in -500.0_f32..500.0, y in -500.0_f32..500.0,
            scale in 0.2_f32..4.0, dx in -200.0_f32..200.0, dy in -200.0_f32..200.0,
        ) {
            let transform = Transform::around(Point::new(40.0, 30.0), scale, Point::new(dx, dy));
            let back = transform.invert(transform.apply(Point::new(x, y))).unwrap();
            prop_assert!(close(back, Point::new(x, y)));
        }

        #[test]
        fn nesting_transforms_is_applying_them_from_the_inside_out(
            x in -100.0_f32..100.0, outer in 0.5_f32..2.0, inner in 0.5_f32..2.0,
        ) {
            let outer = Transform::around(Point::new(10.0, 0.0), outer, Point::new(3.0, 1.0));
            let inner = Transform::around(Point::new(0.0, 20.0), inner, Point::new(-2.0, 5.0));
            let point = Point::new(x, x / 2.0);
            let nested = outer.then_inner(&inner).apply(point);
            prop_assert!(close(nested, outer.apply(inner.apply(point))));
        }
    }

    #[test]
    fn the_origin_of_a_scale_does_not_move() {
        let origin = Point::new(12.0, 34.0);
        let transform = Transform::around(origin, 3.0, Point::default());
        assert!(close(transform.apply(origin), origin));
    }

    #[test]
    fn a_disc_does_not_contain_the_corners_of_its_box() {
        let disc = Rect::new(0.0, 0.0, 44.0, 44.0);
        assert!(!rounded_contains(disc, [22.0; 4], Point::new(2.0, 2.0)));
        assert!(!rounded_contains(disc, [22.0; 4], Point::new(42.0, 42.0)));
        assert!(rounded_contains(disc, [22.0; 4], Point::new(22.0, 1.0)));
        assert!(rounded_contains(disc, [22.0; 4], Point::new(22.0, 22.0)));
    }

    #[test]
    fn snapping_up_forgives_rounding_noise() {
        let viewport = Viewport::new(100.0, 100.0, 1.0);
        assert!((viewport.snap_up(20.000_1) - 20.0).abs() < f32::EPSILON);
        assert!((viewport.snap_up(20.2) - 21.0).abs() < f32::EPSILON);
    }
}
