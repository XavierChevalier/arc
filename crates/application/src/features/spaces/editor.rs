//! The editor of spaces. The window wears the colours of the draft until it closes.

use super::SpaceDraft;
use super::names::unused_name;
use super::{profiles, switching};
use crate::core::Context;
use crate::ports::vocabulary::Text;
use crate::state::{Overlay, WindowKind};
use solstice_domain::ids::SpaceId;
use solstice_domain::theme::{PRESETS, Preset, SpaceTheme};
use solstice_domain::workspace::{NewSpace, SpaceUpdate, Workspace, WorkspaceError};

/// Glyphs of our own set that say something about what a space is for.
const ICONS: [&str; 12] = [
    "leaf",
    "briefcase",
    "book",
    "coffee",
    "heart",
    "music",
    "star",
    "code",
    "globe",
    "camera",
    "flag",
    "bolt",
];

pub(super) fn start_creating(ctx: &mut Context<'_>) {
    let Some(window) = ctx.window() else {
        return;
    };
    let Some(profile) = ctx.state.active_profile(window) else {
        return;
    };
    if window.kind != WindowKind::Main {
        return;
    }
    let preferred = ctx.state.settings.default_profile;
    let preferred = preferred.filter(|id| ctx.state.workspace.profile(*id).is_some());
    let suggested = ctx.text(&Text::NewSpace);
    let workspace = &ctx.state.workspace;
    let names = workspace.spaces().iter().map(|space| space.name.as_str());
    let draft = SpaceDraft {
        space: None,
        name: unused_name(&suggested, names),
        icon: unused_icon(workspace),
        theme: unused_theme(workspace),
        profile: preferred.unwrap_or(profile),
        new_profile: None,
    };
    open(ctx, draft);
}

pub(super) fn start_editing(ctx: &mut Context<'_>, space: SpaceId) {
    if let Some(space) = ctx.state.workspace.space(space) {
        let draft = SpaceDraft {
            space: Some(space.id),
            name: space.name.clone(),
            icon: space.icon.clone(),
            theme: space.theme.clone(),
            profile: space.profile,
            new_profile: None,
        };
        open(ctx, draft);
    }
}

fn open(ctx: &mut Context<'_>, draft: SpaceDraft) {
    if let Some(window) = ctx.window_mut() {
        window.overlay = Some(Overlay::SpaceEditor(Box::new(draft)));
    }
}

/// The view sends the whole draft back. It cannot make it about another space.
pub(super) fn change(ctx: &mut Context<'_>, changed: SpaceDraft) {
    if let Some(Overlay::SpaceEditor(draft)) = overlay_mut(ctx) {
        **draft = SpaceDraft {
            space: draft.space,
            theme: changed.theme.normalized(),
            ..changed
        };
    }
}

pub(super) fn save(ctx: &mut Context<'_>) {
    let Some(Overlay::SpaceEditor(draft)) = overlay_mut(ctx) else {
        return;
    };
    let draft = (**draft).clone();
    let saved = write(ctx, draft);
    if let Err(error) = saved {
        ctx.explain(&error);
    }
    // A blank name can be corrected. Otherwise the space or the profile is gone.
    if saved == Err(WorkspaceError::BlankName) {
        return;
    }
    cancel(ctx);
    if let Ok(Some(space)) = saved {
        switching::enter(ctx, space);
    }
}

/// Returns the space when it is a new one.
fn write(ctx: &mut Context<'_>, draft: SpaceDraft) -> Result<Option<SpaceId>, WorkspaceError> {
    let SpaceDraft {
        space,
        name,
        icon,
        theme,
        profile,
        new_profile,
    } = draft;
    // Said first: a profile created for a space that is refused would be left alone.
    if name.trim().is_empty() {
        return Err(WorkspaceError::BlankName);
    }
    if let Some(gone) = space.filter(|id| ctx.state.workspace.space(*id).is_none()) {
        return Err(WorkspaceError::UnknownSpace(gone));
    }
    let profile = match new_profile {
        Some(name) => profiles::create(ctx, &name)?,
        None => profile,
    };
    let state = &mut *ctx.state;
    let Some(space) = space else {
        let new = NewSpace {
            name,
            icon,
            theme,
            profile,
        };
        return state.workspace.create_space(&mut state.ids, new).map(Some);
    };
    let update = SpaceUpdate {
        name: Some(name),
        icon: Some(icon),
        theme: Some(theme),
        profile: Some(profile),
    };
    state.workspace.update_space(space, update).map(|()| None)
}

pub(super) fn cancel(ctx: &mut Context<'_>) {
    if let Some(window) = ctx.window_mut()
        && matches!(window.overlay, Some(Overlay::SpaceEditor(_)))
    {
        window.overlay = None;
    }
}

fn overlay_mut<'a>(ctx: &'a mut Context<'_>) -> Option<&'a mut Overlay> {
    ctx.window_mut()?.overlay.as_mut()
}

/// A ready-made sky no space has. Once all are taken, they come round again.
pub(crate) fn unused_theme(workspace: &Workspace) -> SpaceTheme {
    let skies = || PRESETS.iter().map(Preset::theme);
    let is_free = |theme: &SpaceTheme| workspace.spaces().iter().all(|it| it.theme != *theme);
    let turn = workspace.spaces().len() % PRESETS.len();
    skies()
        .find(is_free)
        .or_else(|| skies().nth(turn))
        .unwrap_or_default()
}

pub(crate) fn unused_icon(workspace: &Workspace) -> String {
    let is_free = |icon: &&str| workspace.spaces().iter().all(|space| space.icon != *icon);
    let turn = workspace.spaces().len() % ICONS.len();
    let icon = ICONS.into_iter().find(is_free).unwrap_or(ICONS[turn]);
    icon.into()
}
