//! The blocks of a note, laid out.

use super::lettering::{Lettering, flow};
use crate::Element;
use crate::library::parts::focus_ring;
use crate::view::View;
use solstice_application::features::notes::NoteCommand;
use solstice_domain::canvas::markdown::{Block, ListItem, Task};
use solstice_domain::ids::NoteId;
use solstice_ui::controls::separator;
use solstice_ui::prelude::*;

/// Between two paragraphs, and between what belongs to the same item of a list.
const AIR: f32 = 14.0;
const TIGHT: f32 = 4.0;
/// Room for the mark of an item: a dot, a number or a box.
const MARK: f32 = 26.0;
const BODY: (f32, f32) = (15.0, 25.0);

/// The whole note. Its first line is left out when it is the title, which is already above.
pub(super) fn body(view: &View<'_>, note: NoteId, title: &str, blocks: &[Block]) -> Element {
    let blocks = match blocks {
        [Block::Heading { .. }, rest @ ..] if blocks[0].plain_text() == title => rest,
        _ => blocks,
    };
    stack(view, note, blocks, space_above)
}

fn stack(
    view: &View<'_>,
    note: NoteId,
    blocks: &[Block],
    space_above: impl Fn(&Block) -> f32,
) -> Element {
    column()
        .align(Align::Stretch)
        .children(blocks.iter().enumerate().map(|(rank, block)| {
            let air = if rank == 0 { 0.0 } else { space_above(block) };
            self::block(view, note, block)
                .shrink(0.0)
                .margin_top(air)
        }))
}

/// A heading is closer to what it announces than to what comes before.
const fn space_above(block: &Block) -> f32 {
    match block {
        Block::Heading { level: 1 | 2, .. } => 30.0,
        Block::Heading { .. } | Block::Rule => 24.0,
        _ => AIR,
    }
}

fn block(view: &View<'_>, note: NoteId, block: &Block) -> Element {
    let colors = view.tokens().colors;
    let lettering = Lettering {
        size: BODY.0,
        line: BODY.1,
        weight: 400,
        color: colors.text,
    };
    match block {
        Block::Heading { level, content } => {
            flow(view, content, heading(*level, colors.text)).heading(u32::from(*level) + 1)
        }
        Block::Paragraph(content) => flow(view, content, lettering),
        Block::Code { text, .. } => code(view, text),
        Block::List { start, items } => list(view, note, *start, items),
        Block::Quote(content) => quote(view, note, content),
        Block::Rule => separator(view.tokens()).margin_bottom(10.0),
    }
}

const fn heading(level: u8, color: Color) -> Lettering {
    let (size, line) = match level {
        1 => (22.0, 30.0),
        2 => (18.0, 26.0),
        3 => (16.0, 24.0),
        _ => (15.0, 24.0),
    };
    Lettering {
        size,
        line,
        weight: 650,
        color,
    }
}

fn code(view: &View<'_>, source: &str) -> Element {
    let colors = view.tokens().colors;
    let lines = text(source.trim_end().to_owned())
        .mono()
        .font(12.5, 20.0)
        .color(colors.text);
    column()
        .radius(10.0)
        .fill(colors.hover)
        .padding_x(14.0)
        .padding_y(10.0)
        .child(lines)
}

fn quote(view: &View<'_>, note: NoteId, content: &[Block]) -> Element {
    let bar = row().width(3.0).radius(1.5).fill(view.tokens().colors.accent);
    row()
        .role(Role::Blockquote)
        .align(Align::Stretch)
        .gap(14.0)
        .child(bar.shrink(0.0))
        .child(stack(view, note, content, space_above).fill_space())
}

// --- Lists ----------------------------------------------------------------------------------------

fn list(view: &View<'_>, note: NoteId, start: Option<u64>, items: &[ListItem]) -> Element {
    column()
        .role(Role::List)
        .gap(4.0)
        .children((0..).zip(items).map(|(rank, item)| {
            let number = start.map(|start| start.saturating_add(rank));
            self::item(view, note, number, item)
        }))
}

fn item(view: &View<'_>, note: NoteId, number: Option<u64>, item: &ListItem) -> Element {
    let colors = view.tokens().colors;
    let is_done = item.task.is_some_and(|task| task.done);
    let mark = match (item.task, number) {
        (Some(task), _) => tick(view, note, task, item),
        (None, Some(number)) => text(format!("{number}."))
            .font(BODY.0, BODY.1)
            .color(colors.text_muted)
            .single_line(),
        (None, None) => dot(colors.text_muted),
    };
    row()
        .role(Role::ListItem)
        .align(Align::Start)
        .child(
            row()
                .width(MARK)
                .min_width(MARK)
                .height(BODY.1)
                .shrink(0.0)
                .child(mark),
        )
        .child(
            stack(view, note, &item.content, |_| TIGHT)
                .fill_space()
                .transition(motion::TOUCH)
                // What is done steps back, and stays readable.
                .opacity(if is_done { 0.6 } else { 1.0 }),
        )
}

fn dot(color: Color) -> Element {
    row()
        .square(5.0)
        .margin_left(6.0)
        .radius(2.5)
        .fill(color)
        .decorative()
}

fn tick(view: &View<'_>, note: NoteId, task: Task, item: &ListItem) -> Element {
    let (tokens, colors) = (view.tokens(), view.tokens().colors);
    let name = item.content.first().map(Block::plain_text);
    let toggle = NoteCommand::ToggleTask {
        note,
        line: task.line,
    };
    let (fill, border) = if task.done {
        (colors.accent, colors.accent)
    } else {
        (Color::TRANSPARENT, colors.text_muted)
    };
    let check = icon("check")
        .square(13.0)
        .color(colors.on_accent)
        .transition(motion::TOUCH)
        .opacity(if task.done { 1.0 } else { 0.0 })
        .scale(if task.done { 1.0 } else { 0.5 })
        .decorative();
    let square = row()
        .key(("task", task.line as u64))
        .role(Role::CheckBox)
        .label(name.unwrap_or_default())
        .checked(task.done)
        .square(17.0)
        .radius(5.0)
        .centered()
        .fill(fill)
        .border(1.5, border)
        .cursor(Cursor::Pointer)
        .transition(motion::TOUCH)
        .when_pressed(|s| s.scale(0.88))
        .on_click(toggle.into())
        .child(check);
    focus_ring(tokens, square)
}
