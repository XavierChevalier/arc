//! Putting back what left the sidebar, where it was and as it was.

use super::{Container, Destination, Folder, MAX_PANES, Split, Workspace, WorkspaceError, ratios};
use crate::ids::{ItemId, SpaceId, TabId};
use crate::time::Timestamp;
use std::collections::BTreeSet;

/// A row that left the sidebar: its place, and how its tabs were arranged. The tabs themselves are
/// in the archive, for as long as the user leaves them there.
#[derive(Clone, Debug, PartialEq)]
pub struct Departed {
    item: ItemId,
    container: Container,
    index: usize,
    /// What it came after: tells its place even if the list changed since.
    above: Option<ItemId>,
    space: SpaceId,
    splits: Vec<Split>,
    folders: Vec<Memory>,
}

/// A folder, and the entries its feed had brought.
#[derive(Clone, Debug, PartialEq)]
struct Memory {
    folder: Folder,
    delivered: Option<BTreeSet<String>>,
}

impl Workspace {
    /// The rows of `before` that are gone, from top to bottom. A folder or a split that left counts
    /// for all it held.
    pub fn departed_since(&self, before: &Self) -> Vec<Departed> {
        let mut departed = Vec::new();
        let mut look = |container, items: &[ItemId]| {
            self.look_for(before, container, items, &mut departed);
        };
        for profile in &before.profiles {
            let tabs: Vec<ItemId> = profile.favorites.iter().map(|tab| (*tab).into()).collect();
            look(Container::Favorites(profile.id), &tabs);
        }
        for space in &before.spaces {
            look(Container::Pinned(space.id), &space.pinned);
            look(Container::Today(space.id), &space.today);
        }
        departed
    }

    /// Goes into what is still there: something may have left it.
    fn look_for(
        &self,
        before: &Self,
        container: Container,
        items: &[ItemId],
        departed: &mut Vec<Departed>,
    ) {
        for (index, item) in items.iter().enumerate() {
            match (*item, self.holds(*item)) {
                (_, false) => {
                    let above = index.checked_sub(1).map(|above| items[above]);
                    departed.extend(before.remember(*item, container, index, above));
                }
                (ItemId::Tab(_), true) => {}
                (ItemId::Folder(id), true) => {
                    let children = before.folder(id).map(|folder| folder.children.as_slice());
                    let children = children.unwrap_or_default();
                    self.look_for(before, Container::Folder(id), children, departed);
                }
                (ItemId::Split(id), true) => {
                    let panes: Vec<ItemId> =
                        before.tabs_in(id).into_iter().map(Into::into).collect();
                    self.look_for(before, Container::Split(id), &panes, departed);
                }
            }
        }
    }

    fn holds(&self, item: ItemId) -> bool {
        match item {
            ItemId::Tab(id) => self.tabs.contains_key(&id),
            ItemId::Folder(id) => self.folders.contains_key(&id),
            ItemId::Split(id) => self.splits.contains_key(&id),
        }
    }

    fn remember(
        &self,
        item: ItemId,
        container: Container,
        index: usize,
        above: Option<ItemId>,
    ) -> Option<Departed> {
        let location = self.locate(item)?;
        let space = location
            .space
            .unwrap_or_else(|| self.space_for(location.profile));
        let mut departed = Departed {
            item,
            container,
            index,
            above,
            space,
            splits: Vec::new(),
            folders: Vec::new(),
        };
        self.shape_of(item, &mut departed);
        Some(departed)
    }

    fn shape_of(&self, item: ItemId, departed: &mut Departed) {
        match item {
            ItemId::Tab(_) => {}
            ItemId::Split(id) => departed.splits.extend(self.split(id).cloned()),
            ItemId::Folder(id) => {
                let Some(folder) = self.folder(id).cloned() else {
                    return;
                };
                let children = folder.children.clone();
                let delivered = self.delivered.get(&id).cloned();
                departed.folders.push(Memory { folder, delivered });
                for child in children {
                    self.shape_of(child, departed);
                }
            }
        }
    }

