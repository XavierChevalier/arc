//! How the chosen shapes look or, without any, the next one.

use super::colours::{colours, light_colours, swatch, swatches};
use super::{Canvas, floating};
use crate::Element;
use crate::library::parts::{focus_ring, site_name};
use crate::look::opaque;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::boards::{BoardSession, CanvasCommand, Tool};
use solstice_application::features::tabs::TabCommand;
use solstice_domain::canvas::{Order, Shape, ShapeKind, Style};
use solstice_domain::page::Disposition;
use solstice_domain::theme::Rgb;
use solstice_ui::controls::{MenuItem, Tokens, icon_button, menu, popover};
use solstice_ui::prelude::*;
use std::borrow::Cow;

const LINES: [f32; 4] = [1.5, 3.0, 6.0, 12.0];
/// How they are shown: the thickest would not fit in its button.
const SHOWN_LINES: [f32; 4] = [1.5, 3.0, 6.0, 10.0];
const LETTERS: [f32; 4] = [14.0, 20.0, 32.0, 56.0];
const SHOWN_LETTERS: [f32; 4] = [11.0, 14.0, 17.0, 20.0];

/// Nothing, or a colour.
type Inside = Option<Rgb>;

/// What there is to say about some shapes: `None` for what they do not have.
#[derive(Clone, Copy, Debug, Default)]
struct Traits {
    color: Option<Rgb>,
    fill: Option<Inside>,
    line: Option<f32>,
    letters: Option<f32>,
}

impl Traits {
    fn of_next(session: &BoardSession) -> Self {
        let pen = session.pen;
        let is_closed = matches!(session.tool, Tool::Rectangle | Tool::Ellipse);
        let has_line = is_closed || matches!(session.tool, Tool::Pen | Tool::Arrow);
        let is_text = session.tool == Tool::Text || session.writing.is_some();
        Self {
            color: (has_line || is_text).then_some(pen.color),
            fill: is_closed.then_some(pen.fill),
            line: has_line.then_some(pen.stroke_width),
            letters: is_text.then_some(pen.font_size),
        }
    }

    /// The highest shape speaks for the others.
    fn of_selection(session: &BoardSession) -> Self {
        session
            .selected_shapes()
            .map(Self::of)
            .fold(Self::default(), |below, above| Self {
                color: above.color.or(below.color),
                fill: above.fill.or(below.fill),
                line: above.line.or(below.line),
                letters: above.letters.or(below.letters),
            })
    }

    fn of(shape: &Shape) -> Self {
        let color = Some(shape.color);
        let line = Some(shape.stroke_width);
        match &shape.kind {
            ShapeKind::Rectangle { fill } | ShapeKind::Ellipse { fill } => Self {
                color,
                line,
                fill: Some(*fill),
                letters: None,
            },
            ShapeKind::Arrow | ShapeKind::Pen { .. } => Self {
                color,
                line,
                ..Self::default()
            },
            ShapeKind::Text { font_size, .. } => Self {
                color,
                letters: Some(*font_size),
                ..Self::default()
            },
            ShapeKind::Image { .. } => Self::default(),
        }
    }
}

pub(super) fn view(view: &View<'_>, canvas: Canvas<'_>) -> Option<Element> {
    let session = canvas.session;
    let has_selection = !session.selection.is_empty();
    let traits = if has_selection {
        Traits::of_selection(session)
    } else {
        Traits::of_next(session)
    };
    if !has_selection && traits.color.is_none() {
        return None;
    }
    let tokens = view.tokens();
    let mut groups = Vec::new();
    groups.extend(traits.color.map(|color| lines_colour(view, canvas, color)));
    groups.extend(traits.fill.map(|fill| filling(view, canvas, fill)));
    groups.extend(traits.line.map(|width| line_widths(view, canvas, width)));
    groups.extend(traits.letters.map(|size| letter_sizes(view, canvas, size)));
    if has_selection && session.writing.is_none() {
        groups.push(actions(view, canvas));
    }
    let bar = floating(tokens)
        .key("style")
        .role(Role::Toolbar)
        .label(view.words.board_style())
        // In a narrow pane, on several lines: a gap separates groups better than hairlines, one of
        // which would end a line.
        .wrap()
        .justify(Justify::Center)
        .gap_x(12.0)
        .padding_x(8.0)
        .shrink(1.0)
        .children(groups)
        .presence(Presence::fade().slide(0.0, 10.0), motion::PANELS)
        .glide(motion::PANELS);
    Some(bar)
}

