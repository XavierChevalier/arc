//! The order in which the sidebar shows things.

use super::{Section, Workspace};
use crate::ids::{ItemId, SpaceId, TabId};

/// A line of the sidebar, under the favourites.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Row {
    pub item: ItemId,
    /// Number of folders it is shown in.
    pub depth: usize,
    pub section: Section,
}

impl Workspace {
    /// Every pinned item of a space then every item of the day, from top to bottom, folders being
    /// followed by their content even if they are collapsed.
    pub fn items_of(&self, space: SpaceId) -> Vec<ItemId> {
        let rows = self.rows(space, |_| Reveal::All);
        rows.into_iter().map(|row| row.item).collect()
    }

    /// What the sidebar lists for a space: a collapsed folder hides its content, except the active
    /// tab (or its split), which must never be out of sight.
    pub fn visible_rows(&self, space: SpaceId, active: Option<TabId>) -> Vec<Row> {
        let active = active.map(|tab| self.row_of(tab));
        self.rows(space, |collapsed| {
            if collapsed {
                Reveal::Only(active)
            } else {
                Reveal::All
            }
        })
    }

    /// Tabs and splits in the order of the sidebar, favourites first, without what collapsed
    /// folders hide: what "next tab" goes through.
    pub fn tab_order(&self, space: SpaceId, active: Option<TabId>) -> Vec<ItemId> {
        let favorites = self
            .space(space)
            .and_then(|space| self.profile(space.profile))
            .into_iter()
            .flat_map(|profile| profile.favorites.iter().copied().map(ItemId::from));
        let rows = self.visible_rows(space, active).into_iter();
        favorites
            .chain(rows.map(|row| row.item))
            .filter(|item| !matches!(item, ItemId::Folder(_)))
            .collect()
    }

    /// What follows the active tab, going back to the top after the last one. The first one if
    /// nothing is active there; `None` if the space shows no tab.
    pub fn next_tab(&self, space: SpaceId, active: Option<TabId>) -> Option<ItemId> {
        let order = self.tab_order(space, active);
        let next = self.position_of(&order, active).map_or(0, |at| at + 1);
        order.get(next).or_else(|| order.first()).copied()
    }

    /// What precedes the active tab, going back to the bottom after the first one.
    pub fn previous_tab(&self, space: SpaceId, active: Option<TabId>) -> Option<ItemId> {
        let order = self.tab_order(space, active);
        let previous = self
            .position_of(&order, active)
            .and_then(|at| at.checked_sub(1));
        previous
            .and_then(|at| order.get(at))
            .or_else(|| order.last())
            .copied()
    }

    /// The tab or split number `index`, from 0, as the user counts them from the top.
    pub fn nth_tab(&self, space: SpaceId, index: usize, active: Option<TabId>) -> Option<ItemId> {
        self.tab_order(space, active).get(index).copied()
    }

    /// Tabs of a space, panes and content of folders included, without the favourites.
    pub fn tab_count_of(&self, space: SpaceId) -> usize {
        self.space(space).map_or(0, |space| {
            let rows = space.pinned.iter().chain(&space.today);
            rows.map(|item| self.tabs_in(*item).len()).sum()
        })
    }

    fn position_of(&self, order: &[ItemId], active: Option<TabId>) -> Option<usize> {
        let active = self.row_of(active?);
        order.iter().position(|item| *item == active)
    }

    fn rows(&self, space: SpaceId, reveal: impl Fn(bool) -> Reveal) -> Vec<Row> {
        let mut rows = Vec::new();
        if let Some(space) = self.space(space) {
            for (items, section) in [
                (&space.pinned, Section::Pinned),
                (&space.today, Section::Today),
            ] {
                let mut walk = Walk {
                    workspace: self,
                    section,
                    reveal: &reveal,
                    rows: &mut rows,
                };
                walk.visit(items, 0, Reveal::All);
            }
        }
        rows
    }
}

/// How much of a list is shown.
#[derive(Clone, Copy)]
enum Reveal {
    All,
    Only(Option<ItemId>),
}

struct Walk<'a, F> {
    workspace: &'a Workspace,
    section: Section,
    /// What a folder shows of its content, given whether it is collapsed.
    reveal: &'a F,
    rows: &'a mut Vec<Row>,
}

impl<F: Fn(bool) -> Reveal> Walk<'_, F> {
    fn visit(&mut self, items: &[ItemId], depth: usize, shown: Reveal) {
        for item in items {
            let is_shown = match shown {
                Reveal::All => true,
                Reveal::Only(revealed) => revealed == Some(*item),
            };
            if is_shown {
                self.rows.push(Row {
                    item: *item,
                    depth,
                    section: self.section,
                });
            }
            if let ItemId::Folder(id) = item
                && let Some(folder) = self.workspace.folder(*id)
            {
                // Inside a collapsed folder nothing shows but the active item, right under it.
                let (depth, inner) = match shown {
                    Reveal::All => (depth + 1, (self.reveal)(folder.collapsed)),
                    Reveal::Only(_) => (depth, shown),
                };
                self.visit(&folder.children, depth, inner);
            }
        }
    }
}
