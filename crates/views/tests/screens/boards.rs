//! Drawing on a board with the pointer and the keyboard.

#![allow(
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod drawing;
mod pictures;
mod shelf;
mod writing;

use crate::support::{Screen, screen};
use solstice_application::features::boards::{BoardCommand, BoardSession, CanvasCommand};
use solstice_application::{Command, Documents};
use solstice_domain::canvas::{Board, Shape, ShapeId, ShapeKind};
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::ids::BoardId;
use solstice_domain::theme::{Rgb, brand};
use solstice_testkit::browser::{Browser, START};

const GARDEN: BoardId = BoardId(50);
const POND: &str = "https://ponds.example.com/small";

const VEGETABLES: ShapeId = 1;
const FLOWERS: ShapeId = 3;
const LINK: ShapeId = 5;
const PLAN: ShapeId = 7;
const PICTURE: ShapeId = 8;

fn shape(id: ShapeId, kind: ShapeKind, bounds: Rect, color: Rgb, stroke_width: f32) -> Shape {
    Shape {
        id,
        kind,
        bounds,
        color,
        stroke_width,
    }
}

fn text(id: ShapeId, words: &str, x: f32, y: f32, width: f32, lines: f32) -> Shape {
    let kind = ShapeKind::Text {
        text: words.into(),
        font_size: 20.0,
    };
    shape(
        id,
        kind,
        Rect::new(x, y, width, 27.0 * lines),
        brand::INK,
        0.0,
    )
}

/// One shape of each kind.
pub(crate) fn garden() -> Board {
    let light = |colour| Some(brand::FROST.mix(colour, 0.26));
    let wave = (0..40_u8).map(f32::from).map(|step| {
        let height = (step * 0.5).sin();
        Point::new(step * 6.0, 18.0 + 18.0 * height)
    });
    let vegetables = ShapeKind::Rectangle {
        fill: light(brand::TIDE),
    };
    let flowers = ShapeKind::Ellipse {
        fill: light(brand::EMBER),
    };
    let water = ShapeKind::Pen {
        points: wave.collect(),
    };
    let picture = ShapeKind::Image {
        asset: "pond.png".into(),
        source_url: Some(POND.into()),
    };
    let plan = "Dig a small pond here, with room for the frogs and a bench to watch them";
    Board {
        id: GARDEN,
        name: "Garden".into(),
        background: brand::FROST,
        shapes: vec![
            shape(
                VEGETABLES,
                vegetables,
                Rect::new(80.0, 90.0, 220.0, 130.0),
                brand::TIDE,
                3.0,
            ),
            text(2, "Vegetables", 134.0, 141.0, 112.0, 1.0),
            shape(
                FLOWERS,
                flowers,
                Rect::new(470.0, 80.0, 190.0, 150.0),
                brand::EMBER,
                3.0,
            ),
            text(4, "Flowers", 526.0, 141.0, 78.0, 1.0),
            shape(
                LINK,
                ShapeKind::Arrow,
                Rect::new(310.0, 155.0, 150.0, 0.0),
                brand::INK,
                3.0,
            ),
            shape(
                6,
                water,
                Rect::new(90.0, 290.0, 234.0, 36.0),
                Rgb::hex(0x3f_8f_d6),
                6.0,
            ),
            text(PLAN, plan, 380.0, 280.0, 240.0, 4.0),
            shape(
                PICTURE,
                picture,
                Rect::new(90.0, 380.0, 200.0, 140.0),
                brand::INK,
                0.0,
            ),
        ],
        updated_at: START,
    }
}

fn blank() -> Board {
    Board {
        shapes: Vec::new(),
        ..garden()
    }
}

/// A browser that shows a board.
fn drawing(board: Board) -> Browser {
    let mut browser = Browser::with_documents(Documents {
        boards: vec![board],
        ..Documents::default()
    });
    browser.send(BoardCommand::Open(GARDEN));
    browser
}

fn on(command: CanvasCommand) -> Command {
    BoardCommand::On(GARDEN, command).into()
}

fn session(browser: &Browser) -> &BoardSession {
    browser.state().boards.get(GARDEN).unwrap()
}

fn find(browser: &Browser, id: ShapeId) -> Shape {
    session(browser).board().shape(id).unwrap().clone()
}

/// Where a point of the board is in the window.
fn place(browser: &Browser, x: f32, y: f32) -> (f32, f32) {
    let sheet = browser.state().board_rect(browser.window(), GARDEN);
    let sheet = sheet.unwrap();
    let at = session(browser).viewport.to_screen(Point::new(x, y));
    (sheet.x + at.x, sheet.y + at.y)
}

/// Clicks a point of the board.
fn click(screen: &mut Screen, x: f32, y: f32) {
    let (x, y) = place(screen.state(), x, y);
    screen.click_at(x, y);
}

/// Goes from one point of the board to another with the button held.
fn drag(screen: &mut Screen, from: (f32, f32), to: (f32, f32)) {
    let (from, to) = (
        place(screen.state(), from.0, from.1),
        place(screen.state(), to.0, to.1),
    );
    screen.move_pointer(from.0, from.1);
    screen.press_button(solstice_ui::PointerButton::Primary);
    screen.move_pointer(f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
    screen.move_pointer(to.0, to.1);
    screen.release_button(solstice_ui::PointerButton::Primary);
}

fn garden_on_screen() -> Screen {
    screen(drawing(garden()))
}
