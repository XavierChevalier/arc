//! Sizes and positions: `taffy` computes them, relative to the parent and unrounded; `place` turns
//! them into rectangles of the window, on the grid of physical pixels.

mod anchor;
mod flex_style;
mod measure;
mod place;
mod solver;

pub(crate) use measure::fitted_text;
pub(crate) use place::{is_visible, place};

use crate::geometry::Viewport;
use crate::style::Length;
use crate::text::TextEngine;
use crate::tree::Tree;
use taffy::{AvailableSpace, NodeId, Size};

/// Keeps what hangs from something smaller than the window. What does not fit is reached by
/// scrolling, if the element scrolls.
pub(crate) fn confine_floating<M>(tree: &mut Tree<M>, viewport: Viewport) {
    let room = |length: f32| (length - 2.0 * anchor::MARGIN).max(0.0);
    let confine = |limit: &mut Length, room: f32| match limit {
        Length::Auto => *limit = Length::Px(room),
        Length::Px(wanted) => *wanted = wanted.min(room),
        Length::Percent(_) => {}
    };
    for node in &mut tree.nodes {
        if node.style.look.anchor.is_some() {
            let layout = &mut node.style.layout;
            confine(&mut layout.max_width, room(viewport.size.width));
            confine(&mut layout.max_height, room(viewport.size.height));
        }
    }
}

/// Computes the size of every element. Returns how many of them had to be measured.
pub(crate) fn solve<M>(tree: &mut Tree<M>, viewport: Viewport, text: &mut TextEngine) -> u64 {
    if tree.nodes.is_empty() {
        return 0;
    }
    let mut solver = solver::Solver {
        nodes: &mut tree.nodes,
        text,
        viewport,
        computed: 0,
    };
    let space = Size {
        width: AvailableSpace::Definite(viewport.size.width),
        height: AvailableSpace::Definite(viewport.size.height),
    };
    taffy::compute_root_layout(&mut solver, NodeId::from(0_usize), space);
    solver.computed
}
