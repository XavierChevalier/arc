//! What is under the pointer, or inside a marquee.

use super::{Board, Shape, ShapeId, ShapeKind};
use crate::geometry::{Point, Rect};

impl Board {
    /// The topmost shape at `point`. `tolerance` makes thin things easier to catch: pass a few
    /// pixels divided by the zoom.
    pub fn shape_at(&self, point: Point, tolerance: f32) -> Option<ShapeId> {
        self.shapes
            .iter()
            .rev()
            .find(|shape| shape.is_hit(point, tolerance))
            .map(|shape| shape.id)
    }

    /// The shapes touched by a rectangle drawn around them, from bottom to top.
    pub fn shapes_in(&self, marquee: Rect) -> Vec<ShapeId> {
        self.shapes
            .iter()
            .filter(|shape| shape.is_touched_by(marquee))
            .map(|shape| shape.id)
            .collect()
    }
}

impl Shape {
    /// An outline without fill is only hit on its line: what it surrounds stays reachable.
    fn is_hit(&self, point: Point, tolerance: f32) -> bool {
        let frame = self.frame();
        let reach = tolerance + self.stroke_width / 2.0;
        match &self.kind {
            ShapeKind::Rectangle { fill } => {
                frame.inset(-reach).contains(point)
                    && (fill.is_some() || !frame.inset(reach).contains(point))
            }
            ShapeKind::Ellipse { fill } => {
                in_ellipse(frame.inset(-reach), point)
                    && (fill.is_some() || !in_ellipse(frame.inset(reach), point))
            }
            ShapeKind::Arrow | ShapeKind::Pen { .. } => self
                .segments()
                .any(|(from, to)| distance_to_segment(point, from, to) <= reach),
            ShapeKind::Text { .. } | ShapeKind::Image { .. } => {
                frame.inset(-tolerance).contains(point)
            }
        }
    }

    /// An outline without fill is not selected by a marquee drawn entirely inside it.
    fn is_touched_by(&self, marquee: Rect) -> bool {
        let frame = self.frame();
        match &self.kind {
            ShapeKind::Rectangle { fill } => {
                let surrounds = corners(marquee)
                    .into_iter()
                    .all(|corner| frame.contains(corner));
                frame.intersects(&marquee) && (fill.is_some() || !surrounds)
            }
            ShapeKind::Ellipse { fill } => {
                let center = frame.center();
                let nearest = Point::new(
                    center.x.clamp(marquee.x, marquee.right()),
                    center.y.clamp(marquee.y, marquee.bottom()),
                );
                let surrounds = corners(marquee)
                    .into_iter()
                    .all(|corner| in_ellipse(frame, corner));
                in_ellipse(frame, nearest) && (fill.is_some() || !surrounds)
            }
            ShapeKind::Arrow | ShapeKind::Pen { .. } => self
                .segments()
                .any(|(from, to)| segment_crosses(from, to, marquee)),
            ShapeKind::Text { .. } | ShapeKind::Image { .. } => frame.intersects(&marquee),
        }
    }

    /// The lines an arrow or a stroke is made of. A stroke of one point is a line of no length.
    fn segments(&self) -> impl Iterator<Item = (Point, Point)> + '_ {
        let (tail, head) = self.ends();
        let points = match &self.kind {
            ShapeKind::Pen { points } => points.as_slice(),
            _ => &[],
        };
        let place = move |index: usize| points.get(index).map(|point| tail.offset(*point));
        let stroke = (0..points.len().max(2) - 1)
            .filter_map(move |index| Some((place(index)?, place(index + 1).or(place(index))?)));
        let arrow = matches!(self.kind, ShapeKind::Arrow).then_some((tail, head));
        arrow.into_iter().chain(stroke)
    }
}

fn corners(rect: Rect) -> [Point; 4] {
    [
        Point::new(rect.x, rect.y),
        Point::new(rect.right(), rect.y),
        Point::new(rect.x, rect.bottom()),
        Point::new(rect.right(), rect.bottom()),
    ]
}

fn in_ellipse(frame: Rect, point: Point) -> bool {
    let (rx, ry) = (frame.width / 2.0, frame.height / 2.0);
    if rx <= 0.0 || ry <= 0.0 {
        return false;
    }
    let center = frame.center();
    ((point.x - center.x) / rx).hypot((point.y - center.y) / ry) <= 1.0
}

pub(super) fn distance_to_segment(point: Point, from: Point, to: Point) -> f32 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx * dx + dy * dy;
    if length <= f32::EPSILON {
        return point.distance(from);
    }
    let along = ((point.x - from.x) * dx + (point.y - from.y) * dy) / length;
    let along = along.clamp(0.0, 1.0);
    point.distance(Point::new(from.x + along * dx, from.y + along * dy))
}

/// Cuts the segment by each pair of edges in turn, and looks whether something is left.
fn segment_crosses(from: Point, to: Point, rect: Rect) -> bool {
    let mut kept = (0.0_f32, 1.0_f32);
    let slabs = [
        (from.x, to.x - from.x, rect.x, rect.right()),
        (from.y, to.y - from.y, rect.y, rect.bottom()),
    ];
    for (start, delta, low, high) in slabs {
        if delta.abs() <= f32::EPSILON {
            if start < low || start > high {
                return false;
            }
            continue;
        }
        let (a, b) = ((low - start) / delta, (high - start) / delta);
        kept = (kept.0.max(a.min(b)), kept.1.min(a.max(b)));
    }
    kept.0 <= kept.1
}

