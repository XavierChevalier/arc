//! Which engines answer, and how each is called from the command bar.

use super::engine_form;
use super::parts::{Group, change, line, page, setting, switch_row, words};
use crate::Element;
use crate::library::parts::{SiteIcon, site_name};
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::settings::{EngineForm, SettingsCommand};
use solstice_application::internal_page::SettingsSection;
use solstice_domain::settings::SearchEngine;
use solstice_ui::controls::{
    ButtonLook, MenuItem, Tone, badge, button, icon_button, menu, select, shortcut_hint, with_icon,
};
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>) -> Element {
    let bar = Group::new(view.words.settings_command_bar())
        .row(default_engine(view))
        .row(suggestions(view));
    let groups = [bar, engines(view)].map(|group| group.element(view));
    page(view, SettingsSection::Search, Vec::new(), groups)
}

fn default_engine(view: &View<'_>) -> Element {
    let words = view.words;
    let settings = &view.state.settings;
    let current = settings.default_engine().map(|engine| engine.id.as_str());
    let engines = settings.search_engines.iter();
    let chosen = engines
        .clone()
        .position(|engine| Some(engine.id.as_str()) == current);
    let choices = engines.map(|engine| (engine.name.clone(), use_by_default(view, engine)));
    let title = words.settings_search_with();
    let control = select(&view.look.on_panel(), title.clone(), choices, chosen, "");
    setting(
        view,
        title,
        Some(words.settings_search_with_hint()),
        control,
    )
}

fn use_by_default(view: &View<'_>, engine: &SearchEngine) -> Command {
    change(view, |s| s.default_search_engine.clone_from(&engine.id))
}

/// Says to whom the letters go, or that this engine does not want them.
fn suggestions(view: &View<'_>) -> Element {
    let words = view.words;
    let settings = &view.state.settings;
    let engine = settings.default_engine();
    let suggests = engine.is_some_and(|engine| engine.suggest_url.is_some());
    let name = engine.map_or("", |engine| engine.name.as_str());
    let hint = if suggests {
        words.settings_suggestions_hint(name)
    } else {
        words.settings_suggestions_none(name)
    };
    switch_row(
        view,
        words.settings_suggestions(),
        hint,
        settings.search_suggestions && suggests,
        change(view, |s| s.search_suggestions = !s.search_suggestions),
    )
    .disabled(!suggests)
}

fn engines(view: &View<'_>) -> Group {
    let texts = view.words;
    let tokens = &view.look.on_panel();
    let form = view.state.settings_form.engine.as_ref();
    let is_new = |form: &&EngineForm| form.replacing.is_none();
    let create = button(tokens, ButtonLook::Plain, texts.settings_new_engine())
        .on_click(SettingsCommand::EditEngine(None).into())
        .disabled(form.is_some_and(|form| is_new(&form)));
    let engines = view.state.settings.search_engines.iter();
    let rows = engines.map(|engine| {
        let changed = form.filter(|form| form.replacing.as_ref() == Some(&engine.id));
        match changed {
            Some(form) => engine_form::view(view, form).key(("changed", engine.id.clone())),
            None => row_of(view, engine),
        }
    });
    Group::new(texts.settings_engines())
        .hint(texts.settings_engines_hint())
        .tool(with_icon(tokens, create, "plus"))
        .rows(
            form.filter(is_new)
                .map(|form| engine_form::view(view, form).key("new")),
        )
        .rows(rows)
}

fn row_of(view: &View<'_>, engine: &SearchEngine) -> Element {
    let tokens = &view.look.on_panel();
    let texts = view.words;
    let current = view.state.settings.default_engine();
    let is_default = current.is_some_and(|current| current.id == engine.id);
    let site = site_name(&engine.search_url);
    let keyword = shortcut_hint(tokens, engine.keyword.clone())
        .label(texts.settings_engine_keyword_of(&engine.name))
        .value(engine.keyword.clone());
    let default = is_default.then(|| {
        badge(tokens, Tone::Neutral, texts.settings_engine_is_default())
            .key("default")
            .presence(Presence::fade().scale(0.8), motion::ROWS)
    });
    let edit = icon_button(tokens, "edit", texts.settings_edit(&engine.name))
        .on_click(SettingsCommand::EditEngine(Some(engine.id.clone())).into());
    // The controls go under the name when there is no room beside it.
    let told = row()
        .grow(1.0)
        .basis(150.0)
        .gap(12.0)
        .child(SiteIcon::new(view, None, &engine.search_url).element(26.0))
        .child(words(tokens, engine.name.clone().into(), Some(site.into())).fill_space());
    let controls = row()
        .wrap()
        .max_width(percent(100.0))
        .gap(2.0)
        .children(default.map(|badge| badge.margin_right(6.0)))
        .child(keyword.margin_right(8.0))
        .child(edit)
        .child(more(view, engine, is_default));
    line()
        .key(("engine", engine.id.clone()))
        .wrap()
        .gap_x(12.0)
        .child(told)
        .child(controls)
        .presence(Presence::fade().collapse(), motion::ROWS)
}

fn more(view: &View<'_>, engine: &SearchEngine, is_default: bool) -> Element {
    let (tokens, texts) = (view.look.on_panel(), view.words);
    let by_default = use_by_default(view, engine);
    let id = engine.id.clone();
    // Without an engine, words typed in the command bar would lead nowhere.
    let is_last = view.state.settings.search_engines.len() < 2;
    icon_button(&tokens, "dots", texts.settings_more_about(&engine.name)).popup(move || {
        let edit = SettingsCommand::EditEngine(Some(id.clone()));
        let remove = SettingsCommand::RemoveEngine(id.clone());
        let items = [
            MenuItem::new(texts.settings_engine_use(), by_default.clone())
                .icon("check")
                .disabled(is_default),
            MenuItem::new(texts.settings_engine_edit(), edit.into()).icon("edit"),
            MenuItem::separator(),
            MenuItem::new(texts.settings_remove(), remove.into())
                .icon("trash")
                .danger()
                .disabled(is_last),
        ];
        menu(&tokens, items)
    })
}
