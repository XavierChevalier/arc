use crate::geometry::{Point, Rect};
use crate::ids::{BoardId, NoteId};
use crate::theme::Rgb;
use crate::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Unique within a board.
pub type ShapeId = u64;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShapeKind {
    Rectangle {
        fill: Option<Rgb>,
    },
    Ellipse {
        fill: Option<Rgb>,
    },
    /// Goes from the origin of the bounds to the opposite corner. The size is negative when it
    /// points left or up.
    Arrow,
    /// Points relative to the shape's origin.
    Pen {
        points: Vec<Point>,
    },
    Text {
        text: String,
        font_size: f32,
    },
    /// `asset` names an image kept next to the board.
    Image {
        asset: String,
        source_url: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub id: ShapeId,
    pub kind: ShapeKind,
    pub bounds: Rect,
    pub color: Rgb,
    pub stroke_width: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub id: BoardId,
    pub name: String,
    pub background: Rgb,
    /// Painted in order: the last shape is on top.
    pub shapes: Vec<Shape>,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: NoteId,
    pub title: String,
    /// Markdown.
    pub body: String,
    pub updated_at: Timestamp,
}

impl Shape {
    /// The bounds with a positive size, whichever way an arrow points.
    pub fn frame(&self) -> Rect {
        let (tail, head) = self.ends();
        Rect::spanning(tail, head)
    }

    /// The origin of the bounds and the opposite corner: the tail and the head of an arrow.
    pub fn ends(&self) -> (Point, Point) {
        (
            Point::new(self.bounds.x, self.bounds.y),
            Point::new(self.bounds.right(), self.bounds.bottom()),
        )
    }
}

impl Board {
    pub fn shape(&self, id: ShapeId) -> Option<&Shape> {
        self.shapes.iter().find(|shape| shape.id == id)
    }

    /// Everything that is painted, strokes included. `None` when the board is empty.
    pub fn content(&self) -> Option<Rect> {
        self.shapes
            .iter()
            .map(|shape| shape.frame().inset(-shape.stroke_width / 2.0))
            .reduce(|all, frame| all.union(&frame))
    }

    /// The frame around some shapes, which carries the resize handles.
    pub fn frame_of(&self, ids: &[ShapeId]) -> Option<Rect> {
        self.shapes
            .iter()
            .filter(|shape| ids.contains(&shape.id))
            .map(Shape::frame)
            .reduce(|all, frame| all.union(&frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::hit::samples::{board, shape};

    #[test]
    fn the_frame_of_an_arrow_does_not_depend_on_its_direction() {
        let arrow = shape(1, ShapeKind::Arrow, Rect::new(50.0, 40.0, -30.0, 10.0));
        assert_eq!(arrow.frame(), Rect::new(20.0, 40.0, 30.0, 10.0));
    }

    #[test]
    fn the_content_of_a_board_includes_the_strokes() {
        let rectangle = ShapeKind::Rectangle { fill: None };
        let board = board(vec![
            shape(1, rectangle.clone(), Rect::new(0.0, 0.0, 10.0, 10.0)),
            shape(2, rectangle, Rect::new(20.0, 5.0, 10.0, 10.0)),
        ]);
        assert_eq!(board.content(), Some(Rect::new(-1.0, -1.0, 32.0, 17.0)));
        assert_eq!(board.frame_of(&[2]), Some(Rect::new(20.0, 5.0, 10.0, 10.0)));
        assert_eq!(board.frame_of(&[]), None);
    }
}
