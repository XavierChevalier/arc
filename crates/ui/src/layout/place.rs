//! From sizes relative to the parent to rectangles of the window.

use super::anchor::hang;
use crate::geometry::{Point, Size, Transform, Viewport, is_empty, union};
use crate::scene::Rect;
use crate::style::AnchorTarget;
use crate::tree::{Index, Node, Place, Tree};

/// Letters may stick out of their box by a little, such as the tail of an italic.
const TEXT_OVERHANG: f32 = 2.0;

pub(crate) fn place<M>(tree: &mut Tree<M>, viewport: Viewport) {
    for index in 0..tree.nodes.len() {
        tree.nodes[index].place = place_node(tree, index, viewport);
    }
    gather_ink(tree);
    order_painting(tree);
}

fn place_node<M>(tree: &Tree<M>, index: Index, viewport: Viewport) -> Place {
    let node = &tree.nodes[index];
    let parent = node.parent.map(|parent| &tree.nodes[parent]);
    let (origin, transform, clip, layer) = match parent {
        None => (Point::default(), Transform::IDENTITY, viewport.rect(), 0),
        Some(parent) => {
            let place = &parent.place;
            (
                place.origin - parent.scroll,
                place.transform,
                inner_clip(parent),
                place.layer,
            )
        }
    };
    let look = &node.style.look;
    let [x, y, wider, higher] = node.displacement;
    let (location, size) = (node.measure.layout.location, node.measure.layout.size);
    let size = Size::new(
        (size.width + wider).max(0.0),
        (size.height + higher).max(0.0),
    );
    let mut origin = origin + Point::new(location.x + x, location.y + y);
    if node.style.layout.sticky {
        origin.y = stick(tree, index, origin.y);
    }
    if let Some(anchor) = &look.anchor {
        let target = match anchor.target {
            AnchorTarget::Rect(rect) => rect,
            AnchorTarget::Parent => parent.map_or(viewport.rect(), |p| p.place.window_rect()),
        };
        let place = hang(size, target, anchor, viewport.rect());
        origin = transform.invert(place).unwrap_or(place);
    }
    let rect = snap(origin, size, viewport);
    Place {
        origin,
        rect,
        transform: transform.then_inner(&own_transform(node, rect)),
        // A floating element escapes the clips of its ancestors.
        clip: if node.floats() { viewport.rect() } else { clip },
        ink: Rect::default(),
        layer: layer + i32::from(look.layer.unwrap_or(0)),
        port_top: if node.style.layout.scrolls_y() {
            Some(origin.y)
        } else {
            parent.and_then(|parent| parent.place.port_top)
        },
    }
}

/// Keeps an element at the top of what scrolls it, without leaving its parent nor covering the
/// next element that sticks.
fn stick<M>(tree: &Tree<M>, index: Index, y: f32) -> f32 {
    let node = &tree.nodes[index];
    let Some(parent) = node.parent.map(|parent| &tree.nodes[parent]) else {
        return y;
    };
    let Some(top) = parent.place.port_top else {
        return y;
    };
    let height = node.measure.layout.size.height;
    let content = parent.place.origin.y - parent.scroll.y;
    let end = if parent.style.layout.scrolls_y() {
        f32::MAX
    } else {
        content + parent.measure.layout.size.height - parent.style.layout.padding.bottom
    };
    let mut next = tree.nodes[index + 1..parent.children.end].iter();
    let next = next.find(|node| node.style.layout.sticky);
    let next = next.map_or(end, |next| content + next.measure.layout.location.y);
    top.min(end.min(next) - height).max(y)
}

/// Edges are rounded rather than sizes, so that neighbours stay in contact.
fn snap(origin: Point, size: Size, viewport: Viewport) -> Rect {
    let (left, top) = (viewport.snap(origin.x), viewport.snap(origin.y));
    let right = viewport.snap(origin.x + size.width);
    let bottom = viewport.snap(origin.y + size.height);
    Rect::new(left, top, right - left, bottom - top)
}

fn own_transform<M>(node: &Node<M>, rect: Rect) -> Transform {
    let (look, shown) = (&node.style.look, &node.shown);
    let origin = Point::new(
        rect.x + rect.width * look.origin[0],
        rect.y + rect.height * look.origin[1],
    );
    let offset = Point::new(shown.offset[0], shown.offset[1]);
    if (shown.scale - 1.0).abs() < f32::EPSILON && offset == Point::default() {
        Transform::IDENTITY
    } else {
        Transform::around(origin, shown.scale, offset)
    }
}

/// What a node lets its children paint.
fn inner_clip<M>(node: &Node<M>) -> Rect {
    if node.clips() {
        node.place.clip.intersect(&node.place.window_rect())
    } else {
        node.place.clip
    }
}

fn gather_ink<M>(tree: &mut Tree<M>) {
    for index in (0..tree.nodes.len()).rev() {
        let node = &tree.nodes[index];
        let own = node.place.transform.apply_rect(own_ink(node));
        // The children have been visited: what they paint is in `ink` already.
        let ink = union(own, node.place.ink).intersect(&node.place.clip);
        tree.nodes[index].place.ink = ink;
        let floats = tree.nodes[index].floats();
        if let Some(parent) = tree.nodes[index].parent
            && !floats
        {
            let gathered = union(tree.nodes[parent].place.ink, ink);
            tree.nodes[parent].place.ink = gathered;
        }
    }
}

fn own_ink<M>(node: &Node<M>) -> Rect {
    let rect = node.place.rect;
    let content = rect.inset(-TEXT_OVERHANG);
    let Some(shadow) = node.style.look.shadow else {
        return content;
    };
    let mut halo = rect.inset(-(shadow.blur * 2.0 + shadow.spread).max(0.0));
    halo.x += shadow.offset[0];
    halo.y += shadow.offset[1];
    union(content, halo)
}

fn order_painting<M>(tree: &mut Tree<M>) {
    let floating = |index: &Index| tree.nodes[*index].floats();
    let mut roots: Vec<Index> = tree
        .reading_order
        .iter()
        .copied()
        .filter(floating)
        .collect();
    if !tree.nodes.is_empty() && !floating(&0) {
        roots.insert(0, 0);
    }
    roots.sort_by_key(|index| tree.nodes[*index].place.layer);
    let mut order = Vec::with_capacity(tree.nodes.len());
    for root in &roots {
        tree.walk_painted(*root, &mut order);
    }
    tree.roots = roots;
    tree.paint_order = order;
}

/// Whether anything of the node can be seen.
pub(crate) fn is_visible(place: &Place) -> bool {
    !is_empty(place.ink)
}
