//! Every note, with its first lines.

use super::cards::{Action, Card, edited, grid, picture_size};
use super::parts;
use crate::Element;
use crate::view::View;
use solstice_application::features::notes::NoteCommand;
use solstice_application::internal_page::LibrarySection;
use solstice_domain::canvas::Note;
use solstice_domain::canvas::markdown::{self, Block};
use solstice_domain::geometry::Size;
use solstice_ui::controls::{ButtonLook, button, with_icon};
use solstice_ui::prelude::*;

/// As many as a card has room for.
const LINES: usize = 8;
const LINE_HEIGHT: f32 = 18.0;

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let look = button(view.tokens(), ButtonLook::Primary, words.make_note());
    let create = with_icon(view.tokens(), look, "plus")
        .key("create")
        .on_click(NoteCommand::Create.into());
    let mut notes: Vec<_> = view.state.notes.iter().map(|(_, note)| note).collect();
    let content = if notes.is_empty() {
        let (title, hint) = (words.no_notes(), words.notes_explained());
        parts::empty_page(view, "note", title, hint)
    } else {
        notes.sort_by_key(|note| std::cmp::Reverse((note.updated_at, note.id)));
        let size = picture_size(view, LibrarySection::Notes);
        let cards = notes.into_iter().map(|note| card(view, note, size));
        grid(view, size, cards.collect())
    };
    parts::page(view, words.library_notes(), vec![create], content)
}

fn card(view: &View<'_>, note: &Note, size: Size) -> Card {
    let words = view.words;
    let act = |icon, label, command: NoteCommand| Action {
        icon,
        label,
        danger: matches!(command, NoteCommand::Delete(_)),
        command: command.into(),
    };
    let name = note.title.trim();
    Card {
        key: note.id.0,
        name: if name.is_empty() {
            words.new_note().into_owned()
        } else {
            name.to_owned()
        },
        edited: edited(view, note.updated_at),
        content: sheet(view, note, size),
        open: NoteCommand::Open(note.id).into(),
        actions: vec![
            act(
                "copy",
                words.copy_note(),
                NoteCommand::CopyMarkdown(note.id),
            ),
            act("trash", words.delete_note(), NoteCommand::Delete(note.id)),
        ],
    }
}

fn sheet(view: &View<'_>, note: &Note, size: Size) -> Element {
    let colors = view.tokens().colors;
    let mut lines = Vec::new();
    write_lines(&markdown::parse(beginning(&note.body)), &mut lines);
    // The title is already under the card.
    if lines
        .first()
        .is_some_and(|line| line.words == note.title.trim())
    {
        lines.remove(0);
    }
    let lines = lines.into_iter().take(LINES).map(|line| {
        let words = text(line.words)
            .font(12.5, LINE_HEIGHT)
            .max_lines(LINES as u16)
            .min_width(0.0);
        let words = if line.is_heading {
            words.weight(600).color(colors.text)
        } else {
            words
        };
        let mark = line.mark.map(|mark| drawn(view, mark));
        let line = row().align(Align::Start).gap(6.0).shrink(0.0);
        line.children(mark).child(words)
    });
    // Long notes go on under the edge.
    let veil = linear_gradient(
        180.0,
        [(0.0, colors.surface.alpha(0.0)), (1.0, colors.surface)],
    );
    let end = row()
        .absolute()
        .bottom(0.0)
        .left(0.0)
        .full_width()
        .height(30.0)
        .fill(veil);
    column()
        .size(size.width, size.height)
        .shrink(0.0)
        .clip()
        .fill(colors.surface)
        .color(colors.text_muted)
        .padding_x(14.0)
        .padding_top(12.0)
        .gap(2.0)
        .decorative()
        .children(lines)
        .child(end)
}

/// More than a card can show: long notes are not read through for a glance.
fn beginning(body: &str) -> &str {
    const ENOUGH: usize = 1_500;
    &body[..body.floor_char_boundary(ENOUGH)]
}

/// In front of the first line of an item.
fn drawn(view: &View<'_>, mark: Mark) -> Element {
    let colors = view.tokens().colors;
    let side = if mark == Mark::Bullet { 4.0 } else { 11.0 };
    let mark = match mark {
        Mark::Bullet => row().radius(2.0).margin_x(3.5).fill(colors.text_muted),
        Mark::Task { done: false } => row().radius(3.0).border(1.2, colors.text_muted),
        Mark::Task { done: true } => {
            let tick = icon("check").square(9.0).color(colors.surface);
            row()
                .radius(3.0)
                .centered()
                .fill(colors.text_muted)
                .child(tick)
        }
    };
    mark.square(side)
        .shrink(0.0)
        .margin_top((LINE_HEIGHT - side) / 2.0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Bullet,
    Task { done: bool },
}

struct Line {
    words: String,
    mark: Option<Mark>,
    is_heading: bool,
}

/// What a note says, in the order it is read.
fn write_lines(blocks: &[Block], lines: &mut Vec<Line>) {
    for block in blocks {
        match block {
            Block::Quote(content) => write_lines(content, lines),
            Block::List { items, .. } => {
                for item in items {
                    let first = lines.len();
                    write_lines(&item.content, lines);
                    if let Some(line) = lines.get_mut(first) {
                        let task = item.task.map(|task| Mark::Task { done: task.done });
                        line.mark = Some(task.unwrap_or(Mark::Bullet));
                    }
                }
            }
            Block::Rule => {}
            _ => lines.push(Line {
                words: block.plain_text().trim().to_owned(),
                mark: None,
                is_heading: matches!(block, Block::Heading { .. }),
            }),
        }
    }
}
