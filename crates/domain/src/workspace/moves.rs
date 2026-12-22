//! Moving items around the sidebar.

use super::{Destination, Section, Workspace, WorkspaceError};
use crate::ids::{ItemId, SpaceId, TabId};
use std::collections::BTreeMap;

impl Workspace {
    /// Moves an item, with all it contains.
    ///
    /// Joining the pinned items or the favourites gives tabs a home, their current address, unless
    /// they had one; joining the items of the day clears it. A folder is refused there rather than
    /// flattened: a slip of the pointer must not undo the user's sorting. A tab taken out of a
    /// split of two leaves the other tab in place of the split.
    ///
    /// Moving to a space or favourites of another profile changes the storage of the pages: compare
    /// [`Location::profile`](super::Location) before and after to know whether to reload them.
    pub fn move_item(
        &mut self,
        item: impl Into<ItemId>,
        destination: Destination,
    ) -> Result<(), WorkspaceError> {
        let item = item.into();
        let (container, position) = self.place_of(item)?;
        self.check_destination(item, destination)?;
        self.detach(item);
        let index = destination.index();
        let shifted = container == destination.container() && position < index;
        let index = if shifted { index - 1 } else { index };
        if let Some(destination) = destination.container().at(index) {
            self.attach(item, destination);
        }
        Ok(())
    }

    /// Puts items of the day of a space in this order, in the places they take together. The others
    /// do not move, and the ones that are not directly there any more are not fetched.
    pub fn reorder_today(
        &mut self,
        space: SpaceId,
        order: &[ItemId],
    ) -> Result<(), WorkspaceError> {
        let today = &mut self.space_mut(space)?.today;
        let ranks: BTreeMap<ItemId, usize> = order.iter().copied().zip(0..).collect();
        let mut listed: Vec<ItemId> = today.clone();
        listed.retain(|item| ranks.contains_key(item));
        listed.sort_by_key(|item| ranks.get(item));
        let places = today.iter_mut().filter(|item| ranks.contains_key(item));
        for (place, item) in places.zip(listed) {
            *place = item;
        }
        Ok(())
    }

    /// Pins the row of an item, after the other pinned ones, or sends a pinned one to the top of
    /// the day. `space` is where a favourite goes, since it belongs to none.
    pub fn toggle_pin(
        &mut self,
        item: impl Into<ItemId>,
        space: SpaceId,
    ) -> Result<(), WorkspaceError> {
        let row = self.row_of(item);
        let location = self.locate(row).ok_or(WorkspaceError::UnknownItem(row))?;
        let space = location.space.unwrap_or(space);
        let destination = match location.section {
            Section::Pinned => Destination::Today { space, index: 0 },
            Section::Favorites | Section::Today => Destination::Pinned {
                space,
                index: usize::MAX,
            },
        };
        self.move_item(row, destination)
    }

    /// Makes a tab a favourite of its profile, after the others, or sends a favourite to the top
    /// of the day of `space`.
    pub fn toggle_favorite(&mut self, tab: TabId, space: SpaceId) -> Result<(), WorkspaceError> {
        let location = self
            .locate(tab)
            .ok_or(WorkspaceError::UnknownItem(tab.into()))?;
        let destination = match location.section {
            Section::Favorites => Destination::Today { space, index: 0 },
            Section::Pinned | Section::Today => Destination::Favorites {
                profile: location.profile,
                index: usize::MAX,
            },
        };
        self.move_item(tab, destination)
    }
}
