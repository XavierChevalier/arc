//! Strokes are cut in tiles; each tile lists the segments that may touch it.
//!
//! The shader takes the distance to the nearest segment of the tile, so every pixel is painted
//! once: joins and self-crossings neither show through a translucent stroke nor thicken its edge.

use super::area::Area;
use solstice_ui::scene::Rect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tile {
    pub area: Area,
    pub first: u32,
    pub count: u32,
}

/// Points closer than this add work and no shape.
const MIN_STEP: f32 = 0.2;

/// Appends the segments of a polyline, in pixels, and returns the tiles to paint.
pub(crate) fn tiles(
    points: &[[f32; 2]],
    radius: f32,
    visible: Area,
    segments: &mut Vec<[f32; 4]>,
) -> Vec<Tile> {
    // Half a pixel for the soft edge.
    let reach = radius + 0.5;
    let polyline = polyline(points);
    let bounds = polyline
        .iter()
        .map(|segment| extent(segment, reach))
        .fold(Area::EMPTY, |all, area| all.union(area))
        .intersect(visible);
    if bounds.is_empty() {
        return Vec::new();
    }
    let grid = Grid::over(bounds, reach);
    let mut touches: Vec<(u32, u32)> = Vec::new();
    for (index, segment) in (0..).zip(&polyline) {
        touches.extend(
            grid.touched_by(segment, reach)
                .into_iter()
                .map(|cell| (cell, index)),
        );
    }
    touches.sort_unstable();
    touches
        .chunk_by(|(left, _), (right, _)| left == right)
        .map(|cell| {
            let first = segments.len() as u32;
            segments.extend(cell.iter().map(|(_, index)| polyline[*index as usize]));
            Tile {
                area: grid.area(cell[0].0).intersect(bounds),
                first,
                count: cell.len() as u32,
            }
        })
        .collect()
}

/// Segments between distinct points. A single point gives a segment of no length: a dot.
fn polyline(points: &[[f32; 2]]) -> Vec<[f32; 4]> {
    let Some((&start, rest)) = points.split_first() else {
        return Vec::new();
    };
    let mut segments = Vec::with_capacity(rest.len().max(1));
    let mut from = start;
    for (index, &to) in rest.iter().enumerate() {
        let is_last = index + 1 == rest.len();
        if is_last || (to[0] - from[0]).hypot(to[1] - from[1]) >= MIN_STEP {
            segments.push([from[0], from[1], to[0], to[1]]);
            from = to;
        }
    }
    if segments.is_empty() {
        segments.push([start[0], start[1], start[0], start[1]]);
    }
    segments
}

fn extent([ax, ay, bx, by]: &[f32; 4], reach: f32) -> Area {
    let (left, top) = (ax.min(*bx) - reach, ay.min(*by) - reach);
    let (right, bottom) = (ax.max(*bx) + reach, ay.max(*by) + reach);
    Area::around(&Rect::new(left, top, right - left, bottom - top))
}

struct Grid {
    bounds: Area,
    side: f32,
    columns: u32,
}

impl Grid {
    fn over(bounds: Area, reach: f32) -> Self {
        // Small tiles list few segments each; smaller than the stroke, they would all list many.
        let side = (reach * 4.0).clamp(24.0, 256.0).round();
        let width = bounds.0[2] - bounds.0[0];
        Self {
            bounds,
            side,
            columns: (width / side).ceil().max(1.0) as u32,
        }
    }

    fn area(&self, cell: u32) -> Area {
        let left = self.bounds.0[0] + (cell % self.columns) as f32 * self.side;
        let top = self.bounds.0[1] + (cell / self.columns) as f32 * self.side;
        Area([left, top, left + self.side, top + self.side])
    }

    fn touched_by(&self, segment: &[f32; 4], reach: f32) -> Vec<u32> {
        let near = extent(segment, reach).intersect(self.bounds);
        if near.is_empty() {
            return Vec::new();
        }
        let index = |position: f32, origin: f32| ((position - origin) / self.side) as u32;
        let columns = index(near.0[0], self.bounds.0[0])..=index(near.0[2] - 1.0, self.bounds.0[0]);
        let rows = index(near.0[1], self.bounds.0[1])..=index(near.0[3] - 1.0, self.bounds.0[1]);
        let half_diagonal = self.side * std::f32::consts::FRAC_1_SQRT_2;
        rows.flat_map(|row| columns.clone().map(move |column| (row, column)))
            .map(|(row, column)| row * self.columns + column)
            .filter(|cell| {
                let [left, top, ..] = self.area(*cell).0;
                let center = [left + self.side / 2.0, top + self.side / 2.0];
                distance(center, segment) <= reach + half_diagonal
            })
            .collect()
    }
}

fn distance([x, y]: [f32; 2], [ax, ay, bx, by]: &[f32; 4]) -> f32 {
    let (along_x, along_y) = (bx - ax, by - ay);
    let squared = along_x * along_x + along_y * along_y;
    let t = if squared > 0.0 {
        (((x - ax) * along_x + (y - ay) * along_y) / squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (x - ax - along_x * t).hypot(y - ay - along_y * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const VISIBLE: Area = Area([0.0, 0.0, 400.0, 400.0]);

    #[test]
    fn a_single_point_is_a_dot() {
        let mut segments = Vec::new();
        let tiles = tiles(&[[50.0, 50.0]], 3.0, VISIBLE, &mut segments);
        assert_eq!((tiles.len(), segments.as_slice()), (1, &[[50.0; 4]][..]));
    }

    #[test]
    fn a_stroke_out_of_sight_costs_nothing() {
        let mut segments = Vec::new();
        let tiles = tiles(&[[-50.0, -50.0], [-9.0, -9.0]], 3.0, VISIBLE, &mut segments);
        assert!(tiles.is_empty() && segments.is_empty());
    }

    #[test]
    fn no_point_means_no_tile() {
        assert!(tiles(&[], 3.0, VISIBLE, &mut Vec::new()).is_empty());
    }

    proptest! {
        #[test]
        fn every_pixel_near_a_segment_is_in_one_tile_that_lists_it(
            points in prop::collection::vec((0.0_f32..400.0, 0.0_f32..400.0), 2..12),
            radius in 0.5_f32..20.0,
            along in 0.0_f32..1.0,
        ) {
            let points: Vec<[f32; 2]> = points.into_iter().map(|(x, y)| [x, y]).collect();
            let mut segments = Vec::new();
            let tiles = tiles(&points, radius, VISIBLE, &mut segments);
            for pair in points.windows(2) {
                let x = pair[0][0] + (pair[1][0] - pair[0][0]) * along;
                let y = pair[0][1] + (pair[1][1] - pair[0][1]) * along;
                let holding: Vec<&Tile> = tiles.iter().filter(|tile| {
                    let [left, top, right, bottom] = tile.area.0;
                    x >= left && x < right && y >= top && y < bottom
                }).collect();
                prop_assert_eq!(holding.len(), 1);
                let listed = holding[0].first as usize..(holding[0].first + holding[0].count) as usize;
                let nearest = segments[listed].iter()
                    .map(|segment| distance([x, y], segment))
                    .fold(f32::INFINITY, f32::min);
                prop_assert!(nearest < MIN_STEP + 0.01);
            }
        }
    }
}
