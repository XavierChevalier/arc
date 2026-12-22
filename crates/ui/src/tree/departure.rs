//! Turns elements of the previous frame back into something a view could have returned, to keep
//! showing what the view no longer has.

use super::{Index, Tree};
use crate::element::{Content, Element, Flags};
use crate::scene::Rect;
use crate::style::{Edges, Length, Prop};

impl<M> Tree<M> {
    /// Takes an element and its descendants out of the tree, without what makes them react.
    pub(crate) fn dismantle(&mut self, index: Index) -> Element<M> {
        let children = self.nodes[index].children.clone();
        let children = children.map(|child| self.dismantle(child)).collect();
        let node = &mut self.nodes[index];
        let content = std::mem::replace(&mut node.content, Content::Moved);
        let mut element = Element::new(content);
        element.id = Some(node.id);
        element.key.clone_from(&node.key);
        element.props = std::mem::take(&mut node.props);
        element.states = std::mem::take(&mut node.states);
        element.motion = node.motion.take();
        element.flags = Flags {
            leaving: true,
            ignore_pointer: true,
            disabled: node.flags.disabled,
            selected: node.flags.selected,
            hover_group: node.flags.hover_group,
            popup: node.flags.popup,
            ..Flags::default()
        };
        element.children = children;
        element
    }

    /// Where the element was laid out, relative to its parent.
    pub(crate) fn laid_out(&self, index: Index) -> Rect {
        let layout = &self.nodes[index].measure.layout;
        let (location, size) = (layout.location, layout.size);
        Rect::new(location.x, location.y, size.width, size.height)
    }
}

/// Takes an element out of the flow, exactly where it was, so that its siblings close the gap.
pub(crate) fn pin<M>(element: &mut Element<M>, at: Rect) {
    let hangs = |prop: &Prop| matches!(prop, Prop::Anchor(_));
    let (width, height) = (Length::Px(at.width), Length::Px(at.height));
    element.props.extend([
        Prop::Width(width),
        Prop::Height(height),
        Prop::MinWidth(Length::Px(0.0)),
        Prop::MinHeight(Length::Px(0.0)),
        Prop::MaxWidth(Length::Auto),
        Prop::MaxHeight(Length::Auto),
        Prop::Margin(Edges::all(Some(Length::Px(0.0)))),
    ]);
    if !element.props.iter().any(hangs) {
        element.props.push(Prop::Absolute);
        element.props.push(Prop::Inset(Edges {
            left: Some(Length::Px(at.x)),
            top: Some(Length::Px(at.y)),
            right: Some(Length::Auto),
            bottom: Some(Length::Auto),
        }));
    }
}
