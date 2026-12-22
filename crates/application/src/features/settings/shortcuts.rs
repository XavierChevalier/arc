//! Giving keys to actions.

use super::{Recording, RecordingProblem, change};
use crate::core::Context;
use crate::internal_page::{InternalPage, SettingsSection};
use crate::state::State;
use solstice_domain::settings::Settings;
use solstice_domain::shortcuts::{
    Key, KeyPress, Keymap, Modifiers, Platform, Shortcut, action, reservation,
};

pub(super) fn record(ctx: &mut Context<'_>, id: &'static str) {
    ctx.state.settings_form.recording = action(id).map(|action| Recording {
        action: action.id,
        keys: None,
        problem: None,
    });
}

/// The shell gives every key to the recording: it ends as soon as the window in use shows
/// something else than the shortcuts.
pub(super) fn settle(ctx: &mut Context<'_>) {
    let shown = InternalPage::Settings(SettingsSection::Shortcuts);
    let state = &*ctx.state;
    let front = state.front_window().and_then(|id| state.windows.get(&id));
    let mut panes = front.into_iter().flat_map(|it| state.active_panes(it));
    if !panes.any(|tab| state.internal_page(tab) == Some(shown)) {
        ctx.state.settings_form.recording = None;
    }
}

/// Takes the keys if they are free, or says why not and goes on waiting.
pub(super) fn pressed(ctx: &mut Context<'_>, press: KeyPress) {
    let Some(recording) = ctx.state.settings_form.recording else {
        return;
    };
    if press.key == Key::Escape && press.modifiers == Modifiers::default() {
        ctx.state.settings_form.recording = None;
        return;
    }
    let keys = meant(press, &ctx.state.keymap);
    let owner = ctx.state.keymap.action_for(press);
    let problem = if reservation(keys, ctx.state.environment.platform).is_some() {
        Some(RecordingProblem::Reserved)
    } else {
        owner
            .filter(|owner| *owner != recording.action)
            .map(RecordingProblem::TakenBy)
    };
    if problem.is_none() {
        bind(ctx, recording.action, keys);
        return;
    }
    ctx.state.settings_form.recording = Some(Recording {
        keys: Some(keys),
        problem,
        ..recording
    });
}

/// Shift changes what a symbol key types, and the user thinks of the key: `Shift+1`, not `!`.
/// Unless the press already means something another way, such as `Ctrl+Plus`: what is typed is
/// understood before the key, so only that can win.
fn meant(press: KeyPress, keymap: &Keymap) -> Shortcut {
    let shortcut = |key| Shortcut {
        modifiers: press.modifiers,
        key,
    };
    let is_symbol = matches!(press.key, Key::Char(c) if !c.is_alphabetic());
    let base = press.base.filter(|_| is_symbol && press.modifiers.shift);
    let owner = keymap.action_for(press);
    base.map(shortcut)
        .filter(|keys| owner.is_none() || keymap.owner(*keys) == owner)
        .unwrap_or_else(|| shortcut(press.key))
}

/// The user agreed to take the keys from the action that has them.
pub(super) fn take(ctx: &mut Context<'_>) {
    if let Some(Recording {
        action,
        keys: Some(keys),
        problem: Some(RecordingProblem::TakenBy(_)),
    }) = ctx.state.settings_form.recording
    {
        bind(ctx, action, keys);
    }
}

fn bind(ctx: &mut Context<'_>, id: &'static str, keys: Shortcut) {
    let losing = ctx.state.keymap.owner(keys).filter(|owner| *owner != id);
    let kept = losing.map(|owner| (owner, others(ctx.state, owner, keys)));
    let platform = ctx.state.environment.platform;
    change(ctx, |settings| {
        if let Some((owner, left)) = kept {
            set(settings, owner, &left, platform);
        }
        set(settings, id, &[keys], platform);
    });
    ctx.state.settings_form.recording = None;
}

/// What an action has besides `taken`.
fn others(state: &State, id: &str, taken: Shortcut) -> Vec<Shortcut> {
    let shortcuts = state.keymap.shortcuts_of(id).iter().copied();
    shortcuts.filter(|shortcut| *shortcut != taken).collect()
}

/// Writes the shortcuts of an action, unless they are the usual ones: a default that improves
/// with an update must reach those who never changed it.
fn set(settings: &mut Settings, id: &str, shortcuts: &[Shortcut], platform: Platform) {
    let usual = action(id).map(|action| action.default_shortcuts(platform));
    if usual.as_deref() == Some(shortcuts) {
        settings.shortcut_overrides.remove(id);
        return;
    }
    let written: Vec<String> = shortcuts.iter().map(|it| it.to_setting(platform)).collect();
    settings
        .shortcut_overrides
        .insert(id.to_owned(), written.join(" "));
}

pub(super) fn remove(ctx: &mut Context<'_>, id: &'static str) {
    let platform = ctx.state.environment.platform;
    change(ctx, |settings| set(settings, id, &[], platform));
}

pub(super) fn reset(ctx: &mut Context<'_>, id: &str) {
    change(ctx, |settings| {
        settings.shortcut_overrides.remove(id);
    });
}
