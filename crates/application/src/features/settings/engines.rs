//! The form that adds and changes search engines.

use super::{EngineForm, change};
use crate::core::Context;
use solstice_domain::settings::{EngineDraft, SearchEngine};

/// An unknown id is that of an engine that was just removed.
pub(super) fn edit(ctx: &mut Context<'_>, id: Option<String>) {
    let draft = match &id {
        None => Some(EngineDraft::default()),
        Some(id) => ctx.state.settings.engine(id).map(as_typed),
    };
    ctx.state.settings_form.engine = draft.map(|draft| EngineForm {
        replacing: id,
        draft,
        problem: None,
    });
}

fn as_typed(engine: &SearchEngine) -> EngineDraft {
    EngineDraft {
        name: engine.name.clone(),
        keyword: engine.keyword.clone(),
        search_url: engine.search_url.clone(),
        suggest_url: engine.suggest_url.clone().unwrap_or_default(),
    }
}

/// Once a mistake was shown, it leaves as soon as it is corrected.
pub(super) fn draft(ctx: &mut Context<'_>, draft: EngineDraft) {
    if let Some(form) = &mut ctx.state.settings_form.engine {
        form.draft = draft;
        if form.problem.is_some() {
            let checked = ctx
                .state
                .settings
                .check_engine(&form.draft, form.replacing.as_deref());
            form.problem = checked.err();
        }
    }
}

pub(super) fn save(ctx: &mut Context<'_>) {
    let Some(form) = &mut ctx.state.settings_form.engine else {
        return;
    };
    let replacing = form.replacing.as_deref();
    match ctx.state.settings.check_engine(&form.draft, replacing) {
        Ok(engine) => {
            ctx.state.settings_form.engine = None;
            change(ctx, |settings| put(&mut settings.search_engines, engine));
        }
        Err(problem) => form.problem = Some(problem),
    }
}

fn put(engines: &mut Vec<SearchEngine>, engine: SearchEngine) {
    match engines.iter_mut().find(|known| known.id == engine.id) {
        Some(known) => *known = engine,
        None => engines.push(engine),
    }
}

/// The last one stays: see `values::in_range`.
pub(super) fn remove(ctx: &mut Context<'_>, id: &str) {
    change(ctx, |settings| {
        settings.search_engines.retain(|engine| engine.id != id);
    });
    let form = &mut ctx.state.settings_form.engine;
    form.take_if(|form| form.replacing.as_deref() == Some(id));
}
