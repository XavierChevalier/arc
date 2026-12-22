//! Boards: a free canvas for shapes, text and pictures of pages. The gestures of the pointer are
//! interpreted here so that they can be tested without a window.

mod editing;
mod gestures;
mod images;
mod keyboard;
pub mod lettering;
mod session;
mod shelf;
pub(crate) use shelf::shown_name;
mod writing;

pub(crate) use images::{ImageOrigin, add_picture, clean_images, on_reply};
pub use session::{ArrowEnd, BoardSession, Gesture, Grips, Pen, Writing};

use crate::core::Context;
use crate::internal_page::InternalPage;
use crate::state::{State, Window};
use solstice_domain::canvas::{Order, ShapeId, Style};
use solstice_domain::geometry::{Point, Rect, Size};
use solstice_domain::ids::BoardId;
use solstice_domain::theme::Rgb;
use std::path::PathBuf;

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
    /// Asks for confirmation, unless there is nothing to lose.
    Delete(BoardId),
    /// Deletes without asking.
    Erase(BoardId),
    /// Everything below is about a board on screen.
    On(BoardId, CanvasCommand),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CanvasCommand {
    SetTool(Tool),
    /// Applies to the selection, and to the next shapes.
    SetStyle(Style),
    Pointer(BoardPointer),
    /// Drags the board by this many pixels.
    Pan(Point),
    /// `around` stays under the pointer.
    Zoom {
        around: Point,
        factor: f32,
    },
    /// Shows the whole content.
    ShowAll,
    SelectAll,
    /// Forgets the selection, or gives up the gesture in progress.
    Escape,
    DeleteSelection,
    DuplicateSelection,
    Reorder(Order),
    /// Moves the selection with the arrow keys.
    Nudge(Point),
    /// Makes the selection wider and higher with the arrow keys.
    Stretch(Point),
    /// Chooses the next shape, from bottom to top.
    SelectNext {
        backwards: bool,
    },
    /// Uses the tool in the middle of the view.
    Place,
    EditText(ShapeId),
    SetText(String),
    StopEditing,
    Undo,
    Redo,
    /// Asks for image files.
    InsertImage,
    /// Files dropped on the canvas, in its pixels.
    DropFiles {
        paths: Vec<PathBuf>,
        position: Point,
    },
    /// Puts the picture of the clipboard in the middle of the view, or else its text.
    Paste,
    /// Paints the paper.
    SetBackground(Rgb),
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
    /// On the way up: the second click of two.
    pub double_click: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
    Cancel,
}

impl State {
    /// Where a window shows a board, in the coordinates of the window.
    pub fn board_rect(&self, window: &Window, board: BoardId) -> Option<Rect> {
        let shows = |tab| self.internal_page(tab) == Some(InternalPage::Board(board));
        let index = self.active_panes(window).into_iter().position(shows)?;
        let layout = self.layout(window);
        let pane = layout.panes.iter().find(|pane| pane.index == index)?;
        Some(pane.rect)
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: BoardCommand) {
    match command {
        BoardCommand::Create => {
            let board = shelf::create(ctx);
            shelf::open(ctx, board);
        }
        BoardCommand::Open(board) => shelf::open(ctx, board),
        BoardCommand::Rename { board, name } => shelf::rename(ctx, board, name),
        BoardCommand::Duplicate(board) => shelf::duplicate(ctx, board),
        BoardCommand::Delete(board) => shelf::delete(ctx, board),
        BoardCommand::Erase(board) => shelf::erase(ctx, board),
        BoardCommand::On(board, CanvasCommand::InsertImage) => images::choose(ctx, board),
        BoardCommand::On(board, CanvasCommand::DropFiles { paths, position }) => {
            images::drop(ctx, board, paths, position);
        }
        BoardCommand::On(board, CanvasCommand::Paste) => images::paste(ctx, board),
        BoardCommand::On(board, command) => draw(ctx, board, command),
    }
}

/// Everything that only changes the board and its session.
fn draw(ctx: &mut Context<'_>, board: BoardId, command: CanvasCommand) {
    let now = ctx.now;
    let size = canvas_size(ctx, board);
    let Some(session) = ctx.state.boards.get_mut_unsaved(board) else {
        return;
    };
    session.handle(command, size, now);
    save_if_needed(ctx, board);
}

fn canvas_size(ctx: &Context<'_>, board: BoardId) -> Size {
    let rect = ctx
        .window()
        .and_then(|window| ctx.state.board_rect(window, board));
    rect.map_or(Size::default(), |rect| Size::new(rect.width, rect.height))
}

/// Selecting, zooming or dragging is not worth writing a file: only the result is.
fn save_if_needed(ctx: &mut Context<'_>, board: BoardId) {
    let session = ctx.state.boards.get_mut_unsaved(board);
    if session.is_some_and(BoardSession::take_result) {
        // Any access through here saves the board.
        ctx.state.boards.get_mut(board);
    }
}
