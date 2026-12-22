//! The tools, at the bottom of the board.

use super::keys::TOOLS;
use super::{Canvas, MARGIN, divider, floating, style_bar};
use crate::Element;
use crate::library::parts::focus_ring;
use crate::view::View;
use crate::words::Words;
use solstice_application::features::boards::{CanvasCommand, Tool};
use solstice_ui::controls::{Tokens, icon_button};
use solstice_ui::prelude::*;
use std::borrow::Cow;

const SIDE: f32 = 34.0;

pub(super) fn view(view: &View<'_>, canvas: Canvas<'_>) -> Element {
    column()
        .key("tools")
        .absolute()
        .left(MARGIN)
        .right(MARGIN)
        .bottom(MARGIN)
        .align(Align::Center)
        .gap(8.0)
        .children(style_bar::view(view, canvas))
        .child(palette(view, canvas))
}

fn palette(view: &View<'_>, canvas: Canvas<'_>) -> Element {
    let (tokens, words) = (view.tokens(), view.words);
    let chosen = canvas.session.tool;
    let tools = TOOLS.into_iter().enumerate().map(|(rank, (tool, key))| {
        self::tool(tokens, words, tool, key, tool == chosen)
            .position(rank + 1, TOOLS.len())
            .on_click(canvas.send(CanvasCommand::SetTool(tool)))
    });
    let place = TOOLS.iter().position(|(tool, _)| *tool == chosen);
    let tools = row()
        .role(Role::RadioGroup)
        .label(words.board_tools())
        .arrow_keys(ArrowKeys::HORIZONTAL)
        .child(mark(tokens, place.unwrap_or(0)))
        .children(tools);
    let pictures = icon_button(tokens, "image", words.add_pictures())
        .key("pictures")
        .square(SIDE)
        .on_click(canvas.send(CanvasCommand::InsertImage));
    floating(tokens)
        .child(tools)
        .child(divider(tokens))
        .child(pictures)
}

/// What slides under the chosen tool.
fn mark(tokens: &Tokens, place: usize) -> Element {
    row()
        .key("mark")
        .absolute()
        .top(0.0)
        .left(place as f32 * SIDE)
        .square(SIDE)
        .radius(tokens.shapes.control_radius)
        .fill(tokens.colors.accent)
        .transition(motion::ROWS)
        .ignore_pointer()
}

fn tool(tokens: &Tokens, words: Words, tool: Tool, key: char, holds: bool) -> Element {
    let colors = tokens.colors;
    let (picto, name) = describe(words, tool);
    let color = if holds { colors.on_accent } else { colors.text };
    let tool = row()
        .key(("tool", tool as u64))
        .role(Role::RadioButton)
        .label(name.clone())
        .tooltip(format!("{name} · {}", key.to_ascii_uppercase()))
        .checked(holds)
        .skip_tab(!holds)
        .square(SIDE)
        .shrink(0.0)
        .centered()
        .radius(tokens.shapes.control_radius)
        .transition(motion::TOUCH)
        .when(!holds, |tool| tool.when_hovered(|s| s.fill(colors.hover)))
        .when_pressed(|s| s.scale(0.92))
        .child(
            icon(picto)
                .square(19.0)
                .color(color)
                .transition(motion::TOUCH)
                .decorative(),
        );
    focus_ring(tokens, tool)
}

fn describe(words: Words, tool: Tool) -> (&'static str, Cow<'static, str>) {
    match tool {
        Tool::Select => ("cursor", words.tool_select()),
        Tool::Hand => ("hand", words.tool_hand()),
        Tool::Pen => ("pen", words.tool_pen()),
        Tool::Rectangle => ("rectangle", words.tool_rectangle()),
        Tool::Ellipse => ("circle", words.tool_ellipse()),
        Tool::Arrow => ("arrow", words.tool_arrow()),
        Tool::Text => ("type", words.tool_text()),
    }
}
