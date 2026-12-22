//! Our nodes seen as a `taffy` tree.

use super::measure::{TextLeaf, measure_text};
use crate::geometry::Viewport;
use crate::style::{BoxStyle, Length};
use crate::text::TextEngine;
use crate::tree::Node;
use std::ops::Range;
use taffy::{
    AvailableSpace, CacheTree, CalcHandle, Layout, LayoutContainingBlock, LayoutFlexboxContainer,
    LayoutInput, LayoutOutput, LayoutPartialTree, NodeId, RequestedAxis, RunMode, SizingMode,
    TraversePartialTree, compute_cached_layout, compute_flexbox_layout, compute_leaf_layout,
    compute_oof_layout,
};

pub(super) struct Solver<'a, M> {
    pub nodes: &'a mut [Node<M>],
    pub text: &'a mut TextEngine,
    pub viewport: Viewport,
    /// Computations that the cache could not avoid.
    pub computed: u64,
}

impl<M> Solver<'_, M> {
    fn node(&self, id: NodeId) -> &Node<M> {
        &self.nodes[usize::from(id)]
    }

    /// Lays out the whole element, then shows only a part of its height to the parent.
    fn compute_collapsed(
        &mut self,
        id: NodeId,
        share: f32,
        mut inputs: LayoutInput,
    ) -> LayoutOutput {
        let imposed = inputs.known_dimensions.height.take();
        let performs = inputs.run_mode == RunMode::PerformLayout;
        inputs.axis = RequestedAxis::Both;
        inputs.sizing_mode = SizingMode::InherentSize;
        inputs.run_mode = RunMode::ComputeSize;
        let mut output = compute_cached_layout(self, id, inputs, Self::compute);
        let whole = output.size.height;
        if performs {
            inputs.run_mode = RunMode::PerformLayout;
            inputs.known_dimensions.height = Some(whole);
            output = compute_cached_layout(self, id, inputs, Self::compute);
        }
        output.size.height = imposed.unwrap_or(whole * share);
        output
    }

    /// A text field does not grow sideways with what is typed in it.
    fn fit_field(&self, id: NodeId, mut inputs: LayoutInput) -> LayoutInput {
        const WIDTH: f32 = 160.0;
        let node = self.node(id);
        let width = &mut inputs.known_dimensions.width;
        let free = node.style.layout.width == Length::Auto && width.is_none();
        if node.field.is_some() && free && inputs.run_mode != RunMode::PerformHiddenLayout {
            *width = Some(match inputs.available_space.width {
                AvailableSpace::Definite(available) => available.min(WIDTH),
                AvailableSpace::MinContent | AvailableSpace::MaxContent => WIDTH,
            });
        }
        inputs
    }

    fn compute(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        self.computed += 1;
        let index = usize::from(id);
        let node = &self.nodes[index];
        if node.children.is_empty() {
            return self.compute_leaf(index, inputs);
        }
        // Only a popup may hang from a text.
        let mut output = if node.content.text().is_some() {
            self.compute_leaf(index, inputs)
        } else {
            compute_flexbox_layout(self, id, inputs)
        };
        if inputs.run_mode == RunMode::PerformLayout {
            compute_oof_layout(self, id, &mut output);
        }
        output
    }

    fn compute_leaf(&mut self, index: usize, inputs: LayoutInput) -> LayoutOutput {
        let node = &mut self.nodes[index];
        let style = node.style.layout;
        let Some(content) = node.content.text() else {
            return compute_leaf_layout(inputs, &style, no_calc, |_, _| taffy::Size::ZERO);
        };
        let mut baseline = None;
        let mut output = compute_leaf_layout(inputs, &style, no_calc, |known, available| {
            let leaf = TextLeaf {
                content,
                style: &node.style.text,
                natural: &mut node.measure.natural,
            };
            let measured = measure_text(leaf, self.text, self.viewport, known, available);
            baseline = Some(style.padding.top + measured.baseline);
            measured.size
        });
        output.baselines.first = baseline;
        output.baselines.last = baseline;
        output
    }
}

fn no_calc(_: CalcHandle, _: f32) -> f32 {
    0.0
}

pub(super) struct Children(Range<usize>);

impl Iterator for Children {
    type Item = NodeId;

    fn next(&mut self) -> Option<NodeId> {
        self.0.next().map(NodeId::from)
    }
}

impl<M> TraversePartialTree for Solver<'_, M> {
    type ChildIter<'c>
        = Children
    where
        Self: 'c;

    fn child_ids(&self, id: NodeId) -> Children {
        Children(self.node(id).children.clone())
    }

    fn child_count(&self, id: NodeId) -> usize {
        self.node(id).children.len()
    }

    fn get_child_id(&self, id: NodeId, position: usize) -> NodeId {
        NodeId::from(self.node(id).children.start + position)
    }
}

impl<M> LayoutPartialTree for Solver<'_, M> {
    type CustomIdent = String;

    type CoreContainerStyle<'s>
        = &'s BoxStyle
    where
        Self: 's;

    fn get_core_container_style(&self, id: NodeId) -> &BoxStyle {
        &self.node(id).style.layout
    }

    fn set_unrounded_layout(&mut self, id: NodeId, layout: &Layout) {
        self.nodes[usize::from(id)].measure.layout = *layout;
    }

    fn resolve_calc_value(&self, _: CalcHandle, _: f32) -> f32 {
        0.0
    }

    fn compute_child_layout(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        match &self.node(id).collapse {
            Some(collapse) if inputs.run_mode != RunMode::PerformHiddenLayout => {
                self.compute_collapsed(id, collapse.share, inputs)
            }
            _ => compute_cached_layout(self, id, self.fit_field(id, inputs), Self::compute),
        }
    }
}

impl<M> CacheTree for Solver<'_, M> {
    fn cache_get(&self, id: NodeId, input: &LayoutInput) -> Option<LayoutOutput> {
        self.node(id).measure.cache.get(input)
    }

    fn cache_store(&mut self, id: NodeId, input: &LayoutInput, output: LayoutOutput) {
        let cache = &mut self.nodes[usize::from(id)].measure.cache;
        cache.store(input, output);
    }

    fn cache_clear(&mut self, id: NodeId) {
        self.nodes[usize::from(id)].measure.cache.clear();
    }
}

impl<M> LayoutFlexboxContainer for Solver<'_, M> {
    type FlexboxContainerStyle<'s>
        = &'s BoxStyle
    where
        Self: 's;

    type FlexboxItemStyle<'s>
        = &'s BoxStyle
    where
        Self: 's;

    fn get_flexbox_container_style(&self, id: NodeId) -> &BoxStyle {
        &self.node(id).style.layout
    }

    fn get_flexbox_child_style(&self, id: NodeId) -> &BoxStyle {
        self.node(id).outside()
    }
}

/// Every element is the containing block of its absolute children, so none is ever hoisted and
/// there is nothing to remember.
impl<M> LayoutContainingBlock for Solver<'_, M> {
    type OofItemStyle<'s>
        = &'s BoxStyle
    where
        Self: 's;

    fn get_oof_item_style(&self, id: NodeId) -> &BoxStyle {
        self.node(id).outside()
    }

    fn clear_hoisted_children(&mut self, _: NodeId) {}

    fn add_hoisted_children(&mut self, _: NodeId, _: &[NodeId]) {}
}
