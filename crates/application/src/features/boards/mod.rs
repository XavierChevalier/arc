//! Boards: a free canvas for shapes, text and pictures of pages. The gestures of the pointer are
//! interpreted here so that they can be tested without a window.

use crate::core::Context;
use crate::reply::Reply;
use solstice_domain::canvas::{
    Board, BoardEditor, Edit, Guide, Handle, Order, ShapeId, Style, Viewport,
};
use solstice_domain::geometry::{Point, Rect, Size};
use solstice_domain::ids::BoardId;
use solstice_domain::theme::{Rgb, brand};
use solstice_domain::time::Timestamp;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
pub enum BoardCommand {
    Create,
    /// In the tab that already shows it, or a new one.
    Open(BoardId),
    Rename {
        board: BoardId,
        name: String,
    },
    Duplicate(BoardId),
    /// Asks for confirmation.
    Delete(BoardId),
    /// Everything below is about a board on screen.
    On(BoardId, CanvasCommand),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CanvasCommand {
    SetTool(Tool),
    /// Applies to the selection, and to the next shapes.
    SetStyle(Style),
    Pointer(BoardPointer),
    /// Moves the view by this many pixels.
    Pan(Point),
    /// `around` stays under the pointer.
    Zoom {
        around: Point,
        factor: f32,
    },
    /// Shows the whole content.
    ShowAll,
    /// The size of the canvas on screen.
    Resized(Size),
    SelectAll,
    DeleteSelection,
    DuplicateSelection,
    Reorder(Order),
    /// Moves the selection with the arrow keys.
    Nudge(Point),
    EditText(ShapeId),
    SetText(String),
    StopEditing,
    Undo,
    Redo,
    /// Asks for an image file.
    InsertImage,
    Apply(Edit),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tool {
    #[default]
    Select,
    Hand,
    Pen,
    Rectangle,
    Ellipse,
    Arrow,
    Text,
}

/// In canvas pixels, from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoardPointer {
    pub phase: PointerPhase,
    pub position: Point,
    /// Shift: adds to the selection, keeps proportions.
    pub constrain: bool,
    pub double_click: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
    Cancel,
}

/// How the next shape will look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pen {
    pub color: Rgb,
    pub fill: Option<Rgb>,
    pub stroke_width: f32,
    pub font_size: f32,
}

impl Default for Pen {
    fn default() -> Self {
        Self {
            color: brand::INK,
            fill: None,
            stroke_width: 3.0,
            font_size: 18.0,
        }
    }
}

/// A board and what the user is doing with it.
#[derive(Clone, Debug)]
pub struct BoardSession {
    pub(crate) editor: BoardEditor,
    pub tool: Tool,
    pub pen: Pen,
    pub viewport: Viewport,
    pub size: Size,
    pub selection: BTreeSet<ShapeId>,
    /// The text shape being typed in.
    pub editing: Option<ShapeId>,
    pub gesture: Option<Gesture>,
}

/// What the held pointer does. Positions are on the board.
#[derive(Clone, Debug, PartialEq)]
pub enum Gesture {
    Panning {
        last: Point,
    },
    Selecting {
        from: Point,
        area: Rect,
    },
    Moving {
        last: Point,
        guides: Vec<Guide>,
    },
    Resizing {
        handle: Handle,
        from: Rect,
        guides: Vec<Guide>,
    },
    Drawing {
        points: Vec<Point>,
    },
    Shaping {
        from: Point,
        to: Point,
    },
}

impl BoardSession {
    pub fn new(board: Board) -> Self {
        Self {
            editor: BoardEditor::new(board),
            tool: Tool::default(),
            pen: Pen::default(),
            viewport: Viewport::default(),
            size: Size::default(),
            selection: BTreeSet::new(),
            editing: None,
            gesture: None,
        }
    }

    pub fn board(&self) -> &Board {
        self.editor.board()
    }

    pub fn can_undo(&self) -> bool {
        self.editor.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.editor.can_redo()
    }

    pub fn updated_at(&self) -> Timestamp {
        self.board().updated_at
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: BoardCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, board: BoardId, reply: Reply) {
    let _ = (ctx, board, reply);
}
