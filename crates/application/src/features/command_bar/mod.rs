//! The one place to type: addresses, searches, tabs, actions.

mod asking;
mod candidates;
mod choosing;
mod opening;
mod rows;

use crate::asks::AskId;
use crate::core::Context;
use crate::reply::Reply;
use crate::state::{Overlay, State, Window};
use solstice_domain::ids::TabId;
use solstice_domain::library::HistoryEntry;
use solstice_domain::omnibox::{CommandBarMode, KeywordMatch, Suggestion, engine_for_keyword};
use solstice_domain::page::Disposition;
use solstice_domain::settings::SearchEngine;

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
    /// The only answers still expected: those to older texts come too late.
    pub(crate) history_ask: Option<AskId>,
    pub(crate) remote_ask: Option<AskId>,
    /// Off after a deletion, or the completion would grow back under the caret.
    pub(crate) complete_inline: bool,
    /// The user chose the highlighted row: no answer may put another one in its place.
    pub(crate) moved: bool,
}

impl CommandBar {
    /// The text the highlighted row would complete the field with.
    pub fn completion(&self) -> Option<&str> {
        self.suggestions
            .get(self.selected)
            .and_then(|suggestion| suggestion.completion.as_deref())
    }

    /// Where Enter opens a page when no other key is held.
    pub const fn usual_disposition(&self) -> Disposition {
        match self.mode {
            CommandBarMode::EditAddress => Disposition::Current,
            CommandBarMode::AddSplit => Disposition::Split,
            CommandBarMode::NewTab | CommandBarMode::Actions => Disposition::NewTab,
        }
    }

    /// The engine that Tab would pick, because its keyword is typed.
    pub fn offered_engine<'a>(&self, state: &'a State) -> Option<&'a SearchEngine> {
        self.named_engine(state).map(|named| named.engine)
    }

    fn named_engine<'t, 'e>(&'t self, state: &'e State) -> Option<KeywordMatch<'t, 'e>> {
        if self.engine.is_some() || self.mode == CommandBarMode::Actions {
            return None;
        }
        engine_for_keyword(&self.text, &state.settings.search_engines)
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: CommandBarCommand) {
    match command {
        CommandBarCommand::Open(mode) => opening::open(ctx, mode),
        CommandBarCommand::Close => opening::close(ctx),
        CommandBarCommand::SetText(text) => set_text(ctx, text),
        CommandBarCommand::Select(index) => rows::highlight(ctx, |_, _| index),
        CommandBarCommand::SelectNext => rows::highlight(ctx, |now, count| (now + 1) % count),
        CommandBarCommand::SelectPrevious => {
            rows::highlight(ctx, |now, count| (now + count - 1) % count);
        }
        CommandBarCommand::PickEngine => pick_engine(ctx),
        CommandBarCommand::DropEngine => drop_engine(ctx),
        CommandBarCommand::Submit { index, disposition } => {
            choosing::submit(ctx, index, disposition);
        }
        CommandBarCommand::Forget(index) => rows::forget(ctx, index),
    }
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, ask: AskId, reply: Reply) {
    if asking::receive(ctx, ask, reply) {
        rows::refresh(ctx);
    }
}

fn bar_of(window: Option<&mut Window>) -> Option<&mut CommandBar> {
    match &mut window?.overlay {
        Some(Overlay::CommandBar(bar)) => Some(bar),
        _ => None,
    }
}

fn set_text(ctx: &mut Context<'_>, text: String) {
    if let Some(bar) = bar_of(ctx.window_mut()) {
        bar.complete_inline = !is_erasure(&bar.text, &text);
        bar.text = text;
        start_over(ctx);
    }
}

fn pick_engine(ctx: &mut Context<'_>) {
    let bar = ctx.window().and_then(Window::command_bar);
    let named = bar.and_then(|bar| bar.named_engine(ctx.state));
    let Some((engine, query)) = named.map(|it| (it.engine.id.clone(), it.query.to_owned())) else {
        return;
    };
    if let Some(bar) = bar_of(ctx.window_mut()) {
        bar.engine = Some(engine);
        bar.text = query;
        start_over(ctx);
    }
}

fn drop_engine(ctx: &mut Context<'_>) {
    if let Some(bar) = bar_of(ctx.window_mut())
        && bar.engine.take().is_some()
    {
        start_over(ctx);
    }
}

/// The question changed: the rows are about it, and the first one is highlighted again.
fn start_over(ctx: &mut Context<'_>) {
    if let Some(bar) = bar_of(ctx.window_mut()) {
        bar.selected = 0;
        bar.moved = false;
    }
    asking::ask(ctx);
    rows::refresh(ctx);
}

/// Whether some of the text was taken away. A letter that replaces a longer text was typed over
/// a selection, even when the text happened to start with it.
fn is_erasure(before: &str, after: &str) -> bool {
    let is_typed_over = after.chars().count() == 1 && before.chars().count() > 2;
    if after.len() >= before.len() || is_typed_over {
        return false;
    }
    let same = |(a, b): &(char, char)| a == b;
    let start = before.chars().zip(after.chars()).take_while(same).count();
    let end = before.chars().rev().zip(after.chars().rev());
    start + end.take_while(same).count() >= after.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deletion_is_told_from_a_replacement() {
        let cases = [
            ("sun", "su", true),
            ("sunset", "sset", true),
            ("sun", "", true),
            ("su", "s", true),
            ("sun", "suns", false),
            ("https://example.com/", "h", false),
            ("https://example.com/", "moon", false),
        ];
        for (before, after, expected) in cases {
            assert_eq!(is_erasure(before, after), expected, "{before} → {after}");
        }
    }
}
