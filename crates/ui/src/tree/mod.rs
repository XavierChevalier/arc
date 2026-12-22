//! The element tree flattened for one frame: identities, resolved styles, sizes and positions.
//!
//! Nodes are stored breadth first. The children of a node are therefore contiguous, parents come
//! before their descendants, and every pass over the tree is a loop: forwards to hand things down,
//! backwards to gather them.

mod build;
mod departure;
mod dress;
mod reuse;

pub(crate) use build::{Departed, Past};
pub(crate) use departure::pin;
pub(crate) use dress::Dresser;

use crate::element::{
    Choreography, Content, ElementId, ElementKey, Field, Flags, Handlers, List, Opening, Popup,
    Semantics,
};
use crate::fingerprint::FastMap;
use crate::geometry::{Point, Transform};
use crate::scene::Rect;
use crate::style::{BoxStyle, Look, Prop, StateSet, StateStyles, Style};
use crate::text::Paragraph;
use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

pub(crate) type Index = usize;

pub(crate) struct Node<M> {
    pub id: ElementId,
    pub key: Option<ElementKey>,
    pub parent: Option<Index>,
    pub children: Range<Index>,
    pub content: Content,
    pub handlers: Option<Box<Handlers<M>>>,
    pub semantics: Option<Box<Semantics>>,
    pub tooltip: Option<Cow<'static, str>>,
    /// `disabled`, `leaving` and `ignore_pointer` include those of the ancestors.
    pub flags: Flags,
    pub props: Vec<Prop>,
    pub states: StateStyles,
    /// The states that change the look of the element.
    pub sensitivity: StateSet,
    pub motion: Option<Box<Choreography>>,
    pub style: Style,
    /// What the style says, blended with an entrance or an exit.
    pub shown: Shown,
    pub collapse: Option<Box<Collapse>>,
    /// Added to the position and to the size found by the layout, during a glide.
    pub displacement: [f32; 4],
    /// Only for a virtual list.
    pub list: Option<Box<List<M>>>,
    pub field: Option<Box<Field<M>>>,
    pub popups: Vec<Popup<M>>,
    /// How far the content is scrolled.
    pub scroll: Point,
    pub scrollbars: [Option<ScrollThumb>; 2],
    pub measure: Measure,
    pub place: Place,
}

/// The visible part of a scrollbar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ScrollThumb {
    /// In the coordinates of the element.
    pub area: Rect,
    pub opacity: f32,
}

/// The part of the look that applies to the element and its descendants as a whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shown {
    pub opacity: f32,
    pub scale: f32,
    pub offset: [f32; 2],
}

impl Default for Shown {
    fn default() -> Self {
        Self::from(&Look::default())
    }
}

impl From<&Look> for Shown {
    fn from(look: &Look) -> Self {
        Self {
            opacity: look.opacity,
            scale: look.scale,
            offset: look.offset,
        }
    }
}

/// An element that has only a part of its height: the rest is cut.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Collapse {
    /// From 0 to 1.
    pub share: f32,
    /// The style seen from the parent. Seen from its children, the element is whole.
    pub outside: BoxStyle,
}

/// What the layout found, before rounding. Carried over while nothing changes below the node.
#[derive(Default)]
pub(crate) struct Measure {
    pub cache: taffy::Cache,
    /// Relative to the parent.
    pub layout: taffy::Layout,
    pub natural: Option<Arc<Paragraph>>,
    /// The text as last painted, and for which width.
    pub fitted: Option<(u32, Arc<Paragraph>)>,
}

/// Where the element ended up.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    /// Position before rounding, in the coordinates of `transform`.
    pub origin: Point,
    /// On the grid of physical pixels, in the coordinates of `transform`.
    pub rect: Rect,
    /// From the coordinates of `rect` to the window.
    pub transform: Transform,
    /// What the ancestors let through, in window coordinates.
    pub clip: Rect,
    /// Everything painted by the element and its descendants, in window coordinates.
    pub ink: Rect,
    pub layer: i32,
    /// The top of what scrolls the children, before rounding.
    pub port_top: Option<f32>,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            origin: Point::default(),
            rect: Rect::default(),
            transform: Transform::IDENTITY,
            clip: Rect::default(),
            ink: Rect::default(),
            layer: 0,
            port_top: None,
        }
    }
}

impl Place {
    /// The element in window coordinates.
    pub(crate) fn window_rect(&self) -> Rect {
        self.transform.apply_rect(self.rect)
    }
}

pub(crate) struct Tree<M> {
    pub nodes: Vec<Node<M>>,
    pub index: FastMap<ElementId, Index>,
    /// Every node in the order of the view.
    pub reading_order: Vec<Index>,
    /// Every node in the order of painting: the last one is on top.
    pub paint_order: Vec<Index>,
    /// The first node, then the elements with a layer of their own, from bottom to top.
    pub roots: Vec<Index>,
    /// Keys used twice under the same parent.
    pub duplicate_keys: Vec<String>,
}

