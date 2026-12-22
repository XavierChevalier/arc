//! Spaces and profiles. Creating and changing them is about what the user keeps, wherever the
//! command comes from: a private window has a space of its own, which nobody edits.

mod deletion;
mod editor;
mod names;
mod profiles;
mod switching;

pub(crate) use editor::{unused_icon, unused_theme};
pub(crate) use names::unused_name;

use crate::core::Context;
use crate::features::sidebar::Renaming;
use solstice_domain::ids::{ProfileId, SpaceId};
use solstice_domain::theme::SpaceTheme;
use solstice_domain::workspace::{ArchiveAfter, SpaceUpdate};

#[derive(Clone, Debug, PartialEq)]
pub enum SpaceCommand {
    Switch(SpaceId),
    /// Neighbours in the horizon; stops at both ends.
    Next,
    Previous,
    /// The fingers moved by this many pixels; positive goes to the next space.
    Swipe(f32),
    /// The fingers left at this speed, in pixels per second.
    EndSwipe(f32),
    StartCreating,
    StartEditing(SpaceId),
    /// Changes the draft of the open editor. The window shows its colours at once.
    Draft(Box<SpaceDraft>),
    SaveDraft,
    CancelDraft,
    Rename {
        space: SpaceId,
        name: String,
    },
    /// Changes its colours at once, without the editor.
    Paint {
        space: SpaceId,
        theme: SpaceTheme,
    },
    Move {
        space: SpaceId,
        index: usize,
    },
    /// Asks for confirmation when the space holds tabs.
    Delete(SpaceId),
    /// The user agreed.
    DeleteConfirmed(SpaceId),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProfileCommand {
    /// A blank name gets a suggested one.
    Create {
        name: String,
    },
    Rename {
        profile: ProfileId,
        name: String,
    },
    SetArchiveAfter {
        profile: ProfileId,
        after: ArchiveAfter,
    },
    Move {
        profile: ProfileId,
        index: usize,
    },
    /// Asks for confirmation: cookies and passwords go away with the profile.
    Delete(ProfileId),
    /// The user agreed.
    DeleteConfirmed(ProfileId),
}

/// The space being created or changed.
#[derive(Clone, Debug, PartialEq)]
pub struct SpaceDraft {
    /// `None` while creating.
    pub space: Option<SpaceId>,
    pub name: String,
    pub icon: String,
    pub theme: SpaceTheme,
    pub profile: ProfileId,
    /// The name of a profile to create with the space, instead of using `profile`. A blank one is
    /// replaced by a suggestion.
    pub new_profile: Option<String>,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: SpaceCommand) {
    match command {
        SpaceCommand::Switch(space) => switching::switch(ctx, space),
        SpaceCommand::Next => switching::step(ctx, 1),
        SpaceCommand::Previous => switching::step(ctx, -1),
        SpaceCommand::Swipe(distance) => switching::swipe(ctx, distance),
        SpaceCommand::EndSwipe(velocity) => switching::end_swipe(ctx, velocity),
        SpaceCommand::StartCreating => editor::start_creating(ctx),
        SpaceCommand::StartEditing(space) => editor::start_editing(ctx, space),
        SpaceCommand::Draft(draft) => editor::change(ctx, *draft),
        SpaceCommand::SaveDraft => editor::save(ctx),
        SpaceCommand::CancelDraft => editor::cancel(ctx),
        SpaceCommand::Rename { space, name } => rename(ctx, space, name),
        SpaceCommand::Paint { space, theme } => {
            let update = SpaceUpdate {
                theme: Some(theme),
                ..SpaceUpdate::default()
            };
            // Painting a space that just left changes nothing.
            let _ = ctx.state.workspace.update_space(space, update);
        }
        SpaceCommand::Move { space, index } => {
            // Moving a space that just left changes nothing.
            let _ = ctx.state.workspace.move_space(space, index);
        }
        SpaceCommand::Delete(space) => deletion::ask(ctx, space),
        SpaceCommand::DeleteConfirmed(space) => deletion::delete(ctx, space),
    }
}

pub(crate) fn handle_profile(ctx: &mut Context<'_>, command: ProfileCommand) {
    profiles::handle(ctx, command);
}

fn rename(ctx: &mut Context<'_>, space: SpaceId, name: String) {
    let update = SpaceUpdate {
        name: Some(name),
        ..SpaceUpdate::default()
    };
    if let Err(error) = ctx.state.workspace.update_space(space, update) {
        ctx.explain(&error);
    }
    if let Some(window) = ctx.window_mut()
        && window.sidebar.renaming == Some(Renaming::Space(space))
    {
        window.sidebar.stop_renaming();
    }
}
