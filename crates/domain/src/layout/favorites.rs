//! The wrapping rows of pebbles at the top of the sidebar.

use super::metrics::{GAP, INSERTION_LINE, PEBBLE};
use crate::geometry::{Point, Rect};
use std::ops::RangeInclusive;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FavoritesGrid {
    origin: Point,
    columns: usize,
    count: usize,
    /// Between two pebbles of a row.
    gap: f32,
}

/// Pebbles spread over the width of the sidebar as long as they still read as a group.
const SPREAD: RangeInclusive<f32> = 6.0..=14.0;
/// From one row to the next.
const ROW: f32 = PEBBLE + GAP;

impl FavoritesGrid {
    /// `count` pebbles laid from `origin`, as many per row as `width` allows.
    pub fn new(origin: Point, width: f32, count: usize) -> Self {
        let tightest = *SPREAD.start();
        let columns = ((width + tightest) / (PEBBLE + tightest)).floor().max(1.0);
        let left = width - columns * PEBBLE;
        let gap = (left / (columns - 1.0).max(1.0)).clamp(tightest, *SPREAD.end());
        Self {
            origin,
            columns: columns as usize,
            count,
            gap,
        }
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn height(&self) -> f32 {
        let rows = self.count.div_ceil(self.columns);
        (rows as f32 * ROW - GAP).max(0.0)
    }

    pub fn pebbles(&self) -> impl Iterator<Item = Rect> + '_ {
        (0..self.count).map(|index| self.pebble(index))
    }

    fn pebble(&self, index: usize) -> Rect {
        let (row, column) = (index / self.columns, index % self.columns);
        Rect::new(
            self.origin.x + column as f32 * (PEBBLE + self.gap),
            self.origin.y + row as f32 * ROW,
            PEBBLE,
            PEBBLE,
        )
    }

    /// The position a pebble dropped at `pointer` would take, and the line that shows it.
    ///
    /// The end of a row and the start of the next one are the same position: the line is drawn
    /// next to the pebble under the pointer.
    pub fn insertion(&self, pointer: Point) -> (usize, Rect) {
        let Some(last) = self.count.checked_sub(1) else {
            return (0, line_at(self.pebble(0), -self.gap / 2.0));
        };
        let cell = |distance: f32, gap: f32| {
            let steps = (distance + gap / 2.0) / (PEBBLE + gap);
            steps.floor().max(0.0) as usize
        };
        let row = cell(pointer.y - self.origin.y, GAP).min(last / self.columns);
        let column = cell(pointer.x - self.origin.x, self.gap).min(self.columns - 1);
        let nearest = (row * self.columns + column).min(last);
        let pebble = self.pebble(nearest);
        if pointer.x < pebble.center().x {
            (nearest, line_at(pebble, -self.gap / 2.0))
        } else {
            (nearest + 1, line_at(pebble, PEBBLE + self.gap / 2.0))
        }
    }
}

fn line_at(pebble: Rect, offset: f32) -> Rect {
    Rect::new(
        pebble.x + offset - INSERTION_LINE / 2.0,
        pebble.y,
        INSERTION_LINE,
        pebble.height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Four columns, 8 apart.
    fn grid(count: usize) -> FavoritesGrid {
        FavoritesGrid::new(Point::new(10.0, 20.0), 200.0, count)
    }

    #[test]
    fn pebbles_wrap_when_the_row_is_full() {
        let grid = grid(5);
        assert_eq!(grid.columns(), 4);
        let pebbles: Vec<_> = grid.pebbles().collect();
        assert_eq!(pebbles[3], Rect::new(166.0, 20.0, 44.0, 44.0));
        assert_eq!(pebbles[4], Rect::new(10.0, 72.0, 44.0, 44.0));
        assert!((grid.height() - 96.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_full_row_goes_from_edge_to_edge_and_a_wide_one_stays_together() {
        let right = |width: f32| {
            let grid = FavoritesGrid::new(Point::default(), width, 12);
            let row = grid.pebbles().take(grid.columns());
            row.last().unwrap().right()
        };
        assert!((right(248.0) - 248.0).abs() < 0.01);
        assert!((right(184.0) - (3.0 * PEBBLE + 28.0)).abs() < 0.01);
    }

    #[test]
    fn an_empty_grid_takes_no_height_and_accepts_a_first_pebble() {
        let grid = grid(0);
        assert!(grid.height().abs() < f32::EPSILON);
        assert_eq!(grid.insertion(Point::new(100.0, 25.0)).0, 0);
    }

    #[test]
    fn dropping_past_the_end_of_the_last_row_appends() {
        let line = Rect::new(109.0, 72.0, INSERTION_LINE, PEBBLE);
        assert_eq!(grid(6).insertion(Point::new(200.0, 90.0)), (6, line));
        assert_eq!(grid(6).insertion(Point::new(200.0, 900.0)).0, 6);
    }

    #[test]
    fn the_line_stays_on_the_row_of_the_pointer() {
        let (index, line) = grid(8).insertion(Point::new(205.0, 30.0));
        assert_eq!(index, 4);
        assert!((line.y - 20.0).abs() < f32::EPSILON);
    }

    proptest! {
        #[test]
        fn dropping_on_either_half_of_a_pebble_goes_before_or_after_it(
            width in 0.0_f32..600.0,
            count in 1_usize..=12,
            pick in 0_usize..12,
        ) {
            let grid = FavoritesGrid::new(Point::new(5.0, 7.0), width, count);
            let index = pick % count;
            let center = grid.pebbles().nth(index).unwrap().center();
            let at = |dx: f32| grid.insertion(center.offset(Point::new(dx, 0.0))).0;
            prop_assert_eq!(at(-10.0), index);
            prop_assert_eq!(at(10.0), index + 1);
        }

        #[test]
        fn pebbles_never_overlap(width in 0.0_f32..600.0, count in 0_usize..=12) {
            let grid = FavoritesGrid::new(Point::new(0.0, 0.0), width, count);
            let pebbles: Vec<_> = grid.pebbles().collect();
            for (index, pebble) in pebbles.iter().enumerate() {
                prop_assert!(pebble.bottom() <= grid.height() + 0.01);
                for other in &pebbles[index + 1..] {
                    prop_assert!(!pebble.intersects(other));
                }
            }
        }
    }
}
