//! What a file holds, or why it could not be read. Nothing is added before the user agrees.

use crate::Element;
use crate::library::parts::{body, detail, group};
use crate::settings::parts::Words;
use crate::view::View;
use solstice_application::features::import::{ImportCommand, ImportProblem};
use solstice_domain::importing::{ImportError, ImportedData, ImportedNode};
use solstice_ui::controls::{ButtonLook, button, progress_ring};
use solstice_ui::prelude::*;

/// What became of the file chosen last, if there is one.
pub(crate) fn outcome(view: &View<'_>) -> Option<Element> {
    let import = &view.state.import;
    let (key, card) = if import.reading {
        ("reading", reading(view))
    } else if let Some(problem) = import.problem {
        ("problem", refused(view, problem))
    } else {
        ("ready", ready(view, import.ready.as_ref()?))
    };
    let card = group(view).gap(14.0).padding(16.0).child(card);
    Some(
        column()
            .key(key)
            .shrink(0.0)
            .child(card)
            .presence(Presence::fade().collapse(), motion::PANELS),
    )
}

fn reading(view: &View<'_>) -> Element {
    let words = view.words.import_reading();
    let tokens = &view.look.on_panel();
    row()
        .gap(12.0)
        .child(progress_ring(tokens, words.clone(), None).square(18.0))
        .child(body(tokens, words).decorative())
}

fn refused(view: &View<'_>, problem: ImportProblem) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let why = match problem {
        ImportProblem::Unreadable => words.import_unreadable(),
        ImportProblem::Refused(ImportError::TooLarge) => words.import_too_large(),
        ImportProblem::Refused(ImportError::NotRecognised) => words.import_not_recognised(),
    };
    let sign = icon("warning")
        .square(18.0)
        .shrink(0.0)
        .color(tokens.colors.warning)
        .decorative();
    let close = button(tokens, ButtonLook::Quiet, words.import_close())
        .on_click(ImportCommand::Cancel.into());
    row()
        .gap(12.0)
        .child(sign)
        .child(body(tokens, why).live().fill_space())
        .child(close)
}

fn ready(view: &View<'_>, data: &ImportedData) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let facts = facts(view, data);
    if facts.is_empty() {
        let close = button(tokens, ButtonLook::Quiet, words.import_close())
            .on_click(ImportCommand::Cancel.into());
        let nothing = body(tokens, words.import_nothing()).live().fill_space();
        return row().gap(12.0).child(nothing).child(close);
    }
    let title = text(words.import_found())
        .font(15.0, 20.0)
        .weight(600)
        .color(tokens.colors.text)
        .heading(2)
        .live();
    let title = column()
        .gap(3.0)
        .child(title)
        .child(detail(tokens, words.import_found_note()));
    let cancel = button(tokens, ButtonLook::Quiet, words.import_give_up())
        .on_click(ImportCommand::Cancel.into());
    let add = button(tokens, ButtonLook::Primary, words.import_add())
        .on_click(ImportCommand::Confirm.into())
        .autofocus();
    let buttons = row()
        .justify(Justify::End)
        .gap(8.0)
        .child(cancel)
        .child(add);
    column()
        .gap(16.0)
        .child(title)
        .child(column().gap(10.0).children(facts))
        .child(buttons)
}

/// What there is, kind by kind.
fn facts(view: &View<'_>, data: &ImportedData) -> Vec<Element> {
    let words = view.words;
    let mut facts = Vec::new();
    if !data.spaces.is_empty() {
        let names: Vec<_> = data.spaces.iter().map(|space| space.name.trim()).collect();
        let names: Vec<_> = names.into_iter().filter(|name| !name.is_empty()).collect();
        let count = words.import_spaces(data.spaces.len());
        facts.push(fact(view, "sliders", count, names.join(", ")));
    }
    let pinned = data.spaces.iter().map(|space| links(&space.pinned));
    let links = pinned.sum::<usize>() + links(&data.bookmarks);
    if links > 0 {
        facts.push(fact(view, "link", words.import_links(links), String::new()));
    }
    if !data.history.is_empty() {
        let count = words.import_visits(data.history.len());
        facts.push(fact(view, "history", count, String::new()));
    }
    facts
}

fn fact(view: &View<'_>, picto: &'static str, count: Words, names: String) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let tile = row()
        .square(30.0)
        .shrink(0.0)
        .centered()
        .radius(15.0)
        .fill(colors.accent.alpha(0.14))
        .child(icon(picto).square(16.0).color(colors.accent).decorative());
    let words = column()
        .fill_space()
        .min_width(0.0)
        .child(body(tokens, count).weight(500))
        .when(!names.is_empty(), |words| {
            words.child(detail(tokens, names).truncate())
        });
    row().gap(12.0).child(tile).child(words)
}

/// How many links there are, at any depth.
fn links(nodes: &[ImportedNode]) -> usize {
    let mut waiting: Vec<_> = nodes.iter().collect();
    let mut count = 0;
    while let Some(node) = waiting.pop() {
        match node {
            ImportedNode::Link { .. } => count += 1,
            ImportedNode::Folder { children, .. } => waiting.extend(children),
        }
    }
    count
}
