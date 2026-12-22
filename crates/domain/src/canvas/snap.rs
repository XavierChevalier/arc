//! Aligning what moves with what does not.

use super::Handle;
use super::resize::SMALLEST;
use crate::geometry::{Point, Rect};

/// A line to draw while two shapes are aligned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub from: Point,
    pub to: Point,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnappedMove {
    /// To be added to the movement asked for.
    pub adjustment: Point,
    pub guides: Vec<Guide>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnappedResize {
    pub frame: Rect,
    pub guides: Vec<Guide>,
}

/// Aligns an edge or the centre of a moving `frame` with those of `others`, when one is closer
/// than `reach`. Each direction snaps on its own.
pub fn snap_move(frame: Rect, others: &[Rect], reach: f32) -> SnappedMove {
    let shift = |axis: Axis| {
        let lines = axis.lines(frame);
        axis.closest(&lines, others, reach).unwrap_or(0.0)
    };
    let adjustment = Point::new(shift(Axis::X), shift(Axis::Y));
    let frame = frame.translated(adjustment);
    let guides = [Axis::X, Axis::Y]
        .into_iter()
        .flat_map(|axis| axis.guides(&axis.lines(frame), frame, others))
        .collect();
    SnappedMove { adjustment, guides }
}

/// Aligns the edges moved by `handle` with those of `others`. For free resizing only: one that
/// keeps proportions cannot give way in a single direction.
pub fn snap_resize(frame: Rect, handle: Handle, others: &[Rect], reach: f32) -> SnappedResize {
    let (x, y) = handle.pull();
    let mut snapped = frame;
    let mut aligned = Vec::new();
    for (axis, pull) in [(Axis::X, x), (Axis::Y, y)] {
        let [start, _, end] = axis.lines(frame);
        let edge = if pull < 0.0 { start } else { end };
        let shift = (pull != 0.0)
            .then(|| axis.closest(&[edge], others, reach))
            .flatten()
            .filter(|shift| end - start + shift * pull >= SMALLEST);
        if let Some(shift) = shift {
            let from = if pull < 0.0 { start + shift } else { start };
            axis.set(&mut snapped, from, end - start + shift * pull);
            aligned.push((axis, edge + shift));
        }
    }
    let guides = aligned
        .into_iter()
        .flat_map(|(axis, line)| axis.guides(&[line], snapped, others))
        .collect();
    SnappedResize {
        frame: snapped,
        guides,
    }
}

/// Two positions closer than this are the same.
const ALIGNED: f32 = 0.05;

#[derive(Clone, Copy)]
enum Axis {
    X,
    Y,
}

impl Axis {
    /// Start, centre and end along the axis.
    fn lines(self, rect: Rect) -> [f32; 3] {
        let center = rect.center();
        match self {
            Self::X => [rect.x, center.x, rect.right()],
            Self::Y => [rect.y, center.y, rect.bottom()],
        }
    }

    fn set(self, rect: &mut Rect, start: f32, length: f32) {
        match self {
            Self::X => (rect.x, rect.width) = (start, length),
            Self::Y => (rect.y, rect.height) = (start, length),
        }
    }

    /// The smallest shift that aligns one of `lines` with a line of `others`.
    fn closest(self, lines: &[f32], others: &[Rect], reach: f32) -> Option<f32> {
        others
            .iter()
            .flat_map(|other| self.lines(*other))
            .flat_map(|target| lines.iter().map(move |line| target - line))
            .filter(|shift| shift.abs() <= reach)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
    }

    /// One guide per aligned line, long enough to join every rectangle it goes through.
    fn guides(self, lines: &[f32], frame: Rect, others: &[Rect]) -> Vec<Guide> {
        lines
            .iter()
            .filter_map(|line| {
                let extent = others
                    .iter()
                    .filter(|other| {
                        let found = self.lines(**other);
                        found.iter().any(|target| (target - line).abs() < ALIGNED)
                    })
                    .copied()
                    .reduce(|all, other| all.union(&other))?
                    .union(&frame);
                Some(match self {
                    Self::X => Guide {
                        from: Point::new(*line, extent.y),
                        to: Point::new(*line, extent.bottom()),
                    },
                    Self::Y => Guide {
                        from: Point::new(extent.x, *line),
                        to: Point::new(extent.right(), *line),
                    },
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const FIXED: Rect = Rect::new(100.0, 100.0, 50.0, 50.0);

    #[test]
    fn a_nearly_aligned_edge_snaps_and_shows_a_guide() {
        let moving = Rect::new(103.0, 300.0, 30.0, 20.0);
        let snapped = snap_move(moving, &[FIXED], 5.0);
        assert_eq!(snapped.adjustment, Point::new(-3.0, 0.0));
        assert_eq!(
            snapped.guides,
            [Guide {
                from: Point::new(100.0, 100.0),
                to: Point::new(100.0, 320.0),
            }]
        );
    }

    #[test]
    fn centres_attract_each_other_too() {
        let moving = Rect::new(113.0, 300.0, 20.0, 20.0);
        let snapped = snap_move(moving, &[FIXED], 5.0);
        assert_eq!(snapped.adjustment, Point::new(2.0, 0.0));
    }

    #[test]
    fn nothing_snaps_from_afar() {
        let moving = Rect::new(400.0, 400.0, 20.0, 20.0);
        assert_eq!(snap_move(moving, &[FIXED], 5.0), SnappedMove::default());
    }

    #[test]
    fn a_stretched_edge_snaps_while_the_opposite_one_stays() {
        let stretched = Rect::new(20.0, 105.0, 78.0, 20.0);
        let snapped = snap_resize(stretched, Handle::Right, &[FIXED], 5.0);
        assert_eq!(snapped.frame, Rect::new(20.0, 105.0, 80.0, 20.0));
        assert_eq!(snapped.guides.len(), 1);
    }

    #[test]
    fn an_edge_that_is_not_pulled_does_not_snap() {
        let stretched = Rect::new(20.0, 103.0, 40.0, 20.0);
        let snapped = snap_resize(stretched, Handle::Right, &[FIXED], 5.0);
        assert_eq!(snapped.frame, stretched);
        assert!(snapped.guides.is_empty());
    }

    fn any_rect() -> impl Strategy<Value = Rect> {
        (
            0.0_f32..500.0,
            0.0_f32..500.0,
            10.0_f32..200.0,
            10.0_f32..200.0,
        )
            .prop_map(|(x, y, width, height)| Rect::new(x, y, width, height))
    }

    proptest! {
        #[test]
        fn snapping_never_moves_further_than_its_reach_and_is_stable(
            moving in any_rect(),
            others in prop::collection::vec(any_rect(), 0..6),
            reach in 0.0_f32..12.0,
        ) {
            let snapped = snap_move(moving, &others, reach);
            prop_assert!(snapped.adjustment.x.abs() <= reach);
            prop_assert!(snapped.adjustment.y.abs() <= reach);
            let again = snap_move(moving.translated(snapped.adjustment), &others, reach);
            prop_assert!(again.adjustment.x.abs() < 0.01 && again.adjustment.y.abs() < 0.01);
        }

        #[test]
        fn a_snapped_resize_only_moves_the_pulled_edges(
            frame in any_rect(),
            others in prop::collection::vec(any_rect(), 0..6),
            index in 0_usize..8,
        ) {
            let handle = Handle::ALL[index];
            let snapped = snap_resize(frame, handle, &others, 8.0).frame;
            let (x, y) = handle.pull();
            let close = |a: f32, b: f32| (a - b).abs() < 0.01;
            prop_assert!(x < 0.0 || close(snapped.x, frame.x));
            prop_assert!(x > 0.0 || close(snapped.right(), frame.right()));
            prop_assert!(y < 0.0 || close(snapped.y, frame.y));
            prop_assert!(y > 0.0 || close(snapped.bottom(), frame.bottom()));
            prop_assert!(snapped.width >= SMALLEST - 0.01);
            prop_assert!(snapped.height >= SMALLEST - 0.01);
        }
    }
}
