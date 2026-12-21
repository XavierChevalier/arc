//! Boards (free-form canvases) and notes.

use crate::geometry::{Point, Rect};
use crate::ids::{BoardId, NoteId};
use crate::theme::Rgb;
use crate::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShapeKind {
    Rectangle {
        fill: Option<Rgb>,
    },
    Ellipse {
        fill: Option<Rgb>,
    },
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
    pub id: u64,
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
