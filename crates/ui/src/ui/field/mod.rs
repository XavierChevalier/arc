//! Text fields: what the view says of them, what the user does to them.

mod keys;
mod pointer;
mod state;

pub(super) use state::FieldState;

use super::Ui;
use super::response::{Outcome, TextInputArea};
use super::scroll::Scroll;
use crate::element::{Content, ElementId, Field, FieldText, Highlight, TextContent};
use crate::field::Display;
use crate::geometry::Point;
use crate::scene::Rect;
use crate::text::{CaretMap, Paragraph, Request, TextEngine};
use crate::time::Wake;
use crate::tree::{Index, Node};
use std::sync::Arc;

/// A field with the text it displays, laid out in its current width.
pub(super) struct LaidOut {
    /// The element that holds the text.
    pub leaf: Index,
    pub display: Display,
    pub paragraph: Arc<Paragraph>,
    /// Where the text is, inside the leaf.
    pub area: Rect,
}

/// Whether an element is a name changed where it is shown.
pub(super) fn is_typed_in_place<M>(node: &Node<M>) -> bool {
    node.field.as_ref().is_some_and(|field| field.in_place)
}

impl<M: Clone + 'static> Ui<M> {
    /// Gives every field the text of the new view.
    pub(super) fn sync_fields(&mut self) {
        for node in &mut self.tree.nodes {
            let Some(field) = &mut node.field else {
                continue;
            };
            let known = self.memory.take::<FieldState>(node.id);
            let is_known = known.is_some();
            let mut state = known.unwrap_or_else(|| FieldState::new(&field.value));
            if field.kept.is_some() {
                state.editor.text().clone_into(&mut field.value);
            } else if !(field.in_place && is_known) {
                state.sync(&field.value);
            }
            self.memory.insert(node.id, state);
        }
    }

    /// The field that has the keyboard.
    pub(super) fn focused_field(&self) -> Option<(ElementId, &Field<M>)> {
        let id = self.focused_id()?;
        let node = self.tree.find(id).filter(|node| !node.flags.disabled)?;
        Some((id, node.field.as_deref()?))
    }

    /// A name edited in place keeps what was typed when the user goes elsewhere.
    pub(super) fn submit_in_place(&self, id: ElementId, out: &mut Outcome<M>) {
        let field = self.tree.find(id).and_then(|node| node.field.as_ref());
        let submit = field.filter(|field| field.in_place);
        let submit = submit.and_then(|field| field.submit.as_ref());
        let state = self.memory.get::<FieldState>(id);
        let message = submit.zip(state);
        out.messages
            .extend(message.map(|(submit, state)| submit(state.editor.text().to_owned())));
    }

    pub(super) fn is_in_place(&self, id: ElementId) -> bool {
        self.tree.find(id).is_some_and(is_typed_in_place)
    }

    pub(super) fn field_focused(&mut self, id: ElementId, gained: bool) {
        let Some(node) = self.tree.find(id) else {
            return;
        };
        let Some(field) = &node.field else {
            return;
        };
        let Some(state) = self.memory.get_mut::<FieldState>(id) else {
            return;
        };
        state.touch(self.now);
        state.fresh = gained;
        state.erased = false;
        if gained {
            if field.select_on_focus {
                state.editor.select_all();
            }
            return;
        }
        state.composed = None;
        state.reveal = false;
        state.grip = None;
        if !field.multiline
            && let Some(scroll) = self.memory.get_mut::<Scroll>(id)
        {
            // An address that nobody edits is read from its start.
            scroll.rewind(self.now);
        }
    }

    /// Prepares the texts to lay out. Returns when the caret blinks next.
    pub(super) fn show_fields(&mut self) -> Wake {
        let focused = self.interaction.focus.current;
        let mut wake = Wake::Idle;
        for index in 0..self.tree.nodes.len() {
            let node = &self.tree.nodes[index];
            let (Some(field), Some(state)) = (&node.field, self.memory.get::<FieldState>(node.id))
            else {
                continue;
            };
            let focused = focused == Some(node.id) && self.interaction.window_focused;
            let caret_moves = focused && field.is_editable() && !node.flags.disabled;
            let (lit, next) = state.blink(self.now);
            let lit = lit || self.reduced_motion;
            if caret_moves && !self.reduced_motion {
                wake = wake.or_sooner(next);
            }
            let text = field_text(field, state, focused, caret_moves && lit);
            let leaf = node.children.start;
            if let Some(state) = self.memory.get_mut::<FieldState>(self.tree.nodes[index].id) {
                state.fresh = false;
            }
            self.tree.nodes[leaf].content = Content::Field(text);
        }
        wake
    }

    fn lay_out_field(&self, id: ElementId, engine: &mut TextEngine) -> Option<LaidOut> {
        let index = *self.tree.index.get(&id)?;
        let node = &self.tree.nodes[index];
        let state = self.memory.get::<FieldState>(id)?;
        let focused = self.focused_id() == Some(id);
        let display = state.display(node.field.as_ref()?, focused);
        let leaf_index = node.children.start;
        let leaf = &self.tree.nodes[leaf_index];
        let padding = leaf.style.layout.padding;
        let layout = &leaf.measure.layout;
        let area = Rect::new(
            padding.left,
            padding.top,
            layout.size.width - padding.left - padding.right,
            layout.size.height - padding.top - padding.bottom,
        );
        let request = Request::new(&display.text, &leaf.style.text, &[]);
        let paragraph = engine.fit(&request, area.width + 1.0 / self.viewport.scale);
        Some(LaidOut {
            leaf: leaf_index,
            display,
            paragraph,
            area,
        })
    }

    /// Asks about the text of a field as it is laid out.
    pub(super) fn with_map<T>(
        &self,
        id: ElementId,
        ask: impl FnOnce(&LaidOut, CaretMap<'_>) -> T,
    ) -> Option<T> {
        let fonts = self.fonts.clone();
        let laid_out = self.lay_out_field(id, &mut fonts.lock())?;
        let align = self.tree.nodes[laid_out.leaf].style.text.align;
        Some(ask(&laid_out, laid_out.map(align)))
    }

    /// Where the caret is in the element that holds the text, if the field has the keyboard.
    pub(super) fn caret_area(&self, engine: &mut TextEngine) -> Option<(Index, Rect)> {
        let (id, _) = self.focused_field()?;
        let state = self.memory.get::<FieldState>(id)?;
        let laid_out = self.lay_out_field(id, engine)?;
        let align = self.tree.nodes[laid_out.leaf].style.text.align;
        let caret = laid_out
            .map(align)
            .caret(state.shown_caret(&laid_out.display));
        let area = laid_out.area;
        let caret = Rect::new(caret.x + area.x, caret.y + area.y, 1.0, caret.height);
        Some((laid_out.leaf, caret))
    }

    /// Whether the caret moved since it was last brought into view.
    pub(super) fn takes_caret_reveal(&mut self) -> bool {
        let id = self.focused_field().map(|(id, _)| id);
        let state = id.and_then(|id| self.memory.get_mut::<FieldState>(id));
        state.is_some_and(|state| std::mem::take(&mut state.reveal))
    }

    /// What input methods need to know once everything is in place.
    pub(super) fn text_input_area(&self, engine: &mut TextEngine) -> Option<TextInputArea> {
        let (_, field) = self
            .focused_field()
            .filter(|(_, field)| field.is_editable())?;
        let (leaf, caret) = self.caret_area(engine)?;
        let place = &self.tree.nodes[leaf].place;
        let caret = Rect {
            x: caret.x + place.rect.x,
            y: caret.y + place.rect.y,
            ..caret
        };
        Some(TextInputArea {
            caret: place.transform.apply_rect(caret),
            password: field.masked,
        })
    }

    /// The place of the text closest to a position of the window.
    fn place_in_field(&self, id: ElementId, position: Point) -> Option<usize> {
        let place = self.with_map(id, |laid_out, map| {
            let node: &Node<M> = &self.tree.nodes[laid_out.leaf];
            let local = node.place.transform.invert(position)?;
            let (rect, area) = (node.place.rect, laid_out.area);
            let local = Point::new(local.x - rect.x - area.x, local.y - rect.y - area.y);
            let state = self.memory.get::<FieldState>(id)?;
            Some(
                laid_out
                    .display
                    .to_value(state.editor.text(), map.place_at(local)),
            )
        });
        place.flatten()
    }

    /// Tells the application what the text has become.
    fn field_changed(&mut self, id: ElementId, out: &mut Outcome<M>) {
        let Some(state) = self.memory.get_mut::<FieldState>(id) else {
            return;
        };
        state.touch(self.now);
        let text = state.editor.text().to_owned();
        let field = self.tree.find(id).and_then(|node| node.field.as_ref());
        let change = field.and_then(|field| field.change.as_ref());
        out.send(change.map(|change| change(text)));
        out.redraw = true;
    }
}