    /// Puts rows back in their place and in their shape. A tab that left the archive since is lost,
    /// or where the user put it: it stays there. A row whose place is gone goes to the top of the
    /// day of its space, or of `fallback` without it; a folder, to the top of the pinned items.
    pub fn bring_back(
        &mut self,
        rows: &[Departed],
        fallback: SpaceId,
        now: Timestamp,
    ) -> Result<(), WorkspaceError> {
        self.require_space(fallback)?;
        let mut astray = Vec::new();
        for row in rows {
            if let Some(item) = self.rebuild(row.item, row, now)
                && !self.put_back(item, row)
            {
                astray.push((item, row.space));
            }
        }
        // Each one goes to the top: the last one goes first.
        for (item, space) in astray.into_iter().rev() {
            let is_there = self.space(space).is_some();
            let (space, index) = (if is_there { space } else { fallback }, 0);
            let top = match item {
                ItemId::Folder(_) => Destination::Pinned { space, index },
                ItemId::Tab(_) | ItemId::Split(_) => Destination::Today { space, index },
            };
            self.attach(item, top);
        }
        Ok(())
    }

    /// Makes an item again from its tabs in the archive, in no list yet. `None` when nothing is
    /// left of it.
    fn rebuild(&mut self, item: ItemId, row: &Departed, now: Timestamp) -> Option<ItemId> {
        if self.holds(item) {
            return None;
        }
        match item {
            ItemId::Tab(tab) => self.unarchive(tab, now).ok()?,
            ItemId::Split(id) => {
                let split = row.splits.iter().find(|split| split.id == id)?;
                return self.rebuild_split(split, now);
            }
            ItemId::Folder(id) => {
                let memory = row.folders.iter().find(|memory| memory.folder.id == id)?;
                let children = memory.folder.children.iter();
                let folder = Folder {
                    children: children
                        .filter_map(|child| self.rebuild(*child, row, now))
                        .collect(),
                    ..memory.folder.clone()
                };
                self.folders.insert(id, folder);
                if let Some(delivered) = memory.delivered.clone() {
                    self.delivered.insert(id, delivered);
                }
            }
        }
        Some(item)
    }

    /// With the panes that are left; the last one is a tab like the others.
    fn rebuild_split(&mut self, split: &Split, now: Timestamp) -> Option<ItemId> {
        let panes = split
            .panes
            .iter()
            .copied()
            .zip(split.ratios.iter().copied());
        let (panes, sizes): (Vec<TabId>, Vec<f32>) = panes
            .filter(|(pane, _)| self.unarchive(*pane, now).is_ok())
            .unzip();
        if let [] | [_] = panes[..] {
            return panes.first().map(|pane| (*pane).into());
        }
        let ratios = if panes.len() == split.panes.len() {
            split.ratios.clone()
        } else {
            ratios::fitted(&sizes)
        };
        let split = Split {
            panes,
            ratios,
            ..split.clone()
        };
        let id = split.id;
        self.splits.insert(id, split);
        Some(id.into())
    }

    /// Tells whether the place of the row still takes it.
    fn put_back(&mut self, item: ItemId, row: &Departed) -> bool {
        let above = row.above.and_then(|above| self.find(above));
        let index = match above {
            Some((container, index)) if container == row.container => index + 1,
            _ => row.index,
        };
        match (row.container, item) {
            (Container::Split(id), ItemId::Tab(tab)) => {
                let has_room = self
                    .split(id)
                    .is_some_and(|split| split.panes.len() < MAX_PANES);
                if has_room {
                    self.insert_pane(id, tab, index);
                }
                has_room
            }
            (container, _) => {
                let place = container.at(index);
                let place = place.filter(|place| self.check_destination(item, *place).is_ok());
                if let Some(place) = place {
                    self.attach(item, place);
                }
                place.is_some()
            }
        }
    }
}
