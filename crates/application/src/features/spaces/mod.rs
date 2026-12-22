//! Spaces and profiles.

use crate::core::Context;
use solstice_domain::ids::{ProfileId, SpaceId};
use solstice_domain::theme::SpaceTheme;
use solstice_domain::workspace::ArchiveAfter;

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
    Move {
        space: SpaceId,
        index: usize,
    },
    /// Asks for confirmation when the space holds tabs.
    Delete(SpaceId),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProfileCommand {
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
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: SpaceCommand) {
    let _ = (ctx, command);
}

pub(crate) fn handle_profile(ctx: &mut Context<'_>, command: ProfileCommand) {
    let _ = (ctx, command);
}
