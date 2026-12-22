use super::FieldState;
use crate::element::ElementId;
use crate::field::{Command, Destination, command};
use crate::input::{Key, KeyInput, Modifiers};
use crate::ui::Ui;
use crate::ui::response::{ClipboardRequest, Outcome};

impl<M: Clone + 'static> Ui<M> {
    /// Gives a key to the field that has the focus. Returns whether it made use of it.
    pub(in crate::ui) fn field_key(&mut self, input: &KeyInput, out: &mut Outcome<M>) -> bool {
        let Some((id, field)) = self.focused_field() else {
            return false;
        };
        let (editable, multiline) = (field.is_editable(), field.multiline);
        let Some(state) = self.memory.get::<FieldState>(id) else {
            return false;
        };
        if state.composed.is_some() {
            // The input method is in charge until it is done.
            return true;
        }
        let guess = state.guess(field, true).to_owned();
        if !guess.is_empty() && accepts_guess(input) {
            self.edit(id, out, |state| state.editor.insert(&guess));
            return true;
        }
        let Some(command) = command(input, self.platform) else {
            return false;
        };
        match command {
            Command::Move {
                to: Destination::Row(_) | Destination::Page(_),
                ..
            } if !multiline => false,
            Command::Move { to, extend } => {
                self.move_caret(id, to, extend, out);
                true
            }
            Command::Enter { insist } => self.field_enter(id, insist, out),
            Command::SelectAll => {
                self.with_field(id, out, |state| state.editor.select_all());
                true
            }
            Command::Copy => self.copy_selection(id, out),
            Command::Insert(text) if editable => {
                self.edit(id, out, |state| state.editor.insert(&text));
                true
            }
            Command::Erase(to) if editable => {
                self.erase(id, to, out);
                true
            }
            Command::Cut if editable => {
                if self.copy_selection(id, out) {
                    self.edit(id, out, |state| state.editor.insert(""));
                }
                true
            }
            Command::Paste if editable => {
                out.clipboard.push(ClipboardRequest::Read);
                true
            }
            Command::Undo if editable => {
                self.edit(id, out, |state| state.editor.undo());
                true
            }
            Command::Redo if editable => {
                self.edit(id, out, |state| state.editor.redo());
                true
            }
            _ => false,
        }
    }

    fn with_field(
        &mut self,
        id: ElementId,
        out: &mut Outcome<M>,
        act: impl FnOnce(&mut FieldState),
    ) {
        if let Some(state) = self.memory.get_mut::<FieldState>(id) {
            act(state);
            state.touch(self.now);
        }
        out.consumed = true;
        out.redraw = true;
    }

    /// Changes the text, and tells the application if it is different.
    fn edit(
        &mut self,
        id: ElementId,
        out: &mut Outcome<M>,
        change: impl FnOnce(&mut FieldState) -> bool,
    ) {
        let mut changed = false;
        self.with_field(id, out, |state| {
            state.erased = false;
            changed = change(state);
        });
        if changed {
            self.field_changed(id, out);
        }
    }

    fn erase(&mut self, id: ElementId, to: Destination, out: &mut Outcome<M>) {
        let Some(to) = self.destination(id, to) else {
            return;
        };
        self.edit(id, out, |state| {
            state.erased = true;
            state.editor.erase_to(to)
        });
    }

    fn move_caret(&mut self, id: ElementId, to: Destination, extend: bool, out: &mut Outcome<M>) {
        let Some(state) = self.memory.get::<FieldState>(id) else {
            return;
        };
        let selection = state.editor.selection();
        let sideways = matches!(to, Destination::Left | Destination::Right);
        let vertical = matches!(to, Destination::Row(_) | Destination::Page(_));
        let column = vertical
            .then(|| state.column.or_else(|| self.caret_column(id)))
            .flatten();
        let Some(place) = self.destination(id, to) else {
            return;
        };
        self.with_field(id, out, |state| {
            let place = if sideways && !extend && !selection.is_empty() {
                // The first step out of a selection stops at its edge.
                let range = selection.range();
                if place < selection.caret {
                    range.start
                } else {
                    range.end
                }
            } else {
                place
            };
            state.editor.move_to(place, extend);
        });
        if let Some(state) = self.memory.get_mut::<FieldState>(id) {
            state.column = column;
        }
    }

    fn caret_column(&self, id: ElementId) -> Option<f32> {
        let state = self.memory.get::<FieldState>(id)?;
        self.with_map(id, |laid_out, map| {
            map.caret(state.shown_caret(&laid_out.display)).x
        })
    }

    /// Where a movement leads, from the caret.
    fn destination(&self, id: ElementId, to: Destination) -> Option<usize> {
        let masked = self.tree.find(id)?.field.as_ref()?.masked;
        let port = self
            .memory
            .get::<crate::ui::scroll::Scroll>(id)
            .map(|scroll| scroll.port);
        let state = self.memory.get::<FieldState>(id)?;
        let editor = &state.editor;
        self.with_map(id, |laid_out, map| {
            let display = &laid_out.display;
            let at = state.shown_caret(display);
            let value = |place| display.to_value(editor.text(), place);
            let column = || state.column.unwrap_or_else(|| map.caret(at).x);
            let rows = |down: bool, count: usize| {
                let line = map.line_of(at);
                let last = map.paragraph.lines.len().saturating_sub(1);
                match (
                    down,
                    if down {
                        line + count
                    } else {
                        line.wrapping_sub(count)
                    },
                ) {
                    // Beyond the first or the last line, its end.
                    (false, line) if line > last => 0,
                    (true, line) if line > last => editor.text().len(),
                    (_, line) => value(map.place_on_line(line, column())),
                }
            };
            match to {
                Destination::Left | Destination::Right => {
                    let forward = (to == Destination::Right) != map.is_right_to_left(at);
                    editor.destination(crate::field::Step::Grapheme, forward)
                }
                // Stopping at the words of a password would tell where they are.
                Destination::Step(crate::field::Step::Word, forward) if masked => {
                    editor.destination(crate::field::Step::Document, forward)
                }
                Destination::Step(step, forward) => editor.destination(step, forward),
                Destination::Line(forward) => value(map.line_edge(at, forward)),
                Destination::Row(down) => rows(down, 1),
                Destination::Page(down) => {
                    let height = map.caret(at).height.max(1.0);
                    let visible = port.map_or(1.0, |port| port.height / height);
                    rows(down, (visible as usize).saturating_sub(1).max(1))
                }
            }
        })
    }

    fn field_enter(&mut self, id: ElementId, insist: bool, out: &mut Outcome<M>) -> bool {
        let Some(field) = self.tree.find(id).and_then(|node| node.field.as_ref()) else {
            return false;
        };
        if field.multiline && !insist {
            let editable = field.is_editable();
            if editable {
                self.edit(id, out, |state| state.editor.insert("\n"));
            }
            return editable;
        }
        let state = self.memory.get::<FieldState>(id);
        let submit = field.submit.as_ref().zip(state);
        let message = submit.map(|(submit, state)| submit(state.editor.text().to_owned()));
        let message = message.or_else(|| field.kept.and_then(|_| self.form_message(id)));
        let sent = message.is_some();
        out.send(message);
        sent
    }

    /// Returns whether there was something to copy.
    fn copy_selection(&self, id: ElementId, out: &mut Outcome<M>) -> bool {
        let field = self.tree.find(id).and_then(|node| node.field.as_ref());
        let state = self.memory.get::<FieldState>(id);
        let Some((field, state)) = field.zip(state) else {
            return false;
        };
        let selected = state.editor.selected();
        let allowed = !field.masked && !selected.is_empty();
        if allowed {
            out.clipboard
                .push(ClipboardRequest::Write(selected.to_owned()));
        }
        out.consumed |= allowed;
        allowed
    }

    pub(in crate::ui) fn paste(&mut self, text: &str, out: &mut Outcome<M>) {
        let Some((id, field)) = self
            .focused_field()
            .filter(|(_, field)| field.is_editable())
        else {
            return;
        };
        let lines = text.replace("\r\n", "\n").replace('\r', "\n");
        let text = if field.multiline {
            lines
        } else {
            lines.trim_matches('\n').replace('\n', " ")
        };
        self.edit(id, out, |state| state.editor.insert(&text));
    }

    /// Writes for an assistive technology, over the selection or over everything.
    pub(in crate::ui) fn write(
        &mut self,
        id: ElementId,
        text: &str,
        all: bool,
        out: &mut Outcome<M>,
    ) {
        let node = self.tree.find(id).filter(|node| !node.flags.disabled);
        let field = node.and_then(|node| node.field.as_ref());
        let Some(field) = field.filter(|field| field.is_editable()) else {
            return;
        };
        let text = if field.multiline {
            text.to_owned()
        } else {
            text.replace('\n', " ")
        };
        self.edit(id, out, |state| {
            if all {
                state.editor.select_all();
            }
            state.editor.insert(&text)
        });
    }

    /// Selects between two places of the displayed text.
    pub(in crate::ui) fn select_shown(
        &mut self,
        id: ElementId,
        anchor: usize,
        caret: usize,
        out: &mut Outcome<M>,
    ) {
        let places = self.with_map(id, |laid_out, _| {
            let editor = &self.memory.get::<FieldState>(id)?.editor;
            let place = |at| laid_out.display.to_value(editor.text(), at);
            Some((place(anchor), place(caret)))
        });
        if let Some((anchor, caret)) = places.flatten() {
            self.with_field(id, out, |state| state.editor.select(anchor, caret));
        }
    }

    /// Shows the text being composed, over the selection.
    pub(in crate::ui) fn compose(
        &mut self,
        text: String,
        cursor: Option<(usize, usize)>,
        out: &mut Outcome<M>,
    ) -> bool {
        let Some((id, _)) = self
            .focused_field()
            .filter(|(_, field)| field.is_editable())
        else {
            return false;
        };
        let composed = (!text.is_empty()).then_some((text, cursor));
        if composed.is_some() {
            self.edit(id, out, |state| state.editor.insert(""));
        }
        self.with_field(id, out, |state| state.composed = composed);
        true
    }

    pub(in crate::ui) fn commit(&mut self, text: &str, out: &mut Outcome<M>) -> bool {
        let Some((id, _)) = self
            .focused_field()
            .filter(|(_, field)| field.is_editable())
        else {
            return false;
        };
        self.edit(id, out, |state| {
            state.composed = None;
            state.editor.insert(text)
        });
        true
    }
}

/// Keys that would do nothing else at the end of the text, and Tab.
fn accepts_guess(input: &KeyInput) -> bool {
    input.modifiers == Modifiers::NONE && matches!(input.key, Key::ArrowRight | Key::End | Key::Tab)
}
