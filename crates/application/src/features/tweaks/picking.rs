//! Pointing at elements of the page to hide them.

use super::editing::{change, editor};
use super::{TweakEditor, TweakPanel};
use crate::core::Context;
use crate::ports::engine::EngineRequest;
use solstice_domain::ids::TabId;
use solstice_domain::tweaks::safe_selector;

pub(super) fn start(ctx: &mut Context<'_>) {
    let Some(editor) = editor(ctx) else {
        return;
    };
    editor.panel = TweakPanel::Hidden;
    editor.picking = true;
    let tab = editor.tab;
    ctx.engine(EngineRequest::StartPicking { tab });
}

pub(super) fn stop(ctx: &mut Context<'_>) {
    let picking = editor(ctx).filter(|editor| editor.picking);
    if let Some(editor) = picking {
        editor.picking = false;
        let tab = editor.tab;
        ctx.engine(EngineRequest::StopPicking { tab });
    }
}

/// The user clicked an element, or gave up.
pub(super) fn picked(ctx: &mut Context<'_>, tab: TabId, selector: Option<&str>) {
    let Some(editor) = picking_in(ctx, tab) else {
        return;
    };
    let Some(selector) = selector else {
        editor.picking = false;
        return;
    };
    let id = editor.tweak;
    if let Some(selector) = safe_selector(selector) {
        change(ctx, id, |tweak| {
            if !tweak.hidden.iter().any(|known| known == selector) {
                tweak.hidden.push(selector.to_owned());
            }
        });
    }
    // A page rarely has a single thing to hide: the user goes on until they say they are done.
    ctx.engine(EngineRequest::StartPicking { tab });
}

pub(super) fn interrupted(ctx: &mut Context<'_>, tab: TabId) {
    if let Some(editor) = picking_in(ctx, tab) {
        editor.picking = false;
    }
}

fn picking_in<'c>(ctx: &'c mut Context<'_>, tab: TabId) -> Option<&'c mut TweakEditor> {
    ctx.state
        .windows
        .values_mut()
        .filter_map(|window| window.tweak_editor.as_mut())
        .find(|editor| editor.tab == tab && editor.picking)
}

pub(super) fn unhide(ctx: &mut Context<'_>, selector: &str) {
    if let Some(id) = editor(ctx).map(|editor| editor.tweak) {
        change(ctx, id, |tweak| {
            tweak.hidden.retain(|hidden| hidden != selector);
        });
    }
}
