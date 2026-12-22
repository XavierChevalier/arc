//! The endless sheet: what is drawn on it, and what the pointer and the keyboard do there.

use super::{Canvas, keys, marks, paint, shapes};
use crate::Element;
use crate::look::opaque;
use crate::view::View;
use paint::Place;
use solstice_application::features::boards::{
    BoardPointer, BoardSession, CanvasCommand, Gesture, PointerPhase, Tool, Writing,
};
use solstice_domain::canvas::{Handle, Shape, Viewport};
use solstice_domain::geometry::Point as Spot;
use solstice_domain::theme::Rgb;
use solstice_ui::prelude::*;
use solstice_ui::scene::{Command as Paint, Scene};

/// Between two dots of the grid, on the board. It doubles or halves with the zoom.
const GRID: f32 = 12.0;

pub(super) fn view(view: &View<'_>, canvas: Canvas<'_>) -> Element {
    let session = canvas.session;
    let board = session.board();
    let written = match session.writing {
        Some(Writing::Shape(shape)) => Some(shape),
        _ => None,
    };
    let shapes = shapes::all(view, board, session.viewport, canvas.size, written);
    let count = view.words.shapes_on_board(board.shapes.len());
    let sheet = column()
        .key("canvas")
        .role(Role::Canvas)
        .label(canvas.name(view))
        .description(count)
        .absolute()
        .inset(0.0)
        .clip()
        .focusable()
        .autofocus()
        .cursor(cursor(session.tool, session.gesture.as_ref()))
        .child(dots(session.viewport, board.background))
        .children(invitation(view, canvas))
        .children(shapes)
        .children(draft(canvas))
        .children(marks::view(view, canvas))
        .child(chosen(view, session));
    keys::on_sheet(listen(sheet, canvas), canvas)
}

/// Says what is chosen to those who do not see it.
fn chosen(view: &View<'_>, session: &BoardSession) -> Element {
    let shapes = &session.board().shapes;
    let mut chosen = shapes.iter().zip(1..);
    let mut chosen = chosen
        .by_ref()
        .filter(|(shape, _)| session.selection.contains(&shape.id));
    let words = match (chosen.next(), chosen.count()) {
        (None, _) => String::new(),
        (Some((shape, rank)), 0) => view.words.shape_chosen(&shape.kind, rank, shapes.len()),
        (Some(_), others) => view.words.shapes_chosen(others + 1).into(),
    };
    row()
        .key("chosen")
        .absolute()
        .square(1.0)
        .role(Role::Status)
        .label(words)
        .live()
}

/// Where to start, on a blank sheet.
fn invitation(view: &View<'_>, canvas: Canvas<'_>) -> Option<Element> {
    let session = canvas.session;
    let is_blank = session.board().shapes.is_empty();
    let is_idle = session.gesture.is_none() && session.writing.is_none();
    let ink = shapes::ink_on(session.board().background);
    (is_blank && is_idle).then(|| {
        column()
            .key("invitation")
            .absolute()
            .inset(0.0)
            .centered()
            .padding(32.0)
            .padding_bottom(96.0)
            .gap(4.0)
            .ignore_pointer()
            .child(
                text(view.words.blank_board())
                    .font(17.0, 24.0)
                    .weight(600)
                    .color(ink.alpha(0.72))
                    .text_align(TextAlign::Center),
            )
            .child(
                text(view.words.blank_board_hint())
                    .font(13.0, 18.0)
                    .color(ink.alpha(0.72))
                    .text_align(TextAlign::Center),
            )
            .presence(Presence::fade(), motion::FADE)
    })
}

/// The rest of the gesture is up to the core: which tool, on what, and how far.
fn listen(sheet: Element, canvas: Canvas<'_>) -> Element {
    let zooms = canvas.zooms;
    let send = canvas.sender();
    let press = move |click: Click| {
        let at = within(click.position, click.bounds);
        send(point(PointerPhase::Down, at, click.modifiers, false))
    };
    let send = canvas.sender();
    let release = move |click: Click| {
        let at = within(click.position, click.bounds);
        send(point(PointerPhase::Up, at, click.modifiers, false))
    };
    let send = canvas.sender();
    let drag = move |drag: Drag| {
        let phase = match drag.phase {
            DragPhase::Start | DragPhase::Move => PointerPhase::Move,
            DragPhase::End => PointerPhase::Up,
            DragPhase::Cancel => PointerPhase::Cancel,
        };
        let at = within(drag.position, drag.bounds);
        send(point(phase, at, drag.modifiers, false))
    };
    let (send, corner) = (canvas.sender(), canvas.corner);
    let wheel = move |wheel: Wheel| {
        let at = Spot::new(wheel.position.x - corner.x, wheel.position.y - corner.y);
        send(if zooms(wheel.modifiers) {
            CanvasCommand::Zoom {
                around: at,
                factor: (wheel.delta.y * 0.004).exp(),
            }
        } else {
            CanvasCommand::Pan(Spot::new(wheel.delta.x, wheel.delta.y))
        })
    };
    let send = canvas.sender();
    let drop = move |files: FileDrop| {
        send(CanvasCommand::DropFiles {
            position: Spot::new(files.position.x - corner.x, files.position.y - corner.y),
            paths: files.paths,
        })
    };
    let again = point(PointerPhase::Up, Spot::default(), Modifiers::NONE, true);
    sheet
        .on_press_with(press)
        .on_click_with(release)
        .on_double_click(canvas.send(again))
        .on_drag(drag)
        .on_wheel(wheel)
        .on_files_dropped(drop)
}

