//! Typing on a board.

use super::Tool;
use super::lettering;
use super::session::{BoardSession, Writing, is_loose};
use solstice_domain::canvas::{Edit, Shape, ShapeId, ShapeKind};
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::time::Timestamp;

impl BoardSession {
    /// Starts a new text whose first line is centred on a point.
    pub(super) fn write_at(&mut self, at: Point) {
        let half_line = self.pen.font_size * lettering::LINE_HEIGHT / 2.0;
        self.start(Writing::New {
            at: Point::new(at.x, at.y - half_line),
        });
        self.selection.clear();
    }

    /// Edits the text of a shape, if it has one.
    pub(super) fn write_in(&mut self, id: ShapeId, now: Timestamp) {
        let shape = self.board().shape(id);
        if shape.is_some_and(|shape| matches!(shape.kind, ShapeKind::Text { .. })) {
            self.stop_writing(now);
            self.start(Writing::Shape(id));
            self.selection = [id].into();
        }
    }

    fn start(&mut self, writing: Writing) {
        self.interrupt();
        self.tool = Tool::Select;
        // All that is typed at once is taken back at once.
        self.editor.begin_group();
        self.writing = Some(writing);
    }

    pub(super) fn set_text(&mut self, text: String, now: Timestamp) {
        match self.writing {
            Some(Writing::New { at }) if !text.is_empty() => {
                let shape = self.new_text(at, text);
                let added = self.apply(Edit::Add(vec![shape]), now);
                self.writing = added.first().copied().map(Writing::Shape);
                self.selection = added.into_iter().collect();
            }
            Some(Writing::Shape(id)) => {
                let loose = self.board().shape(id).is_some_and(is_loose);
                self.apply(Edit::Write { id, text }, now);
                self.fit_texts(loose.then_some(id).as_slice(), now);
            }
            _ => {}
        }
    }

    fn new_text(&self, at: Point, text: String) -> Shape {
        let font_size = self.pen.font_size;
        let size = lettering::room(&text, font_size, None);
        Shape {
            id: 0,
            kind: ShapeKind::Text { text, font_size },
            bounds: Rect::new(at.x, at.y, size.width, size.height),
            color: self.pen.color,
            stroke_width: 0.0,
        }
    }

    /// A text left blank goes away.
    pub(super) fn stop_writing(&mut self, now: Timestamp) {
        let Some(writing) = self.writing else {
            return;
        };
        if let Writing::Shape(id) = writing
            && self.written().is_none_or(|text| text.trim().is_empty())
        {
            self.apply(Edit::Delete(vec![id]), now);
            self.selection.remove(&id);
        }
        self.writing = None;
        self.editor.end_group();
    }
}
