//! A Markdown note, as text or formatted.

mod lettering;
mod reading;

use crate::Element;
use crate::library::days::time_of_day;
use crate::library::parts::focus_ring;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::notes::NoteCommand;
use solstice_domain::canvas::Note;
use solstice_domain::ids::NoteId;
use solstice_domain::library::{CivilDate, day_of};
use solstice_ui::controls::{icon_button, segmented};
use solstice_ui::prelude::*;

/// Lines longer than this are hard to follow.
const MEASURE: f32 = 680.0;
const MARGIN: f32 = 28.0;

pub(crate) fn view(view: &View<'_>, note: NoteId) -> Element {
    let page = column().full().fill(view.tokens().colors.panel);
    // Between its deletion and the end of its tab, for as long as a tab takes to leave.
    let Some(note) = view.state.notes.get(note) else {
        return page;
    };
    let reads = view.state.reading.contains(&note.id);
    let content = if reads {
        reading(view, note)
    } else {
        source(view, note)
    };
    page.child(tools(view, note, reads))
        .child(
            column()
                .key("sheet")
                .fill_space()
                .min_height(0.0)
                .scroll_y()
                .align(Align::Center)
                .child(sheet(view, note).child(content)),
        )
}

/// What stays at the top while the text scrolls.
fn tools(view: &View<'_>, note: &Note, reads: bool) -> Element {
    let (tokens, words) = (view.look.on_panel(), view.words);
    let id = note.id;
    let forms = segmented(
        &tokens,
        words.note_form(),
        [
            (words.note_write(), form(id, reads)),
            (words.note_read(), form(id, !reads)),
        ],
        usize::from(reads),
    );
    let is_blank = note.body.trim().is_empty();
    row()
        .key("tools")
        .shrink(0.0)
        .gap(4.0)
        .padding_x(MARGIN - 10.0)
        .padding_top(14.0)
        .padding_bottom(6.0)
        .child(forms)
        .child(spacer())
        .child(
            icon_button(&tokens, "copy", words.copy_note())
                .key("copy")
                .disabled(is_blank)
                .on_click(NoteCommand::CopyMarkdown(id).into()),
        )
        .child(
            icon_button(&tokens, "trash", words.delete_note())
                .key("delete")
                .on_click(NoteCommand::Delete(id).into()),
        )
}

/// Choosing the form on screen again changes nothing.
fn form(note: NoteId, other: bool) -> Command {
    if other {
        NoteCommand::ToggleReading(note).into()
    } else {
        NoteCommand::Open(note).into()
    }
}

/// The title and its details, with room for the text below.
fn sheet(view: &View<'_>, note: &Note) -> Element {
    let (tokens, words) = (view.tokens(), view.words);
    let id = note.id;
    let title = text_field(note.title.clone())
        .placeholder(words.new_note())
        .on_change(move |title| NoteCommand::SetTitle { note: id, title }.into())
        .hint_color(tokens.colors.text_disabled)
        .selection_color(tokens.colors.accent.alpha(0.35))
        .caret_color(tokens.colors.accent)
        .element()
        .key("title")
        .label(words.note_title())
        .shrink(0.0)
        .font(28.0, 36.0)
        .weight(650)
        .color(tokens.colors.text);
    let day = day_of(note.updated_at, view.now, view.utc_offset_minutes);
    let this_year = CivilDate::at(view.now, view.utc_offset_minutes).year;
    let edited = words.edited(day, this_year, &time_of_day(view, note.updated_at));
    let details = format!("{edited} · {}", words.word_count(note.word_count()));
    column()
        .key(("note", id.0))
        .full_width()
        .max_width(MEASURE + 2.0 * MARGIN)
        .grow(1.0)
        .shrink(0.0)
        .padding_x(MARGIN)
        .padding_top(20.0)
        .padding_bottom(64.0)
        .child(title)
        .child(
            text(details)
                .font(12.0, 16.0)
                .color(tokens.colors.text_muted)
                .margin_top(4.0)
                .margin_bottom(22.0),
        )
}

fn source(view: &View<'_>, note: &Note) -> Element {
    let (tokens, words) = (view.tokens(), view.words);
    let id = note.id;
    let field = text_field(note.body.clone())
        .multiline()
        .placeholder(words.note_start())
        .on_change(move |body| NoteCommand::SetBody { note: id, body }.into())
        .hint_color(tokens.colors.text_muted)
        .selection_color(tokens.colors.accent.alpha(0.35))
        .caret_color(tokens.colors.accent)
        .element();
    field
        .key("source")
        .label(words.note_text())
        // A note that was just made is there to be written.
        .when(note.body.is_empty(), Element::autofocus)
        .grow(1.0)
        .shrink(0.0)
        .min_height(200.0)
        .font(15.0, 25.0)
        .color(tokens.colors.text)
        .enter(Presence::fade(), motion::PANELS)
}

fn reading(view: &View<'_>, note: &Note) -> Element {
    let blocks = solstice_domain::canvas::markdown::parse(&note.body);
    let content = if blocks.is_empty() {
        nothing_to_read(view)
    } else {
        reading::body(view, note.id, &note.title, &blocks)
    };
    let write = NoteCommand::ToggleReading(note.id);
    // The keyboard scrolls what it is on.
    focus_ring(view.tokens(), content.focusable())
        .key("reading")
        .label(view.words.note_text())
        .on_escape(write.into())
        .enter(Presence::fade(), motion::PANELS)
}

fn nothing_to_read(view: &View<'_>) -> Element {
    let (tokens, words) = (view.tokens(), view.words);
    column()
        .gap(4.0)
        .child(
            text(words.note_is_blank())
                .font(15.0, 25.0)
                .color(tokens.colors.text),
        )
        .child(text(words.note_is_blank_hint()).color(tokens.colors.text_muted))
}
