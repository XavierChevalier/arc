//! The form of a search engine, new or not.

use super::parts::{Field, Words, form};
use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::settings::{EngineForm, SettingsCommand};
use solstice_domain::settings::{EngineDraft, EngineError};
use solstice_ui::TextField;
use solstice_ui::controls::{ButtonLook, button};
use solstice_ui::prelude::*;

/// Gives a field of the draft its new text.
type Write = fn(&mut EngineDraft, String);

pub(super) fn view(view: &View<'_>, open: &EngineForm) -> Element {
    let tokens = &view.look.on_panel();
    let words = view.words;
    let draft = &open.draft;
    let problem = |about: fn(&EngineError) -> bool| -> Option<Words> {
        let problem = open.problem.as_ref().filter(|problem| about(problem))?;
        Some(words.engine_problem(problem))
    };
    let name = Field {
        label: words.settings_engine_name(),
        hint: None,
        problem: problem(|it| matches!(it, EngineError::MissingName)),
        input: input(draft, &draft.name, |draft, text| draft.name = text)
            .placeholder(words.settings_engine_name_example()),
    };
    let keyword = Field {
        label: words.settings_engine_keyword(),
        hint: None,
        problem: problem(is_about_keyword),
        input: input(draft, &draft.keyword, |draft, text| draft.keyword = text).placeholder("cat"),
    };
    let address = Field {
        label: words.settings_engine_address(),
        hint: Some(words.settings_engine_address_hint()),
        problem: problem(|it| matches!(it, EngineError::SearchAddress(_))),
        input: input(draft, &draft.search_url, |draft, text| {
            draft.search_url = text;
        })
        .placeholder("https://example.com/search?q=%s"),
    };
    let suggestions = Field {
        label: words.settings_engine_suggestions(),
        hint: None,
        problem: problem(|it| matches!(it, EngineError::SuggestAddress(_))),
        input: input(draft, &draft.suggest_url, |draft, text| {
            draft.suggest_url = text;
        })
        .placeholder("https://example.com/suggest?q=%s"),
    };
    let names = row()
        .wrap()
        .gap(14.0)
        .align(Align::Start)
        .child(name.first(view).grow(2.0).basis(220.0))
        .child(keyword.element(view).grow(1.0).basis(140.0));
    let save = match open.replacing {
        Some(_) => words.settings_save(),
        None => words.settings_add(),
    };
    let buttons = [
        button(tokens, ButtonLook::Quiet, words.settings_cancel())
            .on_click(SettingsCommand::CancelEngine.into()),
        button(tokens, ButtonLook::Primary, save).on_click(SettingsCommand::SaveEngine.into()),
    ];
    form(
        [names, address.element(view), suggestions.element(view)],
        buttons,
    )
}

const fn is_about_keyword(problem: &EngineError) -> bool {
    matches!(
        problem,
        EngineError::MissingKeyword
            | EngineError::KeywordWithSpaces
            | EngineError::KeywordTaken { .. }
    )
}

/// The view sends the whole draft back with one field changed.
fn input(draft: &EngineDraft, text: &str, write: Write) -> TextField<Command> {
    let draft = draft.clone();
    text_field(text)
        .on_change(move |text| {
            let mut draft = draft.clone();
            write(&mut draft, text);
            SettingsCommand::DraftEngine(draft).into()
        })
        .on_submit(|_| SettingsCommand::SaveEngine.into())
        .on_cancel(SettingsCommand::CancelEngine.into())
}
