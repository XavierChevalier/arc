//! What an assistive technology can do in place of the pointer and the keyboard.

use super::runs::runs;
use crate::element::ElementId;
use crate::geometry::Point;
use crate::semantics::is_expanded;
use crate::tree::Node;
use crate::ui::Ui;
use crate::ui::keyboard::middle;
use crate::ui::press::react;
use crate::ui::response::{Outcome, Response};
use crate::ui::scroll::Reveal;
use accesskit::{Action, ActionData, ActionRequest, TextPosition, TextSelection};

impl<M: Clone + 'static> Ui<M> {
    /// Does what an assistive technology asks for.
    pub fn accessibility_action(&mut self, request: &ActionRequest) -> Response<M> {
        let id = ElementId(request.target_node.0);
        self.respond(|ui, out| ui.assist(id, request, out))
    }

    fn assist(&mut self, id: ElementId, request: &ActionRequest, out: &mut Outcome<M>) {
        let page = |x, y| Point::new(x, y);
        match (request.action, &request.data) {
            (Action::Click, _) => self.activate(id, out),
            (Action::Focus, _) => {
                if self.tree.find(id).is_some_and(Node::can_focus) {
                    self.show_focus(out);
                    self.set_focus(Some(id), out);
                }
            }
            (Action::Blur, _) => self.set_focus(None, out),
            (Action::ShowContextMenu, _) => self.assist_menu(id, out),
            (Action::Expand, _) => self.unfold(id, true, out),
            (Action::Collapse, _) => self.unfold(id, false, out),
            (Action::Increment, _) => self.nudge(id, 1.0, out),
            (Action::Decrement, _) => self.nudge(id, -1.0, out),
            (Action::SetValue, Some(ActionData::NumericValue(value))) => {
                #[expect(clippy::cast_possible_truncation, reason = "rounded to a step anyway")]
                self.assign(id, *value as f32, out);
            }
            (Action::SetValue, Some(ActionData::Value(text))) => self.write(id, text, true, out),
            (Action::ReplaceSelectedText, Some(ActionData::Value(text))) => {
                self.write(id, text, false, out);
            }
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(selection))) => {
                self.select_runs(id, selection, out);
            }
            (Action::ScrollIntoView, _) => {
                self.reveals.push(Reveal::Id(id));
                out.redraw = true;
            }
            (Action::ScrollUp, _) => out.redraw |= self.scroll_page(id, page(0.0, -1.0)),
            (Action::ScrollDown, _) => out.redraw |= self.scroll_page(id, page(0.0, 1.0)),
            (Action::ScrollLeft, _) => out.redraw |= self.scroll_page(id, page(-1.0, 0.0)),
            (Action::ScrollRight, _) => out.redraw |= self.scroll_page(id, page(1.0, 0.0)),
            _ => {}
        }
    }

    fn assist_menu(&mut self, id: ElementId, out: &mut Outcome<M>) {
        let Some(node) = self.tree.find(id).filter(|node| !node.flags.disabled) else {
            return;
        };
        let click = self.click_at(node, middle(node));
        let message = react(node, |handlers| handlers.secondary_click.as_ref(), click);
        if message.is_some() {
            out.send(message);
        } else {
            self.open_context_menu(id, out);
        }
    }

    /// Activates something that opens and closes, unless it already is as wanted.
    fn unfold(&mut self, id: ElementId, open: bool, out: &mut Outcome<M>) {
        let is_open = self.tree.find(id).and_then(is_expanded);
        if is_open.is_some_and(|is_open| is_open != open) {
            self.activate(id, out);
        }
    }

    /// Selects text named by the lines given in the accessibility tree.
    fn select_runs(&mut self, id: ElementId, selection: &TextSelection, out: &mut Outcome<M>) {
        let places = self.with_map(id, |laid_out, _| {
            let runs = runs(id, laid_out);
            let place = |position: &TextPosition| {
                let run = runs.iter().find(|run| run.id == position.node)?;
                Some(run.place_of(position.character_index))
            };
            Some((place(&selection.anchor)?, place(&selection.focus)?))
        });
        if let Some((anchor, caret)) = places.flatten() {
            self.select_shown(id, anchor, caret, out);
        }
    }
}
