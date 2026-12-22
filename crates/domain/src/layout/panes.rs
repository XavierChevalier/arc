//! How a split shares the content card.

use super::metrics::{DIVIDER_REACH, GAP};
use crate::geometry::{Point, Rect};
use crate::workspace::{MIN_PANE_RATIO, SplitAxis};

/// One part of the content card. `index` is its position in the split, 0 without a split.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub index: usize,
    pub rect: Rect,
}

/// The gap between pane `index` and the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Divider {
    pub index: usize,
    pub rect: Rect,
    /// The larger area that reacts to the pointer.
    pub handle: Rect,
}

/// Equal shares for `count` panes.
pub fn even_ratios(count: usize) -> Vec<f32> {
    vec![1.0 / count.max(1) as f32; count]
}

/// Positive shares that sum to 1. Unusable values get an average share.
pub fn normalized_ratios(ratios: &[f32]) -> Vec<f32> {
    let usable = |ratio: f32| ratio.is_finite() && ratio > 0.0;
    let kept: Vec<f32> = ratios.iter().copied().filter(|r| usable(*r)).collect();
    if kept.is_empty() {
        return even_ratios(ratios.len());
    }
    // Divided first: summing very large shares could overflow.
    let largest = kept.iter().copied().fold(0.0, f32::max);
    let average = kept.iter().map(|ratio| ratio / largest).sum::<f32>() / kept.len() as f32;
    let shares: Vec<f32> = ratios
        .iter()
        .map(|&ratio| {
            if usable(ratio) {
                ratio / largest
            } else {
                average
            }
        })
        .collect();
    let total: f32 = shares.iter().sum();
    shares.iter().map(|share| share / total).collect()
}

/// Shares `card` between panes laid along `axis`, [`GAP`] apart.
pub(super) fn split_card(card: Rect, axis: SplitAxis, ratios: &[f32]) -> (Vec<Pane>, Vec<Divider>) {
    let ratios = normalized_ratios(ratios);
    let line = Line::of(card, axis);
    let gap = line.gap(ratios.len());
    let room = line.room(ratios.len());
    let mut panes = Vec::with_capacity(ratios.len());
    let mut dividers = Vec::with_capacity(ratios.len().saturating_sub(1));
    // Positions come from the running total rather than from the previous pane, so that rounding
    // errors never pile up.
    let mut before = 0.0;
    for (index, ratio) in ratios.iter().enumerate() {
        let offset = |share: f32| line.start + share.min(1.0) * room + index as f32 * gap;
        let last = index + 1 == ratios.len();
        let start = offset(before);
        before += ratio;
        let end = if last {
            line.start + line.length
        } else {
            offset(before)
        };
        panes.push(Pane {
            index,
            rect: line.slice(start, end),
        });
        if !last {
            let reach = (DIVIDER_REACH - gap).max(0.0) / 2.0;
            dividers.push(Divider {
                index,
                rect: line.slice(end, end + gap),
                handle: line.slice(end - reach, end + gap + reach),
            });
        }
    }
    (panes, dividers)
}

/// The new shares once divider `index` is dragged so that its centre is under `pointer`.
///
/// Only the two panes around the divider change. Both keep at least `min_pane` pixels and
/// [`MIN_PANE_RATIO`] of the card; when they have less than twice that together, they settle for
/// halves.
pub fn drag_divider(
    card: Rect,
    axis: SplitAxis,
    ratios: &[f32],
    index: usize,
    pointer: Point,
    min_pane: f32,
) -> Vec<f32> {
    let mut ratios = normalized_ratios(ratios);
    let line = Line::of(card, axis);
    let (gap, room) = (line.gap(ratios.len()), line.room(ratios.len()));
    let before: f32 = ratios.iter().take(index).sum();
    let Some([left, right]) = ratios.get_mut(index..index.saturating_add(2)) else {
        return ratios;
    };
    if room <= 0.0 {
        return ratios;
    }
    let pair = *left + *right;
    let least = (min_pane / room).max(MIN_PANE_RATIO).min(pair / 2.0);
    let along = line.along(pointer) - line.start - (index as f32 + 0.5) * gap;
    let wanted = along / room - before;
    if wanted.is_finite() {
        *left = wanted.clamp(least, pair - least);
        *right = pair - *left;
    }
    ratios
}

