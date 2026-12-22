//! Identities. Deleting one forgets everything that was done under it.

use super::ProfileCommand;
use super::names::unused_name;
use crate::core::Context;
use crate::effect::{Effect, HistoryRequest, VaultRequest};
use crate::features::library;
use crate::ports::engine::{EngineRequest, StorageKind};
use crate::ports::storage::{DocumentKey, HistoryDeletion};
use crate::ports::vocabulary::Text;
use crate::state::{Question, State};
use solstice_domain::ids::ProfileId;
use solstice_domain::workspace::{ProfileUpdate, WorkspaceError};

pub(super) fn handle(ctx: &mut Context<'_>, command: ProfileCommand) {
    let done = match command {
        ProfileCommand::Create { name } => create(ctx, &name).map(|_| ()),
        ProfileCommand::Rename { profile, name } => {
            let update = ProfileUpdate {
                name: Some(name),
                ..ProfileUpdate::default()
            };
            ctx.state.workspace.update_profile(profile, update)
        }
        ProfileCommand::SetArchiveAfter { profile, after } => {
            let update = ProfileUpdate {
                archive_after: Some(after),
                ..ProfileUpdate::default()
            };
            ctx.state.workspace.update_profile(profile, update)
        }
        ProfileCommand::Move { profile, index } => ctx.state.workspace.move_profile(profile, index),
        ProfileCommand::Delete(profile) => ask_to_delete(ctx, profile),
        ProfileCommand::DeleteConfirmed(profile) => delete(ctx, profile),
    };
    if let Err(error) = done {
        ctx.explain(&error);
    }
}

/// A blank name is replaced by a suggestion.
pub(super) fn create(ctx: &mut Context<'_>, name: &str) -> Result<ProfileId, WorkspaceError> {
    let suggested = ctx.text(&Text::NewProfile);
    let state = &mut *ctx.state;
    let name = if name.trim().is_empty() {
        let profiles = state.workspace.profiles().iter();
        unused_name(&suggested, profiles.map(|profile| profile.name.as_str()))
    } else {
        name.to_owned()
    };
    let after = state.settings.default_archive_after;
    state.workspace.create_profile(&mut state.ids, &name, after)
}

fn ask_to_delete(ctx: &mut Context<'_>, profile: ProfileId) -> Result<(), WorkspaceError> {
    let workspace = &ctx.state.workspace;
    let Some(known) = workspace.profile(profile) else {
        return Err(WorkspaceError::UnknownProfile(profile));
    };
    // Said before asking rather than after.
    if workspace.spaces().iter().any(|it| it.profile == profile) {
        return Err(WorkspaceError::ProfileInUse(profile));
    }
    let name = known.name.clone();
    ctx.confirm(
        Question::DeleteProfile { name },
        ProfileCommand::DeleteConfirmed(profile),
    );
    Ok(())
}

fn delete(ctx: &mut Context<'_>, profile: ProfileId) -> Result<(), WorkspaceError> {
    ctx.state.workspace.delete_profile(profile, ctx.now)?;
    evacuate(ctx.state, profile);
    let state = &mut *ctx.state;
    state.grants.reset_profile(profile);
    state.never_save.reset_profile(profile);
    state.zooms.retain_profiles(|other| other != profile);
    if state.settings.default_profile == Some(profile) {
        state.settings.default_profile = None;
    }
    library::forget_list(ctx, profile);
    ctx.effect(Effect::History(HistoryRequest::Delete {
        profile,
        what: HistoryDeletion::Everything,
    }));
    ctx.effect(Effect::Vault(VaultRequest::DeleteProfile(profile)));
    for document in [
        DocumentKey::Workspace,
        DocumentKey::Permissions,
        DocumentKey::NeverSavePasswords,
        DocumentKey::Zooms,
    ] {
        ctx.effect(Effect::ForgetPrevious(document));
    }
    ctx.engine(EngineRequest::ClearData {
        profile,
        origin: None,
        cookies: true,
        cache: true,
    });
    Ok(())
}

/// Pages outside the sidebar, such as that of a mini window, would go on writing in what is being
/// erased: they load again in the profile of their window.
fn evacuate(state: &mut State, profile: ProfileId) {
    let refuges: Vec<_> = state
        .windows
        .values()
        .filter_map(|window| {
            let refuge = StorageKind::Persistent(state.active_profile(window)?);
            let preview = window.preview.map(|preview| preview.tab);
            Some([window.mini_tab, preview].map(|tab| (tab, refuge)))
        })
        .flatten()
        .collect();
    let storage = StorageKind::Persistent(profile);
    for (tab, refuge) in refuges {
        let page = tab.and_then(|tab| state.pages.get_mut(&tab));
        if let Some(page) = page.filter(|page| page.storage == storage) {
            page.storage = refuge;
        }
    }
}
