//! Turns changes of the state into documents to save.

use crate::effect::{Document, Effect};
use crate::features::{downloads, permissions, tweaks};
use crate::ports::storage::DocumentKey;
use crate::state::State;

/// A save for each document that changed since the last call. The runtime groups those that come
/// close together.
pub(super) fn changes(state: &mut State) -> Vec<Effect> {
    let mut documents = Vec::new();
    let mut deleted = Vec::new();
    if state.workspace.take_changed() {
        documents.push(Document::Workspace((*state.workspace).clone()));
    }
    if state.settings.take_changed() {
        documents.push(Document::Settings((*state.settings).clone()));
    }
    if state.tweaks.take_changed() {
        documents.push(Document::Tweaks(tweaks::worth_saving(state)));
    }
    if state.rules.take_changed() {
        documents.push(Document::RoutingRules((*state.rules).clone()));
    }
    if state.grants.take_changed() {
        documents.push(Document::Permissions(permissions::worth_saving(state)));
    }
    if state.never_save.take_changed() {
        documents.push(Document::NeverSavePasswords((*state.never_save).clone()));
    }
    if state.downloads.take_changed() {
        documents.push(Document::Downloads(downloads::worth_saving(state)));
    }
    for id in state.boards.take_changed() {
        match state.boards.get(id) {
            Some(session) => documents.push(Document::Board(session.board().clone())),
            None => deleted.push(DocumentKey::Board(id)),
        }
    }
    for id in state.notes.take_changed() {
        match state.notes.get(id) {
            Some(note) => documents.push(Document::Note(note.clone())),
            None => deleted.push(DocumentKey::Note(id)),
        }
    }
    documents
        .into_iter()
        .map(|document| Effect::Save(Box::new(document)))
        .chain(deleted.into_iter().map(Effect::DeleteDocument))
        .collect()
}
