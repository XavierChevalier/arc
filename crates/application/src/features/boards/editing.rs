//! What is done to a board without the pointer: tools, styles, order, history, zoom.

use super::session::BoardSession;
use super::{CanvasCommand, Tool};
use solstice_domain::canvas::{Edit, ShapeId, Style, Viewport};
use solstice_domain::geometry::{Point, Size};
use solstice_domain::time::Timestamp;
use std::collections::BTreeSet;

/// Where a copy lands, away from the original.
const BESIDE: Point = Point::new(16.0, 16.0);

impl BoardSession {
    /// `view` is the size of the canvas on screen.
    pub(super) fn handle(&mut self, command: CanvasCommand, view: Size, now: Timestamp) {
        match command {
            CanvasCommand::Pointer(pointer) => self.point(pointer, now),
            CanvasCommand::Pan(by) => self.viewport = self.viewport.panned(by),
            CanvasCommand::Zoom { around, factor } => {
                self.viewport = self.viewport.zoomed(around, factor);
            }
            CanvasCommand::ShowAll => self.show_all(view),
            CanvasCommand::SetTool(tool) => self.set_tool(tool, now),
            CanvasCommand::SetStyle(style) => self.set_style(style, now),
            CanvasCommand::SelectAll => {
                self.set_tool(Tool::Select, now);
                self.selection = self.board().shapes.iter().map(|shape| shape.id).collect();
            }
            CanvasCommand::Escape => self.escape(now),
            CanvasCommand::EditText(shape) => self.write_in(shape, now),
            CanvasCommand::SetText(text) => self.set_text(text, now),
            CanvasCommand::StopEditing => self.stop_writing(now),
            CanvasCommand::Undo => self.travel(now, |session| session.editor.undo(now)),
            CanvasCommand::Redo => self.travel(now, |session| session.editor.redo(now)),
            CanvasCommand::Apply(edit) => {
                self.apply(edit, now);
                self.forget_missing();
                self.suit_paper();
            }
            CanvasCommand::DeleteSelection
            | CanvasCommand::DuplicateSelection
            | CanvasCommand::Reorder(_)
            | CanvasCommand::Nudge(_)
            | CanvasCommand::Stretch(_) => self.change_selection(&command, now),
            CanvasCommand::SelectNext { backwards } => self.select_next(backwards, view, now),
            CanvasCommand::Place => self.place(view, now),
            // They need the outside world.
            CanvasCommand::InsertImage | CanvasCommand::DropFiles { .. } | CanvasCommand::Paste => {
            }
        }
    }

    /// Nothing happens to a selection while the pointer holds it, or while its text is typed.
    fn change_selection(&mut self, command: &CanvasCommand, now: Timestamp) {
        if self.selection.is_empty() || self.gesture.is_some() || self.writing.is_some() {
            return;
        }
        let ids = self.selected_ids();
        match command {
            CanvasCommand::DeleteSelection => {
                self.apply(Edit::Delete(ids), now);
                self.selection.clear();
            }
            CanvasCommand::DuplicateSelection => {
                let copies = self.apply(Edit::Duplicate { ids, by: BESIDE }, now);
                self.selection = copies.into_iter().collect();
            }
            CanvasCommand::Reorder(to) => {
                self.apply(Edit::Reorder { ids, to: *to }, now);
            }
            CanvasCommand::Nudge(by) => {
                self.apply(Edit::Move { ids, by: *by }, now);
            }
            CanvasCommand::Stretch(by) => self.stretch(*by, now),
            _ => {}
        }
    }

    fn set_tool(&mut self, tool: Tool, now: Timestamp) {
        self.interrupt();
        self.stop_writing(now);
        if tool != Tool::Select {
            // The style panel is about the next shape from now on.
            self.selection.clear();
        }
        self.tool = tool;
    }

    fn set_style(&mut self, style: Style, now: Timestamp) {
        match style {
            Style::Color(color) => self.pen.color = color,
            Style::Fill(fill) => self.pen.fill = fill,
            Style::StrokeWidth(width) => self.pen.stroke_width = width,
            Style::FontSize(size) => self.pen.font_size = size,
        }
        if self.selection.is_empty() {
            return;
        }
        let ids = self.selected_ids();
        self.in_one_step(|session| {
            let loose = session.loose_texts();
            session.apply(Edit::Restyle { ids, style }, now);
            session.fit_texts(&loose, now);
        });
    }

    /// One thing at a time: the gesture, the text, the tool, then the selection.
    fn escape(&mut self, now: Timestamp) {
        if self.gesture.is_some() {
            self.interrupt();
        } else if self.writing.is_some() {
            self.stop_writing(now);
        } else if self.tool != Tool::Select {
            self.tool = Tool::Select;
        } else {
            self.selection.clear();
        }
    }

    /// Goes back or forward in the history, and shows what changed by selecting it.
    fn travel(&mut self, now: Timestamp, step: impl FnOnce(&mut Self) -> Option<Vec<ShapeId>>) {
        self.interrupt();
        self.stop_writing(now);
        if let Some(changed) = step(self) {
            self.changed();
            self.suit_paper();
            self.selection = if self.tool == Tool::Select {
                changed.into_iter().collect()
            } else {
                BTreeSet::new()
            };
        }
    }

    pub(super) fn show_all(&mut self, view: Size) {
        self.viewport = self
            .board()
            .content()
            .map_or_else(Viewport::default, |content| {
                Viewport::showing(content, view)
            });
    }

    fn forget_missing(&mut self) {
        let present: BTreeSet<ShapeId> = self.board().shapes.iter().map(|s| s.id).collect();
        self.selection.retain(|id| present.contains(id));
    }
}
