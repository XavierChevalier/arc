//! What the pointer does best, done with the keyboard: shapes are chosen one after the other,
//! placed in the middle of the view, and stretched.

use super::Tool;
use super::session::BoardSession;
use solstice_domain::canvas::{Edit, Shape, ShapeKind};
use solstice_domain::geometry::{Point, Rect, Size};
use solstice_domain::time::Timestamp;

/// Around a shape brought in sight, in pixels.
const AIR: f32 = 24.0;
/// Between two shapes placed one after the other without moving the view, on the board.
const BESIDE: f32 = 24.0;
/// A shape is never smaller than this, on the board.
const LEAST: f32 = 4.0;

impl BoardSession {
    /// Chooses the shape above the one chosen, or below it, around the board.
    pub(super) fn select_next(&mut self, backwards: bool, view: Size, now: Timestamp) {
        self.interrupt();
        self.stop_writing(now);
        self.tool = Tool::Select;
        let shapes = &self.board().shapes;
        let count = shapes.len();
        let chosen = |shape: &Shape| self.selection.contains(&shape.id);
        let next = if backwards {
            let first = shapes.iter().position(chosen).unwrap_or(count);
            first.checked_sub(1).or_else(|| count.checked_sub(1))
        } else {
            let last = shapes.iter().rposition(chosen);
            last.map_or(0, |last| last + 1).checked_rem(count)
        };
        if let Some(shape) = next.and_then(|next| shapes.get(next)) {
            let (id, frame) = (shape.id, shape.frame());
            self.selection = [id].into();
            self.bring_in_sight(frame, view);
        }
    }

    fn bring_in_sight(&mut self, frame: Rect, view: Size) {
        let place = self.viewport.rect_to_screen(frame);
        // The start of what is larger than the view shows first.
        let back = |start: f32, end: f32, room: f32| (room - AIR - end).min(0.0).max(AIR - start);
        let by = Point::new(
            back(place.x, place.right(), view.width),
            back(place.y, place.bottom(), view.height),
        );
        self.viewport = self.viewport.panned(by);
    }

    /// Uses the tool in the middle of the view, as a click there would. An arrow points right.
    pub(super) fn place(&mut self, view: Size, now: Timestamp) {
        if self.gesture.is_some() || self.writing.is_some() {
            return;
        }
        let middle = Point::new(view.width / 2.0, view.height / 2.0);
        let mut at = self.viewport.to_board(middle);
        let mut centers: Vec<Point> = self.board().shapes.iter().map(center).collect();
        while let Some(under) = centers.iter().position(|center| center.distance(at) < 1.0) {
            centers.swap_remove(under);
            at = at.offset(Point::new(BESIDE, BESIDE));
        }
        match self.tool {
            Tool::Rectangle | Tool::Ellipse => self.finish_shape(at, at, now),
            Tool::Arrow => {
                let half = Point::new(80.0, 0.0);
                self.finish_shape(at.offset(Point::new(-half.x, 0.0)), at.offset(half), now);
            }
            Tool::Text => self.write_at(at),
            // A stroke is a movement of the hand.
            Tool::Select | Tool::Hand | Tool::Pen => {}
        }
    }

    /// Pulls the bottom right corner of what is chosen, or the head of an arrow.
    pub(super) fn stretch(&mut self, by: Point, now: Timestamp) {
        let ids = self.selected_ids();
        let only = self.selected_shapes().next().filter(|_| ids.len() == 1);
        if let Some(arrow) = only.filter(|shape| matches!(shape.kind, ShapeKind::Arrow)) {
            let (tail, head) = arrow.ends();
            let (id, head) = (arrow.id, head.offset(by));
            self.apply(Edit::Aim { id, tail, head }, now);
            return;
        }
        let Some(from) = self.board().frame_of(&ids) else {
            return;
        };
        // The lines of a text decide of its height.
        let is_text = only.is_some_and(|shape| matches!(shape.kind, ShapeKind::Text { .. }));
        let height = if is_text { 0.0 } else { by.y };
        let to = Rect::new(
            from.x,
            from.y,
            (from.width + by.x).max(LEAST),
            (from.height + height).max(LEAST),
        );
        self.in_one_step(|session| {
            session.apply(Edit::Resize { ids, from, to }, now);
            session.fit_texts(&[], now);
        });
    }
}

fn center(shape: &Shape) -> Point {
    shape.frame().center()
}
