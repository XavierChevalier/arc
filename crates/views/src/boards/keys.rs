//! The keys of a board. Everything can also be done with the pointer.

use super::Canvas;
use crate::Element;
use solstice_application::features::boards::{CanvasCommand, Tool, Writing};
use solstice_domain::canvas::{Order, ShapeKind};
use solstice_domain::geometry::Point as Spot;
use solstice_domain::shortcuts::Platform;
use solstice_ui::{Chord, Key, Modifiers};

/// How much a press on + or - changes the zoom.
pub(super) const ZOOM_STEP: f32 = 1.25;

pub(super) const TOOLS: [(Tool, char); 7] = [
    (Tool::Select, 'v'),
    (Tool::Hand, 'h'),
    (Tool::Pen, 'p'),
    (Tool::Rectangle, 'r'),
    (Tool::Ellipse, 'e'),
    (Tool::Arrow, 'a'),
    (Tool::Text, 't'),
];

/// The key held for the shortcuts of applications.
pub(super) const fn main_modifier(platform: Platform) -> Modifiers {
    match platform {
        Platform::MacOs => Modifiers::META,
        Platform::Linux => Modifiers::CONTROL,
    }
}

/// Keys that work wherever the focus is on the board.
pub(super) fn everywhere(page: Element, canvas: Canvas<'_>, platform: Platform) -> Element {
    let main = main_modifier(platform);
    let main_and_shift = Modifiers {
        shift: true,
        ..main
    };
    let middle = Spot::new(canvas.size.width / 2.0, canvas.size.height / 2.0);
    let zoom = |factor| CanvasCommand::Zoom {
        around: middle,
        factor,
    };
    let mut keys: Vec<(Chord, CanvasCommand)> = vec![
        ((main, 'z'.into()).into(), CanvasCommand::Undo),
        ((main_and_shift, 'z'.into()).into(), CanvasCommand::Redo),
        // With Shift, some systems give the capital.
        ((main_and_shift, 'Z'.into()).into(), CanvasCommand::Redo),
        ((main, 'y'.into()).into(), CanvasCommand::Redo),
        ((main, 'a'.into()).into(), CanvasCommand::SelectAll),
        ((main, 'v'.into()).into(), CanvasCommand::Paste),
        (Key::Delete.into(), CanvasCommand::DeleteSelection),
        (Key::Backspace.into(), CanvasCommand::DeleteSelection),
        ('d'.into(), CanvasCommand::DuplicateSelection),
        ('n'.into(), choose(false)),
        ((Modifiers::SHIFT, 'N'.into()).into(), choose(true)),
        (Key::Home.into(), CanvasCommand::ShowAll),
        (Key::PageUp.into(), reorder(Order::Forward)),
        (Key::PageDown.into(), reorder(Order::Backward)),
        (
            (Modifiers::SHIFT, Key::PageUp).into(),
            reorder(Order::Front),
        ),
        (
            (Modifiers::SHIFT, Key::PageDown).into(),
            reorder(Order::Back),
        ),
    ];
    // Where + is depends on the keyboard.
    keys.extend(
        [('+', ZOOM_STEP), ('=', ZOOM_STEP), ('-', ZOOM_STEP.recip())]
            .into_iter()
            .flat_map(|(key, factor)| {
                [Modifiers::NONE, Modifiers::SHIFT]
                    .map(|held| ((held, key.into()).into(), zoom(factor)))
            }),
    );
    let tools = TOOLS.map(|(tool, key)| (key.into(), CanvasCommand::SetTool(tool)));
    keys.extend(tools);
    let page = page.on_escape(canvas.send(CanvasCommand::Escape));
    keys.into_iter().fold(page, |page, (key, command)| {
        page.on_key(key, canvas.send(command))
    })
}

const fn choose(backwards: bool) -> CanvasCommand {
    CanvasCommand::SelectNext { backwards }
}

const fn reorder(to: Order) -> CanvasCommand {
    CanvasCommand::Reorder(to)
}

/// Keys that mean something else on the controls.
pub(super) fn on_sheet(sheet: Element, canvas: Canvas<'_>) -> Element {
    const FAR: f32 = 10.0;
    let arrows = [
        (Key::ArrowLeft, -1.0, 0.0),
        (Key::ArrowRight, 1.0, 0.0),
        (Key::ArrowUp, 0.0, -1.0),
        (Key::ArrowDown, 0.0, 1.0),
    ];
    let has_selection = !canvas.session.selection.is_empty();
    let sheet = arrows.into_iter().fold(sheet, |sheet, (key, x, y)| {
        let go = |far: f32| {
            canvas.send(if has_selection {
                CanvasCommand::Nudge(Spot::new(x * far, y * far))
            } else {
                // With nothing to move, the board itself goes by.
                let far = -far * 4.0;
                CanvasCommand::Pan(Spot::new(x * far, y * far))
            })
        };
        let pull = |far: f32| canvas.send(CanvasCommand::Stretch(Spot::new(x * far, y * far)));
        let far = Modifiers {
            shift: true,
            ..Modifiers::CONTROL
        };
        sheet
            .on_key(key.clone(), go(1.0))
            .on_key((Modifiers::SHIFT, key.clone()), go(FAR))
            .on_key((Modifiers::CONTROL, key.clone()), pull(1.0))
            .on_key((far, key), pull(FAR))
    });
    // Enter goes into the text that is chosen, or uses the tool.
    let enter = text_chosen(canvas).unwrap_or_else(|| canvas.send(CanvasCommand::Place));
    sheet.on_key(Key::Enter, enter)
}

/// Goes into the only text that is chosen.
fn text_chosen(canvas: Canvas<'_>) -> Option<solstice_application::Command> {
    let session = canvas.session;
    if matches!(session.writing, Some(Writing::Shape(_))) || session.selection.len() != 1 {
        return None;
    }
    let shape = session.selected_shapes().next()?;
    matches!(shape.kind, ShapeKind::Text { .. })
        .then(|| canvas.send(CanvasCommand::EditText(shape.id)))
}