fn style(canvas: Canvas<'_>, style: Style) -> Command {
    canvas.send(CanvasCommand::SetStyle(style))
}

// --- Colours --------------------------------------------------------------------------------------

fn lines_colour(view: &View<'_>, canvas: Canvas<'_>, current: Rgb) -> Element {
    let colours = colours(view.words);
    let holds = colours.iter().position(|(_, colour)| *colour == current);
    let choices = colours.into_iter().map(|(name, colour)| {
        let choose = style(canvas, Style::Color(colour));
        swatch(view.tokens(), name, Some(colour), colour == current, choose)
    });
    swatches(view.words.shape_colour(), holds, choices).key("colour")
}

/// One button, whose colours unfold: most shapes stay empty.
fn filling(view: &View<'_>, canvas: Canvas<'_>, current: Option<Rgb>) -> Element {
    let (tokens, words) = (*view.tokens(), view.words);
    let colors = tokens.colors;
    let sample = row()
        .square(18.0)
        .radius(5.0)
        .border(1.5, colors.text_muted)
        .when_some(current, |sample, colour| {
            sample.fill(opaque(colour)).border(1.0, colors.separator)
        });
    let (send, light) = (canvas.sender(), light_colours(words).collect::<Vec<_>>());
    let choices = move || {
        let choice = |name: Cow<'static, str>, colour: Option<Rgb>| {
            let choose = send(CanvasCommand::SetStyle(Style::Fill(colour)));
            swatch(&tokens, name, colour, colour == current, choose)
        };
        let solid = colours(words)
            .into_iter()
            .map(|(name, colour)| (name, Some(colour)));
        let light = light
            .iter()
            .map(|(name, colour)| (name.clone(), Some(*colour)));
        let light = std::iter::once((words.no_fill(), None)).chain(light);
        let line = |label, colours: Vec<(Cow<'static, str>, Option<Rgb>)>| {
            let holds = colours.iter().position(|(_, colour)| *colour == current);
            let choices = colours
                .into_iter()
                .map(|(name, colour)| choice(name, colour));
            swatches(label, holds, choices)
        };
        popover(&tokens)
            .label(words.shape_fill())
            .padding(8.0)
            .gap(2.0)
            .child(line(words.light_fills(), light.collect()))
            .child(line(words.solid_fills(), solid.collect()))
    };
    frame(&tokens, words.shape_fill(), false, sample)
        .role(Role::Button)
        .key("fill")
        .popup(choices)
}

/// As large as the buttons of the toolkit, which only show icons.
fn frame(tokens: &Tokens, name: Cow<'static, str>, holds: bool, picture: Element) -> Element {
    let colors = tokens.colors;
    let fill = if holds {
        colors.pressed
    } else {
        Color::TRANSPARENT
    };
    let frame = row()
        .label(name.clone())
        .tooltip(name)
        .square(tokens.shapes.control_height)
        .shrink(0.0)
        .centered()
        .radius(tokens.shapes.control_radius)
        .fill(fill)
        .color(colors.text)
        .transition(motion::TOUCH)
        .when(!holds, |s| s.when_hovered(|s| s.fill(colors.hover)))
        .when_open(|s| s.fill(colors.pressed))
        .child(picture.decorative());
    focus_ring(tokens, frame)
}

// --- Sizes ----------------------------------------------------------------------------------------

