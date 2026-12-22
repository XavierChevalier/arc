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
    /// Room for the longest line or, when a width was given to the text, where lines break.
    width: f32,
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
        .width(lines.width * zoom + 2.0 * AIR)
        .padding(AIR)
        .font(size, size * LINE_HEIGHT)
        .color(opaque(lines.color))
        .radius(7.0)
        .border(1.5, colors.accent);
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
            width: room(words, session.pen.font_size),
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
            let caret = 0.1 * font_size;
            Some(Lines {
                at: Spot::new(shape.bounds.x, shape.bounds.y),
                width: if wraps {
                    width + caret
                } else {
                    room(words, font_size)
                },
                size: font_size,
                color: shape.color,
            })
        }
    }
}

/// For a text on lines of its own, and the next letter.
fn room(words: &str, font_size: f32) -> f32 {
    lettering::room(words, font_size, None).width + font_size * 1.5
}
