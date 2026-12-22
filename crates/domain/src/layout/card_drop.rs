//! Dropping an item on the content card to show it next to what is there.

use super::Pane;
use super::metrics::GAP;
use crate::geometry::{Point, Rect};
use crate::workspace::{MAX_PANES, SplitAxis, SplitSide};

/// Where an item dropped on the card would be shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardDrop {
    /// The pane it would share the room of.
    pub pane: usize,
    pub side: SplitSide,
    /// The room it would take, to be highlighted.
    pub preview: Rect,
}

/// Share of a pane, from each edge, that calls for a split. The rest is the centre.
const EDGE: f32 = 0.3;

const SIDES: [SplitSide; 4] = [
    SplitSide::Left,
    SplitSide::Right,
    SplitSide::Top,
    SplitSide::Bottom,
];

/// What dropping at `pointer` would do. `None` over the centre of a pane, outside of the card, or
/// when no pane can be added.
///
/// `axis` is the one of the split shown, if any: a pane is only added along it, since the other
/// direction would turn the whole split around.
pub fn card_drop(panes: &[Pane], axis: Option<SplitAxis>, pointer: Point) -> Option<CardDrop> {
    if panes.len() >= MAX_PANES {
        return None;
    }
    let pane = panes.iter().find(|pane| pane.rect.contains(pointer))?;
    let (distance, side) = SIDES
        .into_iter()
        .filter(|side| axis.is_none_or(|axis| side.axis() == axis))
        .map(|side| (distance_to(side, pane.rect, pointer), side))
        .min_by(|(a, _), (b, _)| a.total_cmp(b))?;
    (distance < EDGE).then(|| CardDrop {
        pane: pane.index,
        side,
        preview: half(pane.rect, side),
    })
}

/// From 0 on that edge to 1 on the opposite one.
fn distance_to(side: SplitSide, rect: Rect, pointer: Point) -> f32 {
    let (x, y) = (
        (pointer.x - rect.x) / rect.width,
        (pointer.y - rect.y) / rect.height,
    );
    match side {
        SplitSide::Left => x,
        SplitSide::Right => 1.0 - x,
        SplitSide::Top => y,
        SplitSide::Bottom => 1.0 - y,
    }
}

fn half(rect: Rect, side: SplitSide) -> Rect {
    let width = ((rect.width - GAP) / 2.0).max(0.0);
    let height = ((rect.height - GAP) / 2.0).max(0.0);
    match side {
        SplitSide::Left => Rect { width, ..rect },
        SplitSide::Right => Rect {
            x: rect.right() - width,
            width,
            ..rect
        },
        SplitSide::Top => Rect { height, ..rect },
        SplitSide::Bottom => Rect {
            y: rect.bottom() - height,
            height,
            ..rect
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::even_ratios;
    use crate::layout::panes::split_card;

    const CARD: Rect = Rect::new(100.0, 40.0, 1000.0, 500.0);

    fn panes(count: usize) -> Vec<Pane> {
        split_card(CARD, SplitAxis::Row, &even_ratios(count)).0
    }

    fn side_at(x: f32, y: f32) -> Option<SplitSide> {
        card_drop(&panes(1), None, Point::new(x, y)).map(|drop| drop.side)
    }

    #[test]
    fn each_edge_of_a_single_page_accepts_a_pane() {
        assert_eq!(side_at(110.0, 290.0), Some(SplitSide::Left));
        assert_eq!(side_at(1090.0, 290.0), Some(SplitSide::Right));
        assert_eq!(side_at(600.0, 45.0), Some(SplitSide::Top));
        assert_eq!(side_at(600.0, 535.0), Some(SplitSide::Bottom));
    }

    #[test]
    fn the_centre_and_the_outside_accept_none() {
        assert_eq!(side_at(600.0, 290.0), None);
        assert_eq!(side_at(50.0, 290.0), None);
    }

    #[test]
    fn a_corner_belongs_to_the_nearest_edge_in_proportion() {
        assert_eq!(side_at(120.0, 140.0), Some(SplitSide::Left));
        assert_eq!(side_at(300.0, 50.0), Some(SplitSide::Top));
    }

    #[test]
    fn a_split_only_grows_along_its_axis() {
        let drop = card_drop(&panes(2), Some(SplitAxis::Row), Point::new(620.0, 42.0));
        let drop = drop.unwrap();
        assert_eq!((drop.pane, drop.side), (1, SplitSide::Left));
        let above_the_centre = Point::new(850.0, 42.0);
        assert_eq!(
            card_drop(&panes(2), Some(SplitAxis::Row), above_the_centre),
            None
        );
    }

    #[test]
    fn a_full_split_accepts_nothing() {
        let edge = Point::new(101.0, 290.0);
        assert!(card_drop(&panes(MAX_PANES - 1), Some(SplitAxis::Row), edge).is_some());
        assert_eq!(
            card_drop(&panes(MAX_PANES), Some(SplitAxis::Row), edge),
            None
        );
    }

    #[test]
    fn the_preview_is_the_half_the_pane_would_take() {
        for (x, y, preview) in [
            (110.0, 290.0, Rect::new(100.0, 40.0, 496.0, 500.0)),
            (1090.0, 290.0, Rect::new(604.0, 40.0, 496.0, 500.0)),
            (600.0, 45.0, Rect::new(100.0, 40.0, 1000.0, 246.0)),
            (600.0, 535.0, Rect::new(100.0, 294.0, 1000.0, 246.0)),
        ] {
            let drop = card_drop(&panes(1), None, Point::new(x, y)).unwrap();
            assert_eq!(drop.preview, preview);
        }
    }
}