/// Shapes for the tests of this module and its neighbours.
#[cfg(test)]
pub(super) mod samples {
    use super::*;
    use crate::ids::BoardId;
    use crate::theme::Rgb;
    use crate::time::Timestamp;

    pub(in crate::canvas) fn shape(id: ShapeId, kind: ShapeKind, bounds: Rect) -> Shape {
        Shape {
            id,
            kind,
            bounds,
            color: Rgb::hex(0x16_17_2b),
            stroke_width: 2.0,
        }
    }

    pub(in crate::canvas) fn filled(id: ShapeId, bounds: Rect) -> Shape {
        let fill = Some(Rgb::hex(0xff_c2_7a));
        shape(id, ShapeKind::Rectangle { fill }, bounds)
    }

    pub(in crate::canvas) fn board(shapes: Vec<Shape>) -> Board {
        Board {
            id: BoardId(1),
            name: "Plans".into(),
            background: Rgb::hex(0xf4_f5_fa),
            shapes,
            updated_at: Timestamp(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::samples::{board, filled, shape};
    use super::*;

    const SQUARE: Rect = Rect::new(0.0, 0.0, 100.0, 100.0);

    fn hit(kind: ShapeKind, x: f32, y: f32) -> bool {
        board(vec![shape(1, kind, SQUARE)])
            .shape_at(Point::new(x, y), 3.0)
            .is_some()
    }

    fn touched(kind: ShapeKind, marquee: Rect) -> bool {
        !board(vec![shape(1, kind, SQUARE)])
            .shapes_in(marquee)
            .is_empty()
    }

    #[test]
    fn the_shape_on_top_is_hit_first() {
        let board = board(vec![filled(1, SQUARE), filled(2, SQUARE)]);
        assert_eq!(board.shape_at(Point::new(50.0, 50.0), 0.0), Some(2));
    }

    #[test]
    fn an_empty_outline_is_only_hit_on_its_line() {
        for kind in [
            ShapeKind::Rectangle { fill: None },
            ShapeKind::Ellipse { fill: None },
        ] {
            assert!(!hit(kind.clone(), 50.0, 50.0));
            assert!(hit(kind.clone(), 2.0, 50.0));
            assert!(hit(kind, -2.0, 50.0), "just outside is close enough");
        }
    }

    #[test]
    fn the_corner_of_the_frame_of_an_ellipse_is_not_the_ellipse() {
        let fill = Some(crate::theme::brand::DAWN);
        assert!(!hit(ShapeKind::Ellipse { fill }, 5.0, 5.0));
        assert!(hit(ShapeKind::Ellipse { fill }, 50.0, 50.0));
    }

    #[test]
    fn an_ellipse_too_flat_to_have_an_inside_is_hit_on_its_line() {
        let flat = Rect::new(0.0, 50.0, 100.0, 1.0);
        let board = board(vec![shape(1, ShapeKind::Ellipse { fill: None }, flat)]);
        assert_eq!(board.shape_at(Point::new(50.0, 50.5), 3.0), Some(1));
        assert_eq!(board.shape_at(Point::new(50.0, 60.0), 3.0), None);
    }

    #[test]
    fn a_straight_arrow_is_only_taken_by_a_marquee_on_its_way() {
        let level = Rect::new(0.0, 50.0, 100.0, 0.0);
        let board = board(vec![shape(1, ShapeKind::Arrow, level)]);
        let taken = |y: f32| !board.shapes_in(Rect::new(20.0, y, 30.0, 10.0)).is_empty();
        assert_eq!([30.0, 45.0, 60.0].map(taken), [false, true, false]);
    }

    #[test]
    fn an_arrow_is_hit_along_its_line() {
        assert!(hit(ShapeKind::Arrow, 51.0, 49.0));
        assert!(!hit(ShapeKind::Arrow, 80.0, 20.0));
    }

    #[test]
    fn a_stroke_is_hit_near_its_points_and_a_dot_too() {
        let bend = |points: &[(f32, f32)]| ShapeKind::Pen {
            points: points.iter().map(|(x, y)| Point::new(*x, *y)).collect(),
        };
        let corner = bend(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)]);
        assert!(hit(corner.clone(), 98.0, 60.0));
        assert!(!hit(corner, 50.0, 50.0));
        assert!(hit(bend(&[(20.0, 20.0)]), 21.0, 21.0));
        assert!(!hit(bend(&[]), 0.0, 0.0));
    }

    #[test]
    fn a_marquee_takes_what_it_touches() {
        let beside = Rect::new(200.0, 0.0, 50.0, 50.0);
        let across = Rect::new(-10.0, 40.0, 50.0, 20.0);
        for kind in [
            ShapeKind::Rectangle { fill: None },
            ShapeKind::Ellipse { fill: None },
        ] {
            assert!(touched(kind.clone(), across));
            assert!(!touched(kind, beside));
        }
        let corner = Rect::new(-10.0, -10.0, 15.0, 15.0);
        assert!(!touched(ShapeKind::Ellipse { fill: None }, corner));
        assert!(touched(ShapeKind::Arrow, corner));
        assert!(!touched(ShapeKind::Arrow, Rect::new(60.0, 0.0, 30.0, 30.0)));
    }

    #[test]
    fn a_marquee_inside_an_empty_outline_does_not_take_it() {
        let inside = Rect::new(40.0, 40.0, 20.0, 20.0);
        assert!(!touched(ShapeKind::Rectangle { fill: None }, inside));
        assert!(!touched(ShapeKind::Ellipse { fill: None }, inside));
        let fill = Some(crate::theme::brand::DAWN);
        assert!(touched(ShapeKind::Rectangle { fill }, inside));
    }
}
