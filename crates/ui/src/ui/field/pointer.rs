use super::FieldState;
use crate::element::ElementId;
use crate::geometry::Point;
use crate::ui::Ui;
use crate::ui::response::Outcome;

impl<M: Clone + 'static> Ui<M> {
    /// Puts the caret under the pointer, or selects the word or the paragraph there.
    pub(in crate::ui) fn press_field(
        &mut self,
        id: ElementId,
        position: Point,
        clicks: u8,
        out: &mut Outcome<M>,
    ) {
        let extend = self.interaction.modifiers.shift;
        let field = self.tree.find(id).and_then(|node| node.field.as_ref());
        let select_all = field.is_some_and(|field| field.select_on_focus);
        let Some(place) = self.place_in_field(id, position) else {
            return;
        };
        if let Some(state) = self.memory.get_mut::<FieldState>(id) {
            let select_all = select_all && state.fresh;
            state.fresh = false;
            state.grab(place, clicks, extend, select_all);
            state.touch(self.now);
            out.redraw = true;
        }
    }

    /// Selects up to the pointer. Returns whether a field is being pressed.
    pub(in crate::ui) fn drag_field(&mut self, position: Point, out: &mut Outcome<M>) -> bool {
        let Some(press) = self.interaction.press else {
            return false;
        };
        let state = self.memory.get::<FieldState>(press.id);
        if state.is_none_or(|state| state.grip.is_none()) {
            return false;
        }
        let place = self.place_in_field(press.id, position);
        if let (Some(place), Some(state)) = (place, self.memory.get_mut::<FieldState>(press.id)) {
            let before = state.editor.selection();
            state.stretch(place);
            if state.editor.selection() != before {
                state.touch(self.now);
                out.redraw = true;
            }
            out.consumed = true;
        }
        true
    }

    pub(in crate::ui) fn release_field(&mut self, id: ElementId, out: &mut Outcome<M>) {
        if let Some(state) = self.memory.get_mut::<FieldState>(id) {
            state.release();
            out.redraw = true;
        }
    }
}
