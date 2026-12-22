use crate::element::{ArrowKeys, Element, ElementId, Opening};
use crate::scene::Rect;
use crate::style::{Align, Anchor, AnchorTarget, Prop, Side};

/// A popup on screen.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) struct OpenPopup {
    pub trigger: ElementId,
    pub opening: Opening,
    /// Where it hangs from, if not from its element.
    pub at: Option<Rect>,
    pub by_keyboard: bool,
}

/// Above the panels of the view.
const LAYER: i16 = 1000;

/// Adds the open popups of an element to its children.
pub(in crate::ui) fn hang_popups<M>(id: ElementId, element: &mut Element<M>, open: &[OpenPopup]) {
    for popup in open.iter().filter(|popup| popup.trigger == id) {
        let mut known = element.popups.iter();
        let Some(source) = known.find(|known| known.opening == popup.opening) else {
            continue;
        };
        let content = hang((source.build)(), popup);
        element.children.push(content);
        element.flags.open = true;
    }
}

fn hang<M>(mut content: Element<M>, popup: &OpenPopup) -> Element<M> {
    let (side, gap) = match popup.opening {
        Opening::Press => (Side::Below, 6.0),
        Opening::Context => (Side::Below, 2.0),
        Opening::Submenu => (Side::Right, 2.0),
    };
    let anchor = Anchor {
        target: popup.at.map_or(AnchorTarget::Parent, AnchorTarget::Rect),
        side,
        align: Align::Start,
        gap,
    };
    // Placed first, so that the choices of the content win.
    content
        .props
        .splice(0..0, [Prop::Layer(LAYER), Prop::Anchor(anchor)]);
    if content.key.is_none() {
        content.key = Some(("popup", popup.opening as u64).into());
    }
    content.flags.popup = true;
    content.flags.focus_trap = true;
    if !popup.by_keyboard && is_list(content.flags.arrows) && !asks_for_focus(&content) {
        // Opened with the pointer, a menu does not point at its first item.
        content.flags.focusable = true;
        content.flags.autofocus = true;
    }
    content
}

fn is_list(arrows: Option<ArrowKeys>) -> bool {
    arrows.is_some()
}

fn asks_for_focus<M>(element: &Element<M>) -> bool {
    element.flags.autofocus || element.children.iter().any(asks_for_focus)
}
