//! Elements that slide to their new place when their siblings change.

use super::Ui;
use super::dresser::Pace;
use crate::element::{Content, ElementId};
use crate::motion::{Motion, Track};
use crate::scene::Rect;
use crate::tree::{Index, Tree};

/// How far an element still is from its place, and how much larger it is.
struct Gliding(Track<4>);

/// An element whose siblings have changed, and where it was.
pub(super) struct Departure {
    index: Index,
    from: Rect,
    motion: Motion,
}

/// Less than this is rounding noise.
const NOISE: f32 = 0.25;

/// Notes where the elements are before the layout of `tree` moves them.
pub(super) fn departures<M>(tree: &Tree<M>, previous: &Tree<M>) -> Vec<Departure> {
    let mut found = Vec::new();
    for parent in &tree.nodes {
        let children = parent.children.clone();
        let glides = |index: &Index| {
            let motion = tree.nodes[*index].motion.as_ref();
            motion.is_some_and(|motion| motion.glide.is_some())
        };
        if !children.clone().any(|index| glides(&index)) {
            continue;
        }
        let Some(old_parent) = previous.index.get(&parent.id) else {
            continue;
        };
        let old_children = previous.nodes[*old_parent].children.clone();
        if family(tree, children.clone()).eq(family(previous, old_children)) {
            continue;
        }
        for index in children.filter(glides) {
            let node = &tree.nodes[index];
            let motion = node.motion.as_ref().and_then(|motion| motion.glide);
            let old = previous.index.get(&node.id);
            if let (Some(motion), Some(old)) = (motion, old) {
                let from = previous.laid_out(*old);
                found.push(Departure {
                    index,
                    from,
                    motion,
                });
            }
        }
    }
    found
}

/// The children that count, in order.
fn family<M>(
    tree: &Tree<M>,
    children: impl Iterator<Item = Index>,
) -> impl Iterator<Item = ElementId> {
    let nodes = children.map(|index| &tree.nodes[index]);
    nodes.filter(|node| !node.flags.leaving).map(|node| node.id)
}

impl<M: Clone + 'static> Ui<M> {
    /// Puts each element back where it was, on its way to its new place.
    pub(super) fn glide(&mut self, departures: Vec<Departure>, pace: Pace) {
        for Departure {
            index,
            from,
            motion,
        } in departures
        {
            let to = self.tree.laid_out(index);
            let change = [
                from.x - to.x,
                from.y - to.y,
                from.width - to.width,
                from.height - to.height,
            ];
            if change.iter().any(|change| change.abs() > NOISE) {
                let id = self.tree.nodes[index].id;
                let track = self.memory.take::<Gliding>(id).map(|gliding| gliding.0);
                let mut track = track.unwrap_or_else(|| Track::at_rest([0.0; 4], 0.05));
                track.push(change, pace.of(motion), pace.now);
                self.memory.insert(id, Gliding(track));
            }
        }
        let mut spread = Vec::new();
        for (index, node) in self.tree.nodes.iter_mut().enumerate() {
            if node
                .motion
                .as_ref()
                .is_none_or(|motion| motion.glide.is_none())
            {
                continue;
            }
            let Some(Gliding(track)) = self.memory.get::<Gliding>(node.id) else {
                continue;
            };
            if track.is_settled(pace.now) {
                self.memory.remove::<Gliding>(node.id);
                continue;
            }
            self.moving = true;
            let [x, y, width, height] = track.values(pace.now);
            // A page is drawn again at each new size: it takes the final one at once.
            let is_page = matches!(node.content, Content::Surface(_));
            node.displacement = if is_page {
                [x, y, 0.0, 0.0]
            } else {
                [x, y, width, height]
            };
            spread.push((index, [width.max(0.0), height.max(0.0)]));
        }
        for (index, extra) in spread {
            self.spread_pages(index, extra);
        }
    }

    /// While a frame shrinks around a page, which already has its final size, the page goes on to
    /// the edges of the frame rather than leave a band empty.
    fn spread_pages(&mut self, frame: Index, extra: [f32; 2]) {
        let around = self.tree.nodes[frame].measure.layout.size;
        for index in self.tree.nodes[frame].children.clone() {
            let node = &mut self.tree.nodes[index];
            if !matches!(node.content, Content::Surface(_)) {
                continue;
            }
            let size = node.measure.layout.size;
            let fills = |side: f32, around: f32| (side - around).abs() < 1.0;
            node.displacement = [
                0.0,
                0.0,
                if fills(size.width, around.width) {
                    extra[0]
                } else {
                    0.0
                },
                if fills(size.height, around.height) {
                    extra[1]
                } else {
                    0.0
                },
            ];
        }
    }
}
