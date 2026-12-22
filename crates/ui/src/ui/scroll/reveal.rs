use super::{JUMP, Scroll};
use crate::element::{ElementId, ElementKey};
use crate::geometry::Point;
use crate::motion::Motion;
use crate::scene::Rect;
use crate::tree::{Index, Tree};
use crate::ui::Ui;
use crate::ui::dresser::Pace;
use std::ops::Range;

/// An element to bring into view at the next frame.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) enum Reveal {
    Id(ElementId),
    /// Kept until such an element exists.
    Key(ElementKey),
}

/// The position closest to `current` that shows `wanted` whole, or its start if it is too long.
/// The first `covered` pixels are hidden by something else.
pub(super) fn closest(current: f32, port: f32, wanted: &Range<f32>, covered: f32) -> f32 {
    let (last, first) = (wanted.start - covered, wanted.end - port);
    if last < first {
        return last;
    }
    current.clamp(first, last)
}

impl<M: Clone + 'static> Ui<M> {
    /// Scrolls whatever is needed to show the element with this key, now or as soon as it exists.
    pub fn reveal(&mut self, key: impl Into<ElementKey>) {
        self.reveals.push(Reveal::Key(key.into()));
    }

    pub(super) fn apply_reveals(&mut self, previous: &Tree<M>, pace: Pace) {
        let mut wanted = Vec::new();
        for (index, node) in self.tree.nodes.iter().enumerate() {
            let before = previous
                .find(node.id)
                .is_some_and(|node| node.flags.revealed);
            if node.flags.revealed && !before {
                wanted.push(index);
            }
        }
        let tree = &self.tree;
        self.reveals.retain(|reveal| {
            let index = match reveal {
                Reveal::Id(id) => tree.index.get(id).copied(),
                Reveal::Key(key) => tree.reading_order.iter().copied().find(|index| {
                    let node = &tree.nodes[*index];
                    node.key.as_ref() == Some(key) && !node.flags.leaving
                }),
            };
            wanted.extend(index);
            index.is_none() && matches!(reveal, Reveal::Key(_))
        });
        for index in wanted {
            let area = self.tree.laid_out(index);
            self.bring_into_view(index, area, pace, |id| {
                let is_new = previous.find(id).is_none();
                if is_new {
                    Motion::Instant
                } else {
                    pace.of(JUMP)
                }
            });
        }
    }

    /// Keeps the caret in sight, with a few letters around it. At once: the text would lag behind
    /// the fingers.
    pub(super) fn reveal_caret(&mut self, leaf: Index, caret: Rect, pace: Pace) {
        const LETTERS: f32 = 24.0;
        let port = self.tree.nodes[leaf]
            .parent
            .map(|field| self.tree.laid_out(field));
        let margin = port.map_or(0.0, |port| LETTERS.min(port.width / 4.0));
        let place = self.tree.laid_out(leaf);
        let area = Rect::new(
            place.x + caret.x - margin,
            place.y + caret.y,
            caret.width + 2.0 * margin,
            caret.height,
        );
        self.bring_into_view(leaf, area, pace, |_| Motion::Instant);
    }

    /// Scrolls every container around the element, from the inside out, to show an area given in
    /// the coordinates of its parent.
    fn bring_into_view(
        &mut self,
        target: Index,
        mut area: Rect,
        pace: Pace,
        motion: impl Fn(ElementId) -> Motion,
    ) {
        let mut covered = self.header_height(target);
        let mut index = target;
        while let Some(parent) = self.tree.nodes[index].parent {
            let node = &self.tree.nodes[parent];
            if let Some(scroll) = self.memory.get_mut::<Scroll>(node.id) {
                let goal = scroll.goal();
                let x = closest(goal.x, scroll.port.width, &(area.x..area.right()), 0.0);
                let y = closest(
                    goal.y,
                    scroll.port.height,
                    &(area.y..area.bottom()),
                    covered,
                );
                scroll.move_to(Point::new(x, y), motion(node.id), pace.now);
                let goal = scroll.goal();
                area.x -= goal.x;
                area.y -= goal.y;
                covered = 0.0;
            }
            covered = covered.max(self.header_height(parent));
            let place = self.tree.laid_out(parent);
            area.x += place.x;
            area.y += place.y;
            index = parent;
        }
    }

    /// The height of the sticky sibling that stays above the element.
    fn header_height(&self, index: Index) -> f32 {
        let node = &self.tree.nodes[index];
        let Some(parent) = node.parent else {
            return 0.0;
        };
        let above = self.tree.nodes[parent].children.start..index;
        let mut above = above.rev();
        let header = above.find(|index| self.tree.nodes[*index].style.layout.sticky);
        header.map_or(0.0, |header| self.tree.laid_out(header).height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn what_is_revealed_can_be_seen_whole_if_it_fits(
            current in 0.0_f32..1000.0, port in 50.0_f32..400.0,
            start in 0.0_f32..1000.0, length in 0.0_f32..400.0, covered in 0.0_f32..40.0,
        ) {
            let position = closest(current, port, &(start..start + length), covered);
            prop_assert!(position <= start - covered + 0.01, "its start is visible");
            if length + covered <= port {
                prop_assert!(start + length <= position + port + 0.01, "its end too");
            }
        }
    }

    #[test]
    fn what_is_already_visible_does_not_move() {
        assert!((closest(100.0, 200.0, &(150.0..180.0), 0.0) - 100.0).abs() < f32::EPSILON);
    }
}