/// The card seen along the axis of the split.
struct Line {
    card: Rect,
    axis: SplitAxis,
    start: f32,
    length: f32,
}

impl Line {
    fn of(card: Rect, axis: SplitAxis) -> Self {
        let (start, length) = match axis {
            SplitAxis::Row => (card.x, card.width),
            SplitAxis::Column => (card.y, card.height),
        };
        Self {
            card,
            axis,
            start,
            length: length.max(0.0),
        }
    }

    /// Gaps shrink when the card is too small to hold them.
    fn gap(&self, panes: usize) -> f32 {
        let gaps = panes.saturating_sub(1).max(1) as f32;
        GAP.min(self.length / 2.0 / gaps)
    }

    /// What is left for the panes.
    fn room(&self, panes: usize) -> f32 {
        self.length - self.gap(panes) * panes.saturating_sub(1) as f32
    }

    fn along(&self, point: Point) -> f32 {
        match self.axis {
            SplitAxis::Row => point.x,
            SplitAxis::Column => point.y,
        }
    }

    fn slice(&self, from: f32, to: f32) -> Rect {
        let length = (to - from).max(0.0);
        match self.axis {
            SplitAxis::Row => Rect::new(from, self.card.y, length, self.card.height),
            SplitAxis::Column => Rect::new(self.card.x, from, self.card.width, length),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::PANE_MIN;
    use crate::workspace::MAX_PANES;
    use proptest::prelude::*;

    const CARD: Rect = Rect::new(20.0, 10.0, 808.0, 400.0);

    fn axis() -> impl Strategy<Value = SplitAxis> {
        prop_oneof![Just(SplitAxis::Row), Just(SplitAxis::Column)]
    }

    fn card() -> impl Strategy<Value = Rect> {
        (
            0.0_f32..400.0,
            0.0_f32..200.0,
            0.0_f32..4000.0,
            0.0_f32..3000.0,
        )
            .prop_map(|(x, y, width, height)| Rect::new(x, y, width, height))
    }

    fn ratios() -> impl Strategy<Value = Vec<f32>> {
        prop::collection::vec(0.01_f32..10.0, 1..=MAX_PANES)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.05
    }

    #[test]
    fn two_even_panes_leave_a_gap_in_the_middle() {
        let (panes, dividers) = split_card(CARD, SplitAxis::Row, &[0.5, 0.5]);
        assert_eq!(panes[0].rect, Rect::new(20.0, 10.0, 400.0, 400.0));
        assert_eq!(panes[1].rect, Rect::new(428.0, 10.0, 400.0, 400.0));
        assert_eq!(dividers[0].rect, Rect::new(420.0, 10.0, 8.0, 400.0));
        assert_eq!(dividers[0].handle, Rect::new(418.0, 10.0, 12.0, 400.0));
    }

    #[test]
    fn a_divider_dragged_too_far_stops_at_the_smallest_pane() {
        let far_left = Point::new(-500.0, 50.0);
        let ratios = drag_divider(CARD, SplitAxis::Row, &[0.5, 0.5], 0, far_left, PANE_MIN);
        assert!(close(ratios[0] * 800.0, PANE_MIN), "{ratios:?}");
    }

    #[test]
    fn dragging_a_divider_that_does_not_exist_changes_nothing() {
        let pointer = Point::new(100.0, 100.0);
        for index in [1, 7, usize::MAX] {
            let ratios = drag_divider(CARD, SplitAxis::Row, &[0.25, 0.75], index, pointer, 10.0);
            assert_eq!(ratios, [0.25, 0.75]);
        }
    }

    #[test]
    fn unusable_ratios_get_an_average_share() {
        assert_eq!(normalized_ratios(&[1.0, f32::NAN, 1.0, -3.0]), [0.25; 4]);
        assert_eq!(normalized_ratios(&[0.0, 0.0]), [0.5; 2]);
    }

    proptest! {
        #[test]
        fn panes_and_dividers_cover_the_card_in_order_without_overlapping(
            card in card(), axis in axis(), ratios in ratios(),
        ) {
            let (panes, dividers) = split_card(card, axis, &ratios);
            prop_assert_eq!(panes.len(), ratios.len());
            prop_assert_eq!(dividers.len(), ratios.len() - 1);
            let line = Line::of(card, axis);
            let span = |rect: Rect| match axis {
                SplitAxis::Row => (rect.x, rect.right()),
                SplitAxis::Column => (rect.y, rect.bottom()),
            };
            let mut reached = line.start;
            for (index, pane) in panes.iter().enumerate() {
                let (start, end) = span(pane.rect);
                prop_assert!(close(start, reached), "hole or overlap before pane {index}");
                prop_assert!(end >= start);
                reached = end;
                if let Some(divider) = dividers.get(index) {
                    let (start, end) = span(divider.rect);
                    prop_assert!(close(start, reached) && end >= start);
                    reached = end;
                }
            }
            prop_assert!(close(reached, line.start + line.length));
        }

        #[test]
        fn panes_respect_their_ratios(card in card(), axis in axis(), ratios in ratios()) {
            let (panes, _) = split_card(card, axis, &ratios);
            let room = Line::of(card, axis).room(ratios.len());
            for (pane, ratio) in panes.iter().zip(normalized_ratios(&ratios)) {
                let length = match axis {
                    SplitAxis::Row => pane.rect.width,
                    SplitAxis::Column => pane.rect.height,
                };
                prop_assert!(close(length, ratio * room));
            }
        }

        #[test]
        fn any_ratios_are_normalised_to_one(
            ratios in prop::collection::vec(any::<f32>(), 1..=MAX_PANES),
        ) {
            let normalized = normalized_ratios(&ratios);
            prop_assert_eq!(normalized.len(), ratios.len());
            prop_assert!((normalized.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        }

        #[test]
        fn dragging_moves_only_the_neighbours_and_keeps_the_sum(
            card in card(),
            axis in axis(),
            ratios in prop::collection::vec(0.01_f32..10.0, 2..=MAX_PANES),
            divider in 0_usize..3,
            x in -100.0_f32..5000.0,
            y in -100.0_f32..5000.0,
        ) {
            let before = normalized_ratios(&ratios);
            let index = divider % (ratios.len() - 1);
            let after = drag_divider(card, axis, &ratios, index, Point::new(x, y), PANE_MIN);
            prop_assert!((after.iter().sum::<f32>() - 1.0).abs() < 1e-4);
            let room = Line::of(card, axis).room(ratios.len());
            let half = (before[index] + before[index + 1]) * room / 2.0;
            let least = PANE_MIN.max(MIN_PANE_RATIO * room).min(half);
            for (position, (old, new)) in before.iter().zip(&after).enumerate() {
                if position == index || position == index + 1 {
                    prop_assert!(new * room >= least - 0.05, "pane {position} is too small");
                } else {
                    prop_assert!((old - new).abs() < f32::EPSILON);
                }
            }
        }

        #[test]
        fn a_divider_follows_the_pointer_when_there_is_room(offset in 200.0_f32..600.0) {
            let pointer = Point::new(CARD.x + offset, 0.0);
            let ratios = drag_divider(CARD, SplitAxis::Row, &[0.3, 0.7], 0, pointer, PANE_MIN);
            let (_, dividers) = split_card(CARD, SplitAxis::Row, &ratios);
            prop_assert!(close(dividers[0].rect.center().x, pointer.x));
        }
    }
}
