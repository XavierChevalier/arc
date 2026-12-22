//! Spaces, and what they look like.

use super::placement::{clean_name, reorder};
use super::{ArchiveReason, Space, Workspace, WorkspaceError};
use crate::ids::{IdSequence, ProfileId, SpaceId, TabId};
use crate::theme::{Appearance, SpaceTheme, brand};
use crate::time::Timestamp;

pub(super) const DEFAULT_ICON: &str = "sun";
pub(super) const PRIVATE_ICON: &str = "moon";

/// Everything needed to create a space.
#[derive(Clone, Debug, PartialEq)]
pub struct NewSpace {
    pub name: String,
    pub icon: String,
    pub theme: SpaceTheme,
    pub profile: ProfileId,
}

/// Changes to a space; what is `None` stays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpaceUpdate {
    pub name: Option<String>,
    pub icon: Option<String>,
    pub theme: Option<SpaceTheme>,
    /// The open pages of the space must be reloaded: they change storage.
    pub profile: Option<ProfileId>,
}

/// Night, so that a private window is recognised at a glance.
pub(super) fn private_theme() -> SpaceTheme {
    SpaceTheme {
        colors: vec![brand::INK, brand::DUSK],
        angle: 180.0,
        intensity: 0.8,
        grain: 0.15,
        appearance: Appearance::Dark,
    }
}

impl Workspace {
    /// Adds an empty space after the others.
    pub fn create_space(
        &mut self,
        ids: &mut IdSequence,
        new: NewSpace,
    ) -> Result<SpaceId, WorkspaceError> {
        let name = clean_name(&new.name)?;
        self.require_profile(new.profile)?;
        let id = ids.allocate();
        self.spaces.push(Space {
            id,
            name,
            icon: new.icon,
            theme: new.theme.normalized(),
            profile: new.profile,
            pinned: Vec::new(),
            today: Vec::new(),
        });
        Ok(id)
    }

    pub fn update_space(&mut self, id: SpaceId, update: SpaceUpdate) -> Result<(), WorkspaceError> {
        let name = update.name.as_deref().map(clean_name).transpose()?;
        if let Some(profile) = update.profile {
            self.require_profile(profile)?;
        }
        let space = self.space_mut(id)?;
        if let Some(name) = name {
            space.name = name;
        }
        if let Some(icon) = update.icon {
            space.icon = icon;
        }
        if let Some(theme) = update.theme {
            space.theme = theme.normalized();
        }
        if let Some(profile) = update.profile {
            space.profile = profile;
        }
        Ok(())
    }

    pub fn move_space(&mut self, id: SpaceId, index: usize) -> Result<(), WorkspaceError> {
        self.require_space(id)?;
        if let Some(from) = self.spaces.iter().position(|space| space.id == id) {
            reorder(&mut self.spaces, from, index);
        }
        Ok(())
    }

    /// Deletes a space. Its tabs, pinned ones included, are archived and returned.
    pub fn delete_space(
        &mut self,
        id: SpaceId,
        now: Timestamp,
    ) -> Result<Vec<TabId>, WorkspaceError> {
        let space = self.require_space(id)?;
        let rows = [space.pinned.as_slice(), space.today.as_slice()].concat();
        if self.spaces.len() == 1 {
            return Err(WorkspaceError::LastSpace);
        }
        let archived = self.put_away(rows, id, ArchiveReason::Cleared, now);
        self.spaces.retain(|space| space.id != id);
        Ok(archived)
    }
}
