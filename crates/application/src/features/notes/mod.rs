//! Markdown notes.

use crate::core::Context;
use crate::features::toasts::Message;
use crate::features::{documents, tabs};
use crate::internal_page::InternalPage;
use crate::ports::vocabulary::Text;
use crate::state::Question;
use solstice_domain::canvas::Note;
use solstice_domain::ids::NoteId;
use solstice_domain::web_address::{TypedInput, TypingContext, classify};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteCommand {
    Create,
    /// In the tab that already shows it, or a new one.
    Open(NoteId),
    /// The title follows the first line until the user types one. A blank one follows it again.
    SetTitle {
        note: NoteId,
        title: String,
    },
    SetBody {
        note: NoteId,
        body: String,
    },
    ToggleTask {
        note: NoteId,
        line: usize,
    },
    /// Between the text and its formatted form.
    ToggleReading(NoteId),
    CopyMarkdown(NoteId),
    /// Asks for confirmation, unless there is nothing to lose.
    Delete(NoteId),
    /// Deletes without asking.
    Erase(NoteId),
}

/// Where a link of a note leads, as written by the user or by whoever wrote what they pasted.
/// `None` when it would run code, read a file, or is no address at all: it then stays text.
pub fn link_address(target: &str) -> Option<String> {
    match classify(target, TypingContext::default()) {
        TypedInput::Address(url) | TypedInput::External(url) => Some(url),
        TypedInput::File(_) | TypedInput::Search(_) => None,
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: NoteCommand) {
    match command {
        NoteCommand::Create => create(ctx),
        NoteCommand::Open(note) => open(ctx, note),
        NoteCommand::SetTitle { note, title } => change(ctx, note, |note| note.title = title),
        NoteCommand::SetBody { note, body } => change(ctx, note, |note| write(note, body)),
        NoteCommand::ToggleTask { note, line } => {
            let now = ctx.now;
            change(ctx, note, |note| {
                note.toggle_task(line, now);
            });
        }
        NoteCommand::ToggleReading(note) => {
            let reading = &mut ctx.state.reading;
            if !reading.remove(&note) {
                reading.insert(note);
            }
        }
        NoteCommand::CopyMarkdown(note) => copy(ctx, note),
        NoteCommand::Delete(note) => delete(ctx, note),
        NoteCommand::Erase(note) => erase(ctx, note),
    }
}

fn create(ctx: &mut Context<'_>) {
    let id: NoteId = ctx.state.ids.allocate();
    let note = Note {
        id,
        title: String::new(),
        body: String::new(),
        updated_at: ctx.now,
    };
    ctx.state.notes.insert(id, note);
    open(ctx, id);
}

fn open(ctx: &mut Context<'_>, id: NoteId) {
    if ctx.state.notes.get(id).is_some() {
        tabs::show_internal(ctx, InternalPage::Note(id));
    }
}

fn change(ctx: &mut Context<'_>, id: NoteId, change: impl FnOnce(&mut Note)) {
    let now = ctx.now;
    let Some(before) = ctx.state.notes.get(id) else {
        return;
    };
    let mut note = before.clone();
    change(&mut note);
    if note == *before {
        return;
    }
    note.updated_at = now;
    ctx.state.notes.insert(id, note);
}

fn write(note: &mut Note, body: String) {
    let follows =
        note.title.trim().is_empty() || note.title_from_body() == Some(note.title.clone());
    note.body = body;
    if follows {
        note.title = note.title_from_body().unwrap_or_default();
    }
}

/// A name for the note, even while its title is empty.
pub(crate) fn shown_title(ctx: &Context<'_>, note: &Note) -> String {
    let typed = Some(note.title.trim()).filter(|title| !title.is_empty());
    typed
        .map(str::to_owned)
        .or_else(|| note.title_from_body())
        .unwrap_or_else(|| ctx.text(&Text::NewNote))
}

fn copy(ctx: &mut Context<'_>, id: NoteId) {
    let body = ctx.state.notes.get(id).map(|note| note.body.clone());
    if let Some(body) = body.filter(|body| !body.trim().is_empty()) {
        ctx.copy(body);
        ctx.say(Message::TextCopied);
    }
}

fn delete(ctx: &mut Context<'_>, id: NoteId) {
    let Some(note) = ctx.state.notes.get(id) else {
        return;
    };
    if note.title.trim().is_empty() && note.body.trim().is_empty() {
        erase(ctx, id);
        return;
    }
    let title = shown_title(ctx, note);
    ctx.confirm(Question::DeleteNote { title }, NoteCommand::Erase(id));
}

fn erase(ctx: &mut Context<'_>, id: NoteId) {
    if ctx.state.notes.remove(id).is_some() {
        ctx.state.reading.remove(&id);
        documents::close(ctx, InternalPage::Note(id));
    }
}
