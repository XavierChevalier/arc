use crate::scene::{Command, Corners, Fill, Quad, Scene};
use crate::tree::Node;

/// Paints the bars of an element over its content.
pub(super) fn paint<M>(node: &Node<M>, scene: &mut Scene) {
    for thumb in node.scrollbars.iter().flatten() {
        let thickness = thumb.area.width.min(thumb.area.height);
        scene.push(Command::Quad(Quad {
            rect: thumb.area,
            corners: Corners::all(thickness / 2.0),
            // The colour of the text stands out from what is behind.
            fill: Fill::Solid(node.style.text.color.alpha(thumb.opacity)),
            border: None,
            shadow: None,
        }));
    }
}
