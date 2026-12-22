//! Tabs shown side by side.

use super::placement::{insert_at, reorder};
use super::{Container, MAX_PANES, Split, SplitAxis, SplitSide, Workspace, WorkspaceError, ratios};
use crate::ids::{IdSequence, ItemId, SplitId, TabId};

impl Workspace {
    /// Shows a tab next to a target, on the given side of it, and returns the split.
    ///
    /// The target is a tab, or a split to take one more tab at that end. A tab that is in a split
    /// already stands for its split: the new pane goes right next to it. A split has a single
    /// axis, so a side that needs the other one turns the whole split. The tab leaves its previous
    /// place; a pane of the same split merely changes position.
    pub fn split_with(
        &mut self,
        ids: &mut IdSequence,
        target: impl Into<ItemId>,
        tab: TabId,
        side: SplitSide,
    ) -> Result<SplitId, WorkspaceError> {
        let target = target.into();
        self.place_of(tab.into())?;
        let (container, position) = self.place_of(target)?;
        if target == tab.into() {
            return Err(WorkspaceError::SplitWithItself);
        }
        let (split, index) = match (target, container) {
            (ItemId::Folder(_), _) => return Err(WorkspaceError::FolderInSplit),
            (_, Container::Favorites(_)) => return Err(WorkspaceError::FavoritesHoldTabsOnly),
            (_, Container::Split(split)) if side.is_leading() => (split, position),
            (_, Container::Split(split)) => (split, position + 1),
            (ItemId::Tab(target), _) => return Ok(self.pair(ids.allocate(), target, tab, side)),
            (ItemId::Split(split), _) => (split, if side.is_leading() { 0 } else { usize::MAX }),
        };
        self.add_pane(split, tab, index)?;
        self.split_mut(split)?.axis = side.axis();
        Ok(split)
    }

    /// Replaces a tab by a split of itself and another one.
    fn pair(&mut self, id: SplitId, target: TabId, tab: TabId, side: SplitSide) -> SplitId {
        self.detach(tab.into());
        let panes = if side.is_leading() {
            vec![tab, target]
        } else {
            vec![target, tab]
        };
        self.replace(target.into(), &[id.into()]);
        self.splits.insert(
            id,
            Split {
                id,
                axis: side.axis(),
                ratios: ratios::equal(panes.len()),
                panes,
                custom_title: None,
            },
        );
        self.settle_homes(id.into());
        id
    }

    /// Adds a tab to a split, with a fair share of the room. A tab that is in this split already
    /// moves to that position.
    pub fn add_pane(
        &mut self,
        id: SplitId,
        tab: TabId,
        index: usize,
    ) -> Result<(), WorkspaceError> {
        self.place_of(tab.into())?;
        let split = self.require_split(id)?;
        if split.panes.contains(&tab) {
            return self.move_pane(tab, index);
        }
        if split.panes.len() >= MAX_PANES {
            return Err(WorkspaceError::SplitFull);
        }
        self.detach(tab.into());
        let split = self.split_mut(id)?;
        split.ratios = ratios::with_inserted(&split.ratios, index);
        insert_at(&mut split.panes, index, tab);
        self.settle_homes(tab.into());
        Ok(())
    }

    /// Takes a tab out of its split and puts it right after. Of a split of two, only the tabs
    /// remain.
    pub fn remove_pane(&mut self, tab: TabId) -> Result<(), WorkspaceError> {
        let (split, _) = self.pane(tab)?;
        let (container, index) = self.place_of(split.into())?;
        let destination = container
            .at(index + 1)
            .ok_or(WorkspaceError::NotInSplit(tab))?;
        self.detach(tab.into());
        self.attach(tab.into(), destination);
        Ok(())
    }

    /// Dissolves a split into its tabs, which take its place. Returns them.
    pub fn separate(&mut self, id: SplitId) -> Result<Vec<TabId>, WorkspaceError> {
        let panes = self.require_split(id)?.panes.clone();
        let rows: Vec<ItemId> = panes.iter().copied().map(Into::into).collect();
        self.replace(id.into(), &rows);
        self.splits.remove(&id);
        Ok(panes)
    }

    /// Drags the divider that follows pane number `divider` to a position along the axis of the
    /// split, from 0 to 1. Only the panes on both sides of it change, and none gets too thin.
    pub fn resize_divider(
        &mut self,
        id: SplitId,
        divider: usize,
        position: f32,
    ) -> Result<(), WorkspaceError> {
        let split = self.split_mut(id)?;
        split.ratios = ratios::with_divider(&split.ratios, divider, position)
            .ok_or(WorkspaceError::InvalidRatios)?;
        Ok(())
    }

    /// Sets every size at once. Only the proportions matter; panes that would be too thin get the
    /// minimum.
    pub fn set_ratios(&mut self, id: SplitId, sizes: &[f32]) -> Result<(), WorkspaceError> {
        let split = self.split_mut(id)?;
        let are_sizes = sizes.iter().all(|size| size.is_finite() && *size > 0.0);
        if sizes.len() != split.panes.len() || !are_sizes {
            return Err(WorkspaceError::InvalidRatios);
        }
        split.ratios = ratios::fitted(sizes);
        Ok(())
    }

    /// Turns a row into a column and back.
    pub fn toggle_axis(&mut self, id: SplitId) -> Result<SplitAxis, WorkspaceError> {
        let split = self.split_mut(id)?;
        split.axis = match split.axis {
            SplitAxis::Row => SplitAxis::Column,
            SplitAxis::Column => SplitAxis::Row,
        };
        Ok(split.axis)
    }

    /// Moves a pane inside its split. It keeps its size.
    pub fn move_pane(&mut self, tab: TabId, index: usize) -> Result<(), WorkspaceError> {
        let (id, from) = self.pane(tab)?;
        let split = self.split_mut(id)?;
        reorder(&mut split.panes, from, index);
        reorder(&mut split.ratios, from, index);
        Ok(())
    }

    /// Exchanges two tabs of a split. The sizes stay where they are.
    pub fn swap_panes(&mut self, first: TabId, second: TabId) -> Result<(), WorkspaceError> {
        let (id, one) = self.pane(first)?;
        let (other, two) = self.pane(second)?;
        if id != other {
            return Err(WorkspaceError::NotInSplit(second));
        }
        self.split_mut(id)?.panes.swap(one, two);
        Ok(())
    }

    /// The split showing a tab, and the position of the tab in it.
    fn pane(&self, tab: TabId) -> Result<(SplitId, usize), WorkspaceError> {
        match self.place_of(tab.into())? {
            (Container::Split(split), index) => Ok((split, index)),
            _ => Err(WorkspaceError::NotInSplit(tab)),
        }
    }
}