impl LaidOut {
    fn map(&self, align: crate::style::TextAlign) -> CaretMap<'_> {
        CaretMap {
            paragraph: &self.paragraph,
            text: &self.display.text,
            width: self.area.width,
            align,
        }
    }
}

fn field_text<M>(field: &Field<M>, state: &FieldState, focused: bool, caret: bool) -> FieldText {
    let display = state.display(field, focused);
    let hint = Highlight {
        color: field.colors.hint,
        ..Highlight::default()
    };
    let place = |at| display.from_value(state.editor.text(), at);
    let shown_caret = caret.then(|| state.shown_caret(&display));
    let selection = match &state.composed {
        Some((_, Some((from, to)))) => {
            let start = display.composed.start;
            start + from.min(to)..start + (*to).min(display.composed.len())
        }
        Some((_, None)) => 0..0,
        None => {
            let range = state.editor.selection().range();
            place(range.start)..place(range.end)
        }
    };
    let (text, hinted) = if display.text.is_empty() {
        (field.placeholder.clone(), 0..field.placeholder.len())
    } else {
        let guess = display.guess..display.text.len();
        (display.text.into(), guess)
    };
    let highlights = if hinted.is_empty() {
        Vec::new()
    } else {
        vec![(hinted, hint)]
    };
    FieldText {
        content: TextContent {
            text,
            highlights,
            bold: Vec::new(),
            confidential: field.masked,
        },
        selection: if focused { selection } else { 0..0 },
        underline: display.composed,
        caret: shown_caret.filter(|_| state.composed.as_ref().is_none_or(|(_, at)| at.is_some())),
        colors: field.colors,
    }
}
