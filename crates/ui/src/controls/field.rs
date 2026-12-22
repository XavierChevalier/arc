use super::Tokens;
use crate::element::{Element, Presence, TextField, column, text};
use crate::motion;
use crate::style::{LayoutStyle, PaintStyle, TextStyle};
use std::borrow::Cow;

/// The box and the colours of a text field. The label is only told: put the words next to it.
pub fn text_input<M>(
    tokens: &Tokens,
    label: impl Into<Cow<'static, str>>,
    field: TextField<M>,
) -> Element<M> {
    let colors = tokens.colors;
    let several_lines = field.is_multiline();
    let height = tokens.shapes.control_height + 2.0;
    let line = tokens.fonts.body.line_height;
    let field = field
        .hint_color(colors.text_muted)
        .selection_color(colors.accent.alpha(0.35))
        .caret_color(colors.accent)
        .element()
        .label(label)
        .padding_x(10.0)
        .padding_y((height - line) / 2.0)
        .min_width(80.0)
        .radius(tokens.shapes.control_radius)
        .fill(colors.surface)
        .border(1.0, colors.separator)
        .typeset(tokens.fonts.body, colors.text)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.border(1.0, colors.text_muted))
        // The caret alone is easy to miss, whatever brought the focus here.
        .when_focused(|s| s.border(tokens.shapes.focus_ring, colors.accent))
        .when_disabled(|s| s.color(colors.text_disabled));
    if several_lines {
        field.min_height(height + 2.0 * line)
    } else {
        field.height(height)
    }
}

/// Says under a field what is wrong with its content, if something is.
pub fn with_problem<M>(
    tokens: &Tokens,
    field: Element<M>,
    problem: Option<impl Into<Cow<'static, str>>>,
) -> Element<M> {
    let colors = tokens.colors;
    let problem = problem.map(Into::into);
    let field = field.when_some(problem.clone(), |field, problem| {
        field
            .description(problem)
            .border(1.0, colors.danger)
            .when_hovered(|s| s.border(1.0, colors.danger))
            .when_focused(|s| s.border(tokens.shapes.focus_ring, colors.danger))
    });
    let words = problem.map(|problem| {
        text(problem)
            .key("problem")
            .typeset(tokens.fonts.body, colors.danger)
            .padding_top(4.0)
            .live()
            .presence(Presence::fade().collapse(), motion::ROWS)
    });
    column().child(field.key("field")).children(words)
}
