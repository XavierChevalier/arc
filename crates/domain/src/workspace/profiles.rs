//! Identities.

use super::placement::{clean_name, reorder};
use super::{ArchiveAfter, ArchiveReason, Profile, Workspace, WorkspaceError};
use crate::ids::{IdSequence, ProfileId, SpaceId, TabId};
use crate::time::Timestamp;

/// Changes to a profile; what is `None` stays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfileUpdate {
    pub name: Option<String>,
    pub archive_after: Option<ArchiveAfter>,
}

impl Workspace {
    /// Adds a profile after the others.
    pub fn create_profile(
        &mut self,
        ids: &mut IdSequence,
        name: &str,
        archive_after: ArchiveAfter,
    ) -> Result<ProfileId, WorkspaceError> {
        let name = clean_name(name)?;
        let id = ids.allocate();
        self.profiles.push(Profile {
            id,
            name,
            favorites: Vec::new(),
            archive_after,
        });
        Ok(id)
    }

    pub fn update_profile(
        &mut self,
        id: ProfileId,
        update: ProfileUpdate,
    ) -> Result<(), WorkspaceError> {
        let name = update.name.map(|name| clean_name(&name)).transpose()?;
        let profile = self.profile_mut(id)?;
        if let Some(name) = name {
            profile.name = name;
        }
        if let Some(archive_after) = update.archive_after {
            profile.archive_after = archive_after;
        }
        Ok(())
    }

    pub fn move_profile(&mut self, id: ProfileId, index: usize) -> Result<(), WorkspaceError> {
        self.require_profile(id)?;
        if let Some(from) = self.profiles.iter().position(|profile| profile.id == id) {
            reorder(&mut self.profiles, from, index);
        }
        Ok(())
    }

    /// Deletes a profile no space uses, which also protects the last one. Its favourites are
    /// archived and returned.
    pub fn delete_profile(
        &mut self,
        id: ProfileId,
        now: Timestamp,
    ) -> Result<Vec<TabId>, WorkspaceError> {
        let favorites = self.require_profile(id)?.favorites.clone();
        if self.spaces.iter().any(|space| space.profile == id) {
            return Err(WorkspaceError::ProfileInUse(id));
        }
        let space = self.space_for(id);
        let rows = favorites.into_iter().map(Into::into).collect();
        let archived = self.put_away(rows, space, ArchiveReason::Cleared, now);
        self.profiles.retain(|profile| profile.id != id);
        Ok(archived)
    }

    /// The space a favourite is archived under: the first one that shows it, else the first one.
    pub(super) fn space_for(&self, profile: ProfileId) -> SpaceId {
        self.spaces
            .iter()
            .find(|space| space.profile == profile)
            .or_else(|| self.spaces.first())
            .map_or(SpaceId(0), |space| space.id)
    }
}
