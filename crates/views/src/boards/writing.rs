//! Typing a text where it will stay.

use super::Canvas;
use crate::Element;
use crate::look::opaque;
use crate::view::View;
use solstice_application::features::boards::lettering::{self, LINE_HEIGHT};
use solstice_application::features::boards::{CanvasCommand, Writing};
use solstice_domain::canvas::ShapeKind;
use solstice_domain::geometry::Point as Spot;
use solstice_domain::theme::Rgb;
use solstice_ui::prelude::*;

/// Between the letters and the line around them, in pixels.
const AIR: f32 = 6.0;

/// The text being typed: where it is on the board, and how it is written.
struct Lines {
    at: Spot,
    /// Where lines break. `None` while only the user breaks them.
    width: Option<f32>,
    size: f32,
    color: Rgb,
}

pub(super) fn view(view: &View<'_>, canvas: Canvas<'_>) -> Option<Element> {
    let (session, colors) = (canvas.session, view.tokens().colors);
    let words = session.written()?;
    let lines = lines(canvas, words)?;
    let zoom = session.viewport.zoom;
    let (at, size) = (session.viewport.to_screen(lines.at), lines.size * zoom);
    let stop = canvas.send(CanvasCommand::StopEditing);
    let send = canvas.sender();
    let done = stop.clone();
    let field = text_field(words)
        .multiline()
        .on_change(move |text| send(CanvasCommand::SetText(text)))
        .on_submit(move |_| done.clone())
        .on_cancel(stop)
        .selection_color(colors.accent.alpha(0.35))
        .caret_color(colors.accent)
        .element();
    let field = field
        .key("text")
        .label(view.words.board_text())
        .autofocus()
        .padding(AIR)
        .font(size, size * LINE_HEIGHT)
        .color(opaque(lines.color))
        .radius(7.0)
        .border(1.5, colors.accent);
    let field = match lines.width {
        // The caret needs a little room at the end of a full line.
        Some(width) => field.width(width * zoom + 2.0 * AIR + 2.0),
        None => field.min_width(size * 3.0),
    };
    // When the text is done, the keyboard goes back to the canvas.
    let writing = row()
        .key("writing")
        .focus_trap()
        .absolute()
        .left(at.x - AIR)
        .top(at.y - AIR)
        .child(field.shrink(0.0));
    Some(writing)
}

fn lines(canvas: Canvas<'_>, words: &str) -> Option<Lines> {
    let session = canvas.session;
    match session.writing? {
        Writing::New { at } => Some(Lines {
            at,
            width: None,
            size: session.pen.font_size,
            color: session.pen.color,
        }),
        Writing::Shape(id) => {
            let shape = session.board().shape(id)?;
            let ShapeKind::Text { font_size, .. } = shape.kind else {
                return None;
            };
            let width = shape.bounds.width;
            // Lines the user did not break were broken by the width they gave.
            let broken = lettering::lines(words, font_size, width).len();
            let wraps = broken > words.split('\n').count();
            Some(Lines {
                at: Spot::new(shape.bounds.x, shape.bounds.y),
                width: wraps.then_some(width),
                size: font_size,
                color: shape.color,
            })
        }
    }
}
