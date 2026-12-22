//! Putting away several items of the day at once.

use super::{ArchiveReason, Container, Space, Workspace, WorkspaceError};
use crate::ids::{ItemId, SpaceId, TabId};
use crate::time::Timestamp;

impl Workspace {
    /// Archives the items of the day of a space, except the rows of `kept`. Returns their tabs.
    pub fn clear_today(
        &mut self,
        space: SpaceId,
        kept: &[ItemId],
        now: Timestamp,
    ) -> Result<Vec<TabId>, WorkspaceError> {
        let kept: Vec<ItemId> = kept.iter().map(|item| self.row_of(*item)).collect();
        let mut rows = self.require_space(space)?.today.clone();
        rows.retain(|row| !kept.contains(row));
        Ok(self.put_away(rows, space, ArchiveReason::Cleared, now))
    }

    /// Closes every item of the day of the same space but this one. Returns their tabs.
    pub fn close_others(
        &mut self,
        item: impl Into<ItemId>,
        now: Timestamp,
    ) -> Result<Vec<TabId>, WorkspaceError> {
        let (space, mut rows, index) = self.day_around(item.into())?;
        rows.remove(index);
        Ok(self.put_away(rows, space, ArchiveReason::Closed, now))
    }

    /// Closes the items of the day listed under this one. Returns their tabs.
    pub fn close_below(
        &mut self,
        item: impl Into<ItemId>,
        now: Timestamp,
    ) -> Result<Vec<TabId>, WorkspaceError> {
        let (space, rows, index) = self.day_around(item.into())?;
        let below = rows[index + 1..].to_vec();
        Ok(self.put_away(below, space, ArchiveReason::Closed, now))
    }

    /// Archives the items of the day left idle for longer than their profile allows. Returns their
    /// tabs.
    ///
    /// `spared` lists what must stay whatever its age: the active items, the tabs that object to
    /// closing. A split lives as long as its most recently used pane, and is spared with any of
    /// them.
    pub fn expire(&mut self, spared: &[ItemId], now: Timestamp) -> Vec<TabId> {
        let mut expired = Vec::new();
        for (space, rows) in self.idle_by_space(spared, now) {
            expired.extend(self.put_away(rows, space, ArchiveReason::Expired, now));
        }
        expired
    }

    /// The rows that [`Self::expire`] would archive.
    pub fn idle_rows(&self, spared: &[ItemId], now: Timestamp) -> Vec<ItemId> {
        let idle = self.idle_by_space(spared, now).into_iter();
        idle.flat_map(|(_, rows)| rows).collect()
    }

    fn idle_by_space(&self, spared: &[ItemId], now: Timestamp) -> Vec<(SpaceId, Vec<ItemId>)> {
        let spared: Vec<ItemId> = spared.iter().map(|item| self.row_of(*item)).collect();
        let idle_in = |space: &Space| {
            let limit = self.profile(space.profile)?.archive_after.idle_limit()?;
            let is_idle = |row: &ItemId| !spared.contains(row) && self.idle_for(*row, now) > limit;
            let rows = space.today.iter().copied().filter(is_idle).collect();
            Some((space.id, rows))
        };
        self.spaces.iter().filter_map(idle_in).collect()
    }

    /// Milliseconds since any tab of the item was last used.
    fn idle_for(&self, item: ItemId, now: Timestamp) -> i64 {
        self.tabs_in(item)
            .into_iter()
            .filter_map(|id| Some(now.since(self.tab(id)?.last_active_at)))
            .min()
            .unwrap_or(0)
    }

    /// The space whose day holds this item, its rows, and the position of the item among them.
    fn day_around(&self, item: ItemId) -> Result<(SpaceId, Vec<ItemId>, usize), WorkspaceError> {
        match self.place_of(self.row_of(item))? {
            (Container::Today(id), index) => Ok((id, self.require_space(id)?.today.clone(), index)),
            _ => Err(WorkspaceError::NotInToday(item)),
        }
    }
}
