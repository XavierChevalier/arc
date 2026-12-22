//! Turning what a pointer draws into a light, smooth stroke.

use super::hit::distance_to_segment;
use super::{Shape, ShapeKind};
use crate::geometry::{Point, Rect};
use crate::theme::Rgb;

/// Drops the points that matter least (Ramer-Douglas-Peucker). Both ends stay, and no dropped
/// point is further than `tolerance` from the new line.
pub fn simplified(points: &[Point], tolerance: f32) -> Vec<Point> {
    let mut kept = vec![false; points.len()];
    if let (Some(first), Some(last)) = (kept.first_mut(), points.len().checked_sub(1)) {
        *first = true;
        kept[last] = true;
    }
    // A list rather than recursion: a long stroke must not exhaust the stack.
    let mut spans = vec![(0, points.len().saturating_sub(1))];
    while let Some((start, end)) = spans.pop() {
        let furthest = (start + 1..end)
            .map(|index| {
                let distance = distance_to_segment(points[index], points[start], points[end]);
                (index, distance)
            })
            .max_by(|(_, a), (_, b)| a.total_cmp(b));
        if let Some((index, distance)) = furthest
            && distance > tolerance
        {
            kept[index] = true;
            spans.extend([(start, index), (index, end)]);
        }
    }
    points
        .iter()
        .zip(kept)
        .filter_map(|(point, kept)| kept.then_some(*point))
        .collect()
}

impl Shape {
    /// A stroke through `points`, given in board coordinates. `None` without any usable point.
    pub fn pen(points: &[Point], tolerance: f32, color: Rgb, stroke_width: f32) -> Option<Self> {
        let usable: Vec<Point> = points
            .iter()
            .copied()
            .filter(|point| point.x.is_finite() && point.y.is_finite())
            .collect();
        let line = simplified(&usable, tolerance);
        let bounds = line
            .iter()
            .map(|point| Rect::spanning(*point, *point))
            .reduce(|all, point| all.union(&point))?;
        let origin = Point::new(-bounds.x, -bounds.y);
        Some(Self {
            id: 0,
            kind: ShapeKind::Pen {
                points: line.iter().map(|point| point.offset(origin)).collect(),
            },
            bounds,
            color,
            stroke_width,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::brand::INK;
    use proptest::prelude::*;

    fn points(raw: &[(f32, f32)]) -> Vec<Point> {
        raw.iter().map(|(x, y)| Point::new(*x, *y)).collect()
    }

    #[test]
    fn a_straight_line_needs_two_points() {
        let line = points(&[(0.0, 0.0), (5.0, 0.1), (10.0, -0.1), (20.0, 0.0)]);
        assert_eq!(simplified(&line, 0.5), points(&[(0.0, 0.0), (20.0, 0.0)]));
    }

    #[test]
    fn a_corner_is_kept() {
        let corner = points(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
        assert_eq!(simplified(&corner, 0.5), corner);
    }

    #[test]
    fn a_loop_is_not_reduced_to_a_dot() {
        let square = points(&[
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 10.0),
            (0.0, 10.0),
            (0.0, 0.0),
        ]);
        assert_eq!(simplified(&square, 0.5), square);
    }

    #[test]
    fn a_pen_shape_is_placed_where_it_was_drawn() {
        let drawn = points(&[(30.0, 20.0), (10.0, 60.0)]);
        let shape = Shape::pen(&drawn, 0.5, INK, 2.0).unwrap();
        assert_eq!(shape.bounds, Rect::new(10.0, 20.0, 20.0, 40.0));
        let ShapeKind::Pen { points } = shape.kind else {
            panic!("not a stroke");
        };
        assert_eq!(points, [Point::new(20.0, 0.0), Point::new(0.0, 40.0)]);
        assert_eq!(Shape::pen(&[], 0.5, INK, 2.0), None);
    }

    proptest! {
        #[test]
        fn a_simplified_stroke_stays_within_the_tolerance(
            raw in prop::collection::vec((-500.0_f32..500.0, -500.0_f32..500.0), 0..60),
            tolerance in 0.0_f32..50.0,
        ) {
            let drawn = points(&raw);
            let line = simplified(&drawn, tolerance);
            prop_assert_eq!(line.first(), drawn.first());
            prop_assert_eq!(line.last(), drawn.last());
            let distance = |point: Point| {
                line.windows(2)
                    .map(|pair| distance_to_segment(point, pair[0], pair[1]))
                    .fold(f32::INFINITY, f32::min)
            };
            if line.len() > 1 {
                for point in drawn {
                    prop_assert!(distance(point) <= tolerance + 0.01);
                }
            }
        }
    }
}
