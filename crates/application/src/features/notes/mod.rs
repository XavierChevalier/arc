//! Markdown notes.

use crate::core::Context;
use solstice_domain::ids::NoteId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteCommand {
    Create,
    /// In the tab that already shows it, or a new one.
    Open(NoteId),
    /// The title follows the first line until the user types one.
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
    /// Asks for confirmation.
    Delete(NoteId),
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: NoteCommand) {
    let _ = (ctx, command);
}
