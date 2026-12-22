//! The canvas of a board and its tools.
//!
//! The sheet fills the pane; everything else floats over it: the name at the top left, what was
//! done and how it is seen at the top right, the tools at the bottom, and above them how the next
//! shape, or those that are chosen, look.

mod canvas;
mod colours;
mod header;
mod keys;
mod marks;
mod paint;
mod shapes;
mod style_bar;
mod tools;
mod writing;

pub(crate) use canvas::cursor_of;
pub(crate) use marks::knob;

use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::boards::{BoardCommand, BoardSession, CanvasCommand};
use solstice_domain::canvas::{Board, Viewport};
use solstice_domain::geometry::{Point as Spot, Size};
use solstice_domain::ids::BoardId;
use solstice_ui::controls::{Tokens, panel};
use solstice_ui::prelude::*;

/// Between what floats and the edges of the pane.
const MARGIN: f32 = 12.0;

/// A board on screen, and where it is.
#[derive(Clone, Copy)]
struct Canvas<'a> {
    board: BoardId,
    session: &'a BoardSession,
    /// The top left corner of the sheet, in the window.
    corner: Spot,
    size: Size,
    /// Whether the wheel zooms with these keys held.
    zooms: fn(Modifiers) -> bool,
}

impl Canvas<'_> {
    fn send(self, command: CanvasCommand) -> Command {
        BoardCommand::On(self.board, command).into()
    }

    /// The same, for what will know the command only when it happens.
    fn sender(self) -> impl Fn(CanvasCommand) -> Command + Clone + 'static {
        let board = self.board;
        move |command| BoardCommand::On(board, command).into()
    }

    fn name(self, view: &View<'_>) -> String {
        shown_name(view, self.session.board())
    }
}

pub(crate) fn shown_name(view: &View<'_>, board: &Board) -> String {
    let name = board.name.trim();
    if name.is_empty() {
        view.words.new_board().into_owned()
    } else {
        name.to_owned()
    }
}

pub(crate) fn view(view: &View<'_>, board: BoardId) -> Element {
    let page = column().full().fill(view.tokens().colors.panel);
    let place = view.state.board_rect(view.window, board);
    // Between its deletion and the end of its tab, for as long as a tab takes to leave.
    let (Some(session), Some(place)) = (view.state.boards.get(board), place) else {
        return page;
    };
    let canvas = Canvas {
        board,
        session,
        corner: Spot::new(place.x, place.y),
        size: Size::new(place.width, place.height),
        zooms: |held| held.control || held.meta,
    };
    let page = page
        .key(("board", board.0))
        .child(canvas::view(view, canvas))
        .children(writing::view(view, canvas))
        .child(header::view(view, canvas))
        .child(tools::view(view, canvas));
    keys::everywhere(page, canvas, view.state.environment.platform)
}

/// What a board holds, in a small frame.
pub(crate) fn thumbnail(view: &View<'_>, board: &Board, size: Size) -> Element {
    /// Between the content and the frame.
    const AIR: f32 = 16.0;
    let viewport = board.content().map_or_else(Viewport::default, |content| {
        let across = (size.width - 2.0 * AIR) / content.width.max(1.0);
        let down = (size.height - 2.0 * AIR) / content.height.max(1.0);
        // Never larger than life: a lone word is not a headline.
        let zoom = across.min(down).min(1.0);
        let middle = content.center();
        let origin = Spot::new(
            middle.x - size.width / 2.0 / zoom,
            middle.y - size.height / 2.0 / zoom,
        );
        Viewport { origin, zoom }
    });
    row()
        .size(size.width, size.height)
        .shrink(0.0)
        .clip()
        .fill(crate::look::opaque(board.background))
        .decorative()
        .ignore_pointer()
        .children(shapes::all(view, board, viewport, size, None))
}

/// A strip of controls over the sheet.
fn floating(tokens: &Tokens) -> Element {
    panel(tokens)
        .direction(Direction::Row)
        .align(Align::Center)
        .padding(4.0)
        .gap(2.0)
        .shrink(0.0)
}

fn divider(tokens: &Tokens) -> Element {
    row()
        .size(1.0, 18.0)
        .shrink(0.0)
        .margin_x(4.0)
        .fill(tokens.colors.separator)
        .decorative()
}