fn within(at: Point, canvas: Rect) -> Spot {
    Spot::new(at.x - canvas.x, at.y - canvas.y)
}

const fn point(
    phase: PointerPhase,
    position: Spot,
    held: Modifiers,
    double_click: bool,
) -> CanvasCommand {
    CanvasCommand::Pointer(BoardPointer {
        phase,
        position,
        constrain: held.shift,
        double_click,
    })
}

const fn cursor(tool: Tool, gesture: Option<&Gesture>) -> Cursor {
    match gesture {
        Some(Gesture::Panning { .. }) => return Cursor::Grabbing,
        Some(Gesture::Moving { .. }) => return Cursor::Move,
        Some(Gesture::Resizing { handle, .. }) => return cursor_of(*handle),
        _ => {}
    }
    match tool {
        Tool::Select => Cursor::Default,
        Tool::Hand => Cursor::Grab,
        Tool::Pen | Tool::Rectangle | Tool::Ellipse | Tool::Arrow => Cursor::Crosshair,
        Tool::Text => Cursor::Text,
    }
}

pub(crate) const fn cursor_of(handle: Handle) -> Cursor {
    match handle {
        Handle::TopLeft | Handle::BottomRight => Cursor::ResizeDiagonalDown,
        Handle::TopRight | Handle::BottomLeft => Cursor::ResizeDiagonalUp,
        Handle::Top | Handle::Bottom => Cursor::ResizeVertical,
        Handle::Left | Handle::Right => Cursor::ResizeHorizontal,
    }
}

/// What is being drawn, before it becomes a shape.
fn draft(canvas: Canvas<'_>) -> Option<Element> {
    let session = canvas.session;
    let viewport = session.viewport;
    let shape: Shape = match session.gesture.as_ref()? {
        Gesture::Drawing { points } => {
            Shape::pen(points, 0.0, session.pen.color, session.pen.stroke_width)?
        }
        Gesture::Shaping { from, to } => session.shape_between(*from, *to)?,
        _ => return None,
    };
    // Nothing yet: a click would make a shape of the usual size, but it may become a drag.
    if matches!(&session.gesture, Some(Gesture::Shaping { from, to }) if from == to) {
        return None;
    }
    let draft = custom(move |area, scene| paint::shape(&shape, Place::new(viewport, area), scene));
    Some(draft.key("draft").absolute().inset(0.0).ignore_pointer())
}

/// A quiet grid, to feel the board move. Dots come and go gradually as the zoom changes.
fn dots(viewport: Viewport, paper: Rgb) -> Element {
    let color = shapes::ink_on(paper);
    custom(move |area, scene| {
        scene.push(Paint::Quad(paint::plain(area, 0.0, opaque(paper))));
        paint_dots(viewport, area, color, scene);
    })
    .absolute()
    .inset(0.0)
    .ignore_pointer()
}

fn paint_dots(viewport: Viewport, area: Rect, color: Color, scene: &mut Scene) {
    const SIDE: f32 = 2.0;
    const STRENGTH: f32 = 0.16;
    // Dots are between GRID and twice as far from each other on screen.
    let level = viewport.zoom.log2().floor();
    let spread = viewport.zoom / level.exp2();
    let step = GRID / level.exp2();
    let first = |origin: f32| (origin / step).floor() as i64;
    let count = |length: f32| (length / (GRID * spread)).ceil() as i64 + 1;
    let (left, top) = (first(viewport.origin.x), first(viewport.origin.y));
    let place = Place::new(viewport, area);
    for row in top..=top + count(area.height) {
        for column in left..=left + count(area.width) {
            // One dot out of two in each direction is there at the next level too.
            let stays = row % 2 == 0 && column % 2 == 0;
            let share = if stays { 1.0 } else { spread - 1.0 };
            if share < 0.15 {
                continue;
            }
            let [x, y] = place.point(Spot::new(column as f32 * step, row as f32 * step));
            let dot = Rect::new(x - SIDE / 2.0, y - SIDE / 2.0, SIDE, SIDE);
            let color = color.alpha(STRENGTH * share);
            scene.push(Paint::Quad(paint::plain(dot, SIDE / 2.0, color)));
        }
    }
}