fn line_widths(view: &View<'_>, canvas: Canvas<'_>, current: f32) -> Element {
    let words = view.words;
    let color = view.tokens().colors.text;
    let names = [
        words.line_fine(),
        words.line_medium(),
        words.line_thick(),
        words.line_marker(),
    ];
    let choices = LINES.into_iter().zip(names).zip(SHOWN_LINES);
    let choices = choices.map(|((width, name), shown)| Choice {
        name,
        style: Style::StrokeWidth(width),
        holds: is(width, current),
        picture: row().size(18.0, shown).radius(shown / 2.0).fill(color),
    });
    choice_of(view.tokens(), canvas, words.line_width(), choices).key("line")
}

fn letter_sizes(view: &View<'_>, canvas: Canvas<'_>, current: f32) -> Element {
    let words = view.words;
    let names = [
        words.letters_small(),
        words.letters_medium(),
        words.letters_large(),
        words.letters_huge(),
    ];
    let choices = LETTERS.into_iter().zip(names).zip(SHOWN_LETTERS);
    let choices = choices.map(|((size, name), shown)| Choice {
        name,
        style: Style::FontSize(size),
        holds: is(size, current),
        picture: text("A").font(shown, 22.0).weight(500),
    });
    choice_of(view.tokens(), canvas, words.letter_size(), choices).key("letters")
}

fn is(size: f32, current: f32) -> bool {
    (size - current).abs() < 0.01
}

struct Choice {
    name: Cow<'static, str>,
    style: Style,
    holds: bool,
    picture: Element,
}

fn choice_of(
    tokens: &Tokens,
    canvas: Canvas<'_>,
    label: Cow<'static, str>,
    choices: impl Iterator<Item = Choice>,
) -> Element {
    let choices: Vec<_> = choices.collect();
    let holds = choices.iter().position(|choice| choice.holds);
    let choices = choices.into_iter().map(|choice| {
        frame(tokens, choice.name, choice.holds, choice.picture)
            .role(Role::RadioButton)
            .checked(choice.holds)
            .on_click(style(canvas, choice.style))
    });
    swatches(label, holds, choices)
}

// --- What to do with the selection ----------------------------------------------------------------

fn actions(view: &View<'_>, canvas: Canvas<'_>) -> Element {
    let (tokens, words) = (view.tokens(), view.words);
    let act = |name, label, command| {
        icon_button(tokens, name, label)
            .key(name)
            .on_click(canvas.send(command))
    };
    row()
        .key("actions")
        .shrink(0.0)
        .children(source(view, canvas))
        .child(order(view, canvas))
        .child(act(
            "copy",
            words.duplicate_shapes(),
            CanvasCommand::DuplicateSelection,
        ))
        .child(act(
            "trash",
            words.delete_shapes(),
            CanvasCommand::DeleteSelection,
        ))
}

fn order(view: &View<'_>, canvas: Canvas<'_>) -> Element {
    let (tokens, words, send) = (*view.tokens(), view.words, canvas.sender());
    icon_button(&tokens, "layers", words.shape_order())
        .key("order")
        .popup(move || {
            let to = |order| send(CanvasCommand::Reorder(order));
            let items = [
                MenuItem::new(words.to_front(), to(Order::Front)),
                MenuItem::new(words.forward(), to(Order::Forward)),
                MenuItem::new(words.backward(), to(Order::Backward)),
                MenuItem::new(words.to_back(), to(Order::Back)),
            ];
            menu(&tokens, items)
        })
}

/// A picture taken from a page leads back to it.
fn source(view: &View<'_>, canvas: Canvas<'_>) -> Option<Element> {
    let session = canvas.session;
    let shape = session.selected_shapes().next()?;
    let ShapeKind::Image { source_url, .. } = &shape.kind else {
        return None;
    };
    let url = source_url
        .clone()
        .filter(|_| session.selection.len() == 1)?;
    let label = view.words.open_source(&site_name(&url));
    let open = TabCommand::Open {
        url,
        disposition: Disposition::NewTab,
    };
    let button = icon_button(view.tokens(), "external", label);
    Some(button.key("source").on_click(open.into()))
}
