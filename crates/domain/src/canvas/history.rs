//! What was done to a board, and how to take it back.

use super::{Board, Shape, ShapeId};
use crate::theme::Rgb;
use std::collections::VecDeque;

/// More than anyone goes back, and little enough to keep long strokes from piling up.
const MAX_STEPS: usize = 200;

/// The shapes touched by a change, with their place in the pile, as they were at some point.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Snapshot {
    background: Rgb,
    /// By increasing position.
    shapes: Vec<(usize, Shape)>,
}

/// A change that can be read both ways.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Patch {
    pub(super) before: Snapshot,
    pub(super) after: Snapshot,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct History {
    done: VecDeque<Vec<Patch>>,
    undone: Vec<Vec<Patch>>,
    /// The step being built while a group is open.
    group: Option<Vec<Patch>>,
}

impl Snapshot {
    pub(super) fn of(board: &Board, wanted: impl Fn(&Shape) -> bool) -> Self {
        Self {
            background: board.background,
            shapes: board
                .shapes
                .iter()
                .enumerate()
                .filter(|(_, shape)| wanted(shape))
                .map(|(index, shape)| (index, shape.clone()))
                .collect(),
        }
    }

    pub(super) fn ids(&self) -> impl Iterator<Item = ShapeId> + '_ {
        self.shapes.iter().map(|(_, shape)| shape.id)
    }

    fn has_the_shapes_of(&self, other: &Self) -> bool {
        self.shapes.len() == other.shapes.len()
            && self.ids().all(|id| other.ids().any(|known| known == id))
    }

    pub(super) fn is_sound(&self) -> bool {
        self.shapes.iter().all(|(_, shape)| shape.is_sound())
    }

    /// Turns a board on which this snapshot was taken into what it was, or will be, at `other`.
    ///
    /// Untouched shapes keep their order: taking the touched ones out and putting the others back
    /// at their final position, lowest first, rebuilds the whole pile.
    pub(super) fn replaced_by(&self, other: &Self, board: &mut Board) {
        board
            .shapes
            .retain(|shape| self.ids().all(|id| id != shape.id));
        for (index, shape) in &other.shapes {
            let index = (*index).min(board.shapes.len());
            board.shapes.insert(index, shape.clone());
        }
        board.background = other.background;
    }
}

impl Patch {
    /// Two changes in a row to the same shapes are one: a drag does not have to keep every
    /// position it went through.
    fn follow(&mut self, next: Self) -> Option<Self> {
        if self.after.has_the_shapes_of(&next.before) {
            self.after = next.after;
            None
        } else {
            Some(next)
        }
    }
}

impl History {
    pub(super) fn record(&mut self, patch: Patch) {
        self.undone.clear();
        match &mut self.group {
            Some(step) => {
                let separate = match step.last_mut() {
                    Some(last) => last.follow(patch),
                    None => Some(patch),
                };
                step.extend(separate);
            }
            None => self.push(vec![patch]),
        }
    }

    fn push(&mut self, step: Vec<Patch>) {
        if step.iter().all(|patch| patch.before == patch.after) {
            return;
        }
        if self.done.len() == MAX_STEPS {
            self.done.pop_front();
        }
        self.done.push_back(step);
    }

    pub(super) fn open_group(&mut self) {
        self.close_group();
        self.group = Some(Vec::new());
    }

    pub(super) fn close_group(&mut self) {
        if let Some(step) = self.group.take() {
            self.push(step);
        }
    }

    pub(super) fn abandon_group(&mut self, board: &mut Board) {
        for patch in self.group.take().iter().flatten().rev() {
            patch.after.replaced_by(&patch.before, board);
        }
    }

    /// Every shape remembered, as it was at each step.
    pub(super) fn shapes(&self) -> impl Iterator<Item = &Shape> {
        let steps = self.done.iter().chain(&self.undone).chain(&self.group);
        steps
            .flatten()
            .flat_map(|patch| [&patch.before, &patch.after])
            .flat_map(|snapshot| snapshot.shapes.iter().map(|(_, shape)| shape))
    }

    pub(super) fn can_undo(&self) -> bool {
        !self.done.is_empty() || self.group.as_ref().is_some_and(|step| !step.is_empty())
    }

    pub(super) fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Returns the shapes that changed and still exist, or `None` without anything to undo.
    pub(super) fn undo(&mut self, board: &mut Board) -> Option<Vec<ShapeId>> {
        self.close_group();
        let step = self.done.pop_back()?;
        for patch in step.iter().rev() {
            patch.after.replaced_by(&patch.before, board);
        }
        let ids = touched(board, step.iter().map(|patch| &patch.before));
        self.undone.push(step);
        Some(ids)
    }

    pub(super) fn redo(&mut self, board: &mut Board) -> Option<Vec<ShapeId>> {
        let step = self.undone.pop()?;
        for patch in &step {
            patch.before.replaced_by(&patch.after, board);
        }
        let ids = touched(board, step.iter().map(|patch| &patch.after));
        self.done.push_back(step);
        Some(ids)
    }
}

fn touched<'a>(board: &Board, snapshots: impl Iterator<Item = &'a Snapshot>) -> Vec<ShapeId> {
    let ids: Vec<ShapeId> = snapshots.flat_map(Snapshot::ids).collect();
    board
        .shapes
        .iter()
        .map(|shape| shape.id)
        .filter(|id| ids.contains(id))
        .collect()
}
