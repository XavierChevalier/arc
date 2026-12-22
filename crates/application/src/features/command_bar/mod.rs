//! The one place to type: addresses, searches, tabs, actions.

use crate::asks::AskId;
use crate::core::Context;
use crate::reply::Reply;
use solstice_domain::ids::TabId;
use solstice_domain::library::HistoryEntry;
use solstice_domain::omnibox::{CommandBarMode, Suggestion};
use solstice_domain::page::Disposition;

#[derive(Clone, Debug, PartialEq)]
pub enum CommandBarCommand {
    Open(CommandBarMode),
    Close,
    SetText(String),
    /// Moves the highlight.
    Select(usize),
    SelectNext,
    SelectPrevious,
    /// Tab: the keyword typed becomes the engine to search with.
    PickEngine,
    /// Backspace in an empty field.
    DropEngine,
    /// `None` takes the highlighted row.
    Submit {
        index: Option<usize>,
        disposition: Disposition,
    },
    /// Forgets the page of the history a row comes from.
    Forget(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommandBar {
    pub mode: CommandBarMode,
    pub text: String,
    /// Id of the engine picked with Tab.
    pub engine: Option<String>,
    pub suggestions: Vec<Suggestion>,
    pub selected: usize,
    /// The tab whose address is edited, or next to which a split is made.
    pub target: Option<TabId>,
    /// What the candidates are made of, besides the state.
    pub(crate) history: Vec<HistoryEntry>,
    pub(crate) remote: Vec<String>,
    pub(crate) remote_ask: Option<AskId>,
    /// Off after a deletion, or the completion would grow back under the caret.
    pub(crate) complete_inline: bool,
}

impl CommandBar {
    /// The text the highlighted row would complete the field with.
    pub fn completion(&self) -> Option<&str> {
        self.suggestions
            .get(self.selected)
            .and_then(|suggestion| suggestion.completion.as_deref())
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: CommandBarCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, ask: AskId, reply: Reply) {
    let _ = (ctx, ask, reply);
}
