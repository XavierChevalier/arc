use super::edit::next_id;
use super::history::{History, Patch, Snapshot};
use super::{Board, Edit, Shape, ShapeId, ShapeKind};
use crate::time::Timestamp;
use std::collections::BTreeSet;

/// A board being edited, with everything needed to go back.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardEditor {
    board: Board,
    history: History,
}

impl BoardEditor {
    pub fn new(board: Board) -> Self {
        Self {
            board,
            history: History::default(),
        }
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn into_board(self) -> Board {
        self.board
    }

    /// Changes the board and returns the shapes concerned, from bottom to top: what should be
    /// selected next. An edit that changes nothing leaves no trace in the history, and one that
    /// would put a shape at an impossible place is ignored.
    pub fn apply(&mut self, edit: Edit, now: Timestamp) -> Vec<ShapeId> {
        let targets = edit.targets().to_vec();
        let first_new = next_id(&self.board.shapes);
        let concerns = |shape: &Shape| targets.contains(&shape.id) || shape.id >= first_new;

        let before = Snapshot::of(&self.board, concerns);
        edit.perform(&mut self.board.shapes, &mut self.board.background);
        let after = Snapshot::of(&self.board, concerns);

        if !after.is_sound() {
            after.replaced_by(&before, &mut self.board);
            return before.ids().collect();
        }
        let ids = after.ids().collect();
        if before != after {
            self.board.updated_at = now;
            self.history.record(Patch { before, after });
        }
        ids
    }

    /// From here to [`Self::end_group`], every edit is part of a single step: call it when a drag
    /// starts.
    pub fn begin_group(&mut self) {
        self.history.open_group();
    }

    pub fn end_group(&mut self) {
        self.history.close_group();
    }

    /// Forgets the open group and all it did: the gesture was interrupted.
    pub fn abandon_group(&mut self) {
        self.history.abandon_group(&mut self.board);
    }

    /// Not part of the history: a name is not drawn on the board.
    pub fn rename(&mut self, name: impl Into<String>, now: Timestamp) {
        self.board.name = name.into();
        self.board.updated_at = now;
    }

    /// The images of the board, and those that going back or forward would bring back.
    pub fn assets(&self) -> BTreeSet<&str> {
        let present = self.board.shapes.iter();
        present
            .chain(self.history.shapes())
            .filter_map(|shape| match &shape.kind {
                ShapeKind::Image { asset, .. } => Some(asset.as_str()),
                _ => None,
            })
            .collect()
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Takes back the last step and returns the shapes concerned that still exist. `None` when
    /// there is nothing to take back.
    pub fn undo(&mut self, now: Timestamp) -> Option<Vec<ShapeId>> {
        let ids = self.history.undo(&mut self.board)?;
        self.board.updated_at = now;
        Some(ids)
    }

    pub fn redo(&mut self, now: Timestamp) -> Option<Vec<ShapeId>> {
        let ids = self.history.redo(&mut self.board)?;
        self.board.updated_at = now;
        Some(ids)
    }
}

#[cfg(test)]
mod tests;
