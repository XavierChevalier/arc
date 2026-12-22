//! Boards: the documents, what the pointer does with each tool, typing, history and pictures.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test that goes wrong should stop at once"
)]

mod commands;
mod drawing;
mod keyboard;
mod pictures;
mod selecting;
mod shelf;

use solstice_application::Documents;
use solstice_application::features::boards::{
    BoardCommand, BoardPointer, BoardSession, CanvasCommand, PointerPhase, Tool,
};
use solstice_domain::canvas::{Board, Shape, ShapeId, ShapeKind};
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::ids::BoardId;
use solstice_domain::theme::brand;
use solstice_domain::time::Timestamp;
use solstice_testkit::browser::Browser;

const GARDEN: BoardId = BoardId(50);

fn garden(shapes: Vec<Shape>) -> Board {
    Board {
        id: GARDEN,
        name: "Garden".into(),
        background: brand::FROST,
        shapes,
        updated_at: Timestamp(0),
    }
}

/// A filled rectangle, easy to catch.
fn block(id: ShapeId, x: f32, y: f32, width: f32, height: f32) -> Shape {
    Shape {
        id,
        kind: ShapeKind::Rectangle {
            fill: Some(brand::DAWN),
        },
        bounds: Rect::new(x, y, width, height),
        color: brand::INK,
        stroke_width: 2.0,
    }
}

/// Three blocks far enough from each other not to attract one another.
fn three() -> Canvas {
    Canvas::with(vec![
        block(1, 100.0, 100.0, 60.0, 40.0),
        block(2, 300.0, 233.0, 60.0, 40.0),
        block(3, 517.0, 411.0, 60.0, 40.0),
    ])
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// The board on screen, seen from its origin at its real size: a pixel of the canvas is a unit of
/// the board.
struct Canvas {
    browser: Browser,
}

impl Canvas {
    fn with(shapes: Vec<Shape>) -> Self {
        let mut browser = Browser::with_documents(Documents {
            boards: vec![garden(shapes)],
            ..Documents::default()
        });
        browser.send(BoardCommand::Open(GARDEN));
        let mut canvas = Self { browser };
        let origin = canvas.session().viewport.origin;
        canvas.send(CanvasCommand::Pan(origin));
        canvas
    }

    fn send(&mut self, command: CanvasCommand) {
        self.browser.send(BoardCommand::On(GARDEN, command));
    }

    fn session(&self) -> &BoardSession {
        self.browser.state().boards.get(GARDEN).unwrap()
    }

    fn shapes(&self) -> &[Shape] {
        &self.session().board().shapes
    }

    fn bounds(&self, id: ShapeId) -> Rect {
        self.session().board().shape(id).unwrap().bounds
    }

    fn selected(&self) -> Vec<ShapeId> {
        self.session().selection.iter().copied().collect()
    }

    fn tool(&mut self, tool: Tool) {
        self.send(CanvasCommand::SetTool(tool));
    }

    fn pointer(&mut self, phase: PointerPhase, (x, y): (f32, f32), constrain: bool) {
        self.send(CanvasCommand::Pointer(BoardPointer {
            phase,
            position: Point::new(x, y),
            constrain,
            double_click: false,
        }));
    }

    fn click(&mut self, at: (f32, f32)) {
        self.pointer(PointerPhase::Down, at, false);
        self.pointer(PointerPhase::Up, at, false);
    }

    fn shift_click(&mut self, at: (f32, f32)) {
        self.pointer(PointerPhase::Down, at, true);
        self.pointer(PointerPhase::Up, at, true);
    }

    fn double_click(&mut self, at: (f32, f32)) {
        self.click(at);
        self.pointer(PointerPhase::Down, at, false);
        self.send(CanvasCommand::Pointer(BoardPointer {
            phase: PointerPhase::Up,
            position: Point::new(at.0, at.1),
            constrain: false,
            double_click: true,
        }));
    }

    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.drag_through(&[from, to], false);
    }

    fn shift_drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.drag_through(&[from, to], true);
    }

    fn drag_through(&mut self, path: &[(f32, f32)], constrain: bool) {
        self.pointer(PointerPhase::Down, path[0], constrain);
        for at in &path[1..] {
            self.pointer(PointerPhase::Move, *at, constrain);
        }
        self.pointer(PointerPhase::Up, path[path.len() - 1], constrain);
    }

    fn write(&mut self, text: &str) {
        self.send(CanvasCommand::SetText(text.into()));
    }
}
