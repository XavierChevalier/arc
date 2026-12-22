//! Gathering what was typed in the fields of a form.

use super::Ui;
use super::field::FieldState;
use crate::element::{ElementId, Entries};

impl<M: Clone + 'static> Ui<M> {
    /// The message of the form around an element, with the texts of its fields.
    pub(super) fn form_message(&self, from: ElementId) -> Option<M> {
        let form = self
            .tree
            .path_of(from)
            .find_map(|node| Some((node.id, node.handlers.as_ref()?.send.clone()?)));
        let (form, make) = form?;
        let mut inside = Vec::new();
        self.tree
            .walk(*self.tree.index.get(&form)?, |_| true, &mut inside);
        let mut entries = Entries::default();
        for index in inside {
            let node = &self.tree.nodes[index];
            let name = node.field.as_ref().and_then(|field| field.kept);
            let state = self.memory.get::<FieldState>(node.id);
            if let (Some(name), Some(state)) = (name, state) {
                entries.add(name, state.editor.text().to_owned());
            }
        }
        Some(make(&entries))
    }

    /// The message of the form around an element that [sends](crate::Element::sends) it.
    pub(super) fn sent_by(&self, id: ElementId) -> Option<M> {
        let handlers = self.tree.find(id)?.handlers.as_ref()?;
        handlers.sends.then(|| self.form_message(id)).flatten()
    }
}