impl<M> Default for Tree<M> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            index: FastMap::default(),
            reading_order: Vec::new(),
            paint_order: Vec::new(),
            roots: Vec::new(),
            duplicate_keys: Vec::new(),
        }
    }
}

impl<M> Tree<M> {
    pub(crate) fn find(&self, id: ElementId) -> Option<&Node<M>> {
        self.index.get(&id).map(|index| &self.nodes[*index])
    }

    /// Whether the element is in the view, and not merely on its way out.
    pub(crate) fn contains(&self, id: ElementId) -> bool {
        self.find(id).is_some_and(|node| !node.flags.leaving)
    }

    /// The node and its ancestors, from the inside out.
    pub(crate) fn path(&self, from: Index) -> impl Iterator<Item = &Node<M>> {
        let start = self.nodes.get(from);
        std::iter::successors(start, |node| node.parent.map(|parent| &self.nodes[parent]))
    }

    /// The node and the ancestors that the pointer touches along with it. What hangs from an
    /// element is a child of it, but touching it is not touching the element.
    pub(crate) fn reach(&self, from: Index) -> impl Iterator<Item = &Node<M>> {
        let mut outside = false;
        self.path(from).take_while(move |node| {
            let touched = !outside;
            // The hanging element itself is the last one.
            outside |= node.hangs();
            touched
        })
    }

    pub(crate) fn path_of(&self, id: ElementId) -> impl Iterator<Item = &Node<M>> {
        let start = self.index.get(&id).copied();
        start.into_iter().flat_map(|index| self.path(index))
    }

    /// Whether `id` is `ancestor` or one of its descendants.
    pub(crate) fn is_within(&self, id: ElementId, ancestor: ElementId) -> bool {
        self.path_of(id).any(|node| node.id == ancestor)
    }

    /// The children from the bottom to the top: what sticks is above what scrolls under it.
    pub(crate) fn stacked(&self, parent: Index) -> Vec<Index> {
        let sticks = |index: &Index| self.nodes[*index].style.layout.sticky;
        let (mut order, sticky): (Vec<_>, Vec<_>) = self.nodes[parent]
            .children
            .clone()
            .partition(|index| !sticks(index));
        order.extend(sticky);
        order
    }

    /// Visits `from` and its descendants, parents first, skipping those `keep` refuses along with
    /// their descendants.
    pub(crate) fn walk(
        &self,
        from: Index,
        keep: impl Fn(&Node<M>) -> bool,
        order: &mut Vec<Index>,
    ) {
        let mut pending = vec![from];
        while let Some(index) = pending.pop() {
            order.push(index);
            let children = self.nodes[index].children.clone();
            pending.extend(children.rev().filter(|child| keep(&self.nodes[*child])));
        }
    }

    /// Visits what is painted along with `from`, from the bottom to the top.
    pub(crate) fn walk_painted(&self, from: Index, order: &mut Vec<Index>) {
        let mut pending = vec![from];
        while let Some(index) = pending.pop() {
            order.push(index);
            let children = self.stacked(index).into_iter().rev();
            pending.extend(children.filter(|child| !self.nodes[*child].floats()));
        }
    }
}

impl<M> Node<M> {
    /// Painted apart from its parent.
    pub(crate) fn floats(&self) -> bool {
        self.style.look.layer.is_some()
    }

    /// Hangs from its parent, out of the flow.
    pub(crate) fn hangs(&self) -> bool {
        self.flags.popup || self.style.look.anchor.is_some()
    }

    /// Enter and a click do something.
    pub(crate) fn activates(&self) -> bool {
        let mut popups = self.popups.iter();
        popups.any(|popup| popup.opening != Opening::Context)
            || self
                .handlers
                .as_ref()
                .is_some_and(|handlers| handlers.activates())
    }

    /// Whether the pointer stops here rather than reaching what is behind. Containers that paint
    /// nothing and do nothing are transparent.
    pub(crate) fn stops_pointer(&self) -> bool {
        if self.flags.ignore_pointer || self.flags.leaving {
            return false;
        }
        !matches!(self.content, Content::None)
            || self.style.look.paints()
            || self.tooltip.is_some()
            || self.flags.focusable
            || self.style.layout.scroll.is_some()
            || !self.popups.is_empty()
            || self.handlers.as_ref().is_some_and(|h| h.takes_pointer())
    }

    /// Can have the keyboard focus.
    pub(crate) fn can_focus(&self) -> bool {
        !self.flags.disabled && !self.flags.leaving && (self.flags.focusable || self.activates())
    }

    /// The style seen from the parent.
    pub(crate) fn outside(&self) -> &BoxStyle {
        let collapse = self.collapse.as_ref();
        collapse.map_or(&self.style.layout, |collapse| &collapse.outside)
    }

    /// Cuts its descendants at its edge.
    pub(crate) fn clips(&self) -> bool {
        self.style.layout.clip || self.collapse.is_some()
    }

    pub(crate) fn surface(&self) -> Option<u64> {
        match self.content {
            Content::Surface(id) => Some(id),
            _ => None,
        }
    }
}
