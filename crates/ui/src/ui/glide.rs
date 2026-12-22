//! Elements that slide to their new place when their siblings change.

use super::Ui;
use super::dresser::{Appearance, Pace};
use crate::element::{Arrival, Content, ElementId};
use crate::geometry::Point;
use crate::motion::{Motion, Track};
use crate::scene::Rect;
use crate::tree::{Index, Node, Tree};

/// How far an element still is from its place, and how much larger it is.
struct Gliding(Track<4>);

/// An element that is about to move, and where it starts.
pub(super) struct Departure {
    index: Index,
    start: Start,
    motion: Motion,
}

enum Start {
    /// There, seen from its parent.
    From(Rect),
    /// In place of an element that has just gone, and that must not linger.
    Succeeding(Rect, ElementId),
    /// It is new, and this sibling makes room for it.
    Beside(Index),
}

/// Less than this is rounding noise.
const NOISE: f32 = 0.25;

/// The elements that glide, with what each one does when it is new.
fn gliding<M>(node: &Node<M>) -> Option<(Motion, &Arrival)> {
    let motion = node.motion.as_ref()?;
    Some((motion.glide?, &motion.arrival))
}

/// Notes where the elements are before the layout of `tree` moves them.
pub(super) fn departures<M>(tree: &Tree<M>, previous: &Tree<M>) -> Vec<Departure> {
    let mut found = Vec::new();
    for parent in &tree.nodes {
        let children = parent.children.clone();
        let glides = |index: &Index| gliding(&tree.nodes[*index]).is_some();
        if !children.clone().any(|index| glides(&index)) {
            continue;
        }
        let Some(old_parent) = previous.index.get(&parent.id) else {
            continue;
        };
        let old_parent = &previous.nodes[*old_parent];
        let old_children = old_parent.children.clone();
        if family(tree, children.clone()).eq(family(previous, old_children)) {
            continue;
        }
        let staying = |index: &Index| {
            let node = &tree.nodes[*index];
            glides(index) && !node.flags.leaving && previous.index.contains_key(&node.id)
        };
        for index in children.clone() {
            let node = &tree.nodes[index];
            let Some((motion, arrival)) = gliding(node) else {
                continue;
            };
            let start = if let Some(old) = previous.index.get(&node.id) {
                Some(Start::From(previous.laid_out(*old)))
            } else if let Some(start) = succession(tree, previous, old_parent, arrival) {
                Some(start)
            } else if *arrival == Arrival::Settled {
                None
            } else {
                let mut others = children.clone().filter(staying);
                let after = others.clone().find(|other| *other > index);
                let before = others.rfind(|other| *other < index);
                before.or(after).map(Start::Beside)
            };
            found.extend(start.map(|start| Departure {
                index,
                start,
                motion,
            }));
        }
    }
    found
}

/// From the place of the element that this one succeeds, seen from `parent`.
fn succession<M>(
    tree: &Tree<M>,
    previous: &Tree<M>,
    parent: &Node<M>,
    arrival: &Arrival,
) -> Option<Start> {
    let Arrival::Succeeding(key) = arrival else {
        return None;
    };
    let old = previous.nodes.iter().find(|node| {
        node.key.as_ref() == Some(key) && !node.flags.leaving && !tree.contains(node.id)
    })?;
    let place = old.place.window_rect();
    let transform = parent.place.transform;
    let corner = transform.invert(Point::new(place.x, place.y))?;
    let far = transform.invert(Point::new(place.right(), place.bottom()))?;
    let Point { x, y } = corner - parent.place.origin + parent.scroll;
    let place = Rect::new(x, y, far.x - corner.x, far.y - corner.y);
    Some(Start::Succeeding(place, old.id))
}

/// The place of an element that is still closed, against the side away from its neighbour.
fn folded(place: Rect, beside: Rect) -> Rect {
    let Rect {
        x,
        y,
        width,
        height,
    } = place;
    if x >= beside.right() {
        Rect::new(place.right(), y, 0.0, height)
    } else if place.right() <= beside.x {
        Rect::new(x, y, 0.0, height)
    } else if y >= beside.bottom() {
        Rect::new(x, place.bottom(), width, 0.0)
    } else {
        Rect::new(x, y, width, 0.0)
    }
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
    /// Ends the exit of an element before it begins.
    fn send_away(&mut self, id: ElementId) {
        if let Some(index) = self.tree.index.get(&id) {
            self.tree.nodes[*index].shown.opacity = 0.0;
            self.memory.insert(id, Appearance::over());
        }
    }

    /// Puts each element back where it was, on its way to its new place.
    pub(super) fn glide(&mut self, departures: Vec<Departure>, pace: Pace) {
        for Departure {
            index,
            start,
            motion,
        } in departures
        {
            let to = self.tree.laid_out(index);
            let from = match start {
                Start::From(place) => place,
                Start::Succeeding(place, old) => {
                    self.send_away(old);
                    place
                }
                Start::Beside(sibling) => folded(to, self.tree.laid_out(sibling)),
            };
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
        for index in 0..self.tree.nodes.len() {
            let node = &self.tree.nodes[index];
            if gliding(node).is_none() {
                continue;
            }
            let id = node.id;
            let Some(Gliding(track)) = self.memory.get::<Gliding>(id) else {
                continue;
            };
            if track.is_settled(pace.now) {
                self.memory.remove::<Gliding>(id);
                continue;
            }
            self.moving = true;
            let displacement = track.values(pace.now);
            self.tree.displace(index, displacement);
        }
    }
}

impl<M> Tree<M> {
    /// A page is drawn again at each new size, so it takes the largest one at once: the last one
    /// when it grows, and when it shrinks the one that still covers its place.
    fn displace(&mut self, index: Index, [x, y, width, height]: [f32; 4]) {
        let more = [width.max(0.0), height.max(0.0)];
        let is_page = |node: &Node<M>| matches!(node.content, Content::Surface(_));
        let node = &mut self.nodes[index];
        let [width, height] = if is_page(node) { more } else { [width, height] };
        node.displacement = [x, y, width, height];
        for page in node.children.clone() {
            let page = &mut self.nodes[page];
            if is_page(page) {
                page.displacement = [0.0, 0.0, more[0], more[1]];
            }
        }
    }
}
