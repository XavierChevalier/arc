//! Making a valid workspace of whatever a file contains.
//!
//! The lists of the profiles and spaces claim their items one after the other. An item is claimed
//! at most once, and only where it may live, so that nothing ends up in two places or in a loop of
//! folders. What nobody could claim is then put back in the first space rather than lost.

use super::placement::insert_at;
use super::saved::Saved;
use super::{
    ArchiveAfter, MAX_ARCHIVE, MAX_FAVORITES, MAX_FOLDER_DEPTH, MAX_PANES, Profile, Space,
    Workspace, ratios, spaces,
};
use crate::ids::{FolderId, IdSequence, ItemId, ProfileId, SplitId};
use crate::theme::SpaceTheme;
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::mem;

/// Ids come from a counter that starts at 1: a larger one is noise, and would exhaust the counter.
const MAX_ID: u64 = i64::MAX as u64;

impl From<Saved> for Workspace {
    fn from(saved: Saved) -> Self {
        let mut workspace = readable_parts(saved);
        workspace.complete_roots();
        Claims::over(&mut workspace).settle();
        workspace.repair_archive();
        let Workspace {
            folders, delivered, ..
        } = &mut workspace;
        delivered.retain(|id, _| folders.get(id).is_some_and(|folder| folder.feed.is_some()));
        workspace
    }
}

impl Workspace {
    /// Makes sure `ids` never hands out an id used here, even if both were saved apart.
    pub fn reserve_ids(&self, ids: &mut IdSequence) {
        let archived = self.archive.iter();
        let used = (self.profiles.iter().map(|profile| profile.id.0))
            .chain(self.spaces.iter().map(|space| space.id.0))
            .chain(self.tabs.keys().map(|id| id.0))
            .chain(self.folders.keys().map(|id| id.0))
            .chain(self.splits.keys().map(|id| id.0))
            .chain(archived.flat_map(|entry| [entry.tab.id.0, entry.space.0]));
        ids.skip_past(used.max().unwrap_or(0));
    }

    /// Guarantees a space, and a profile for each space. New ones have a blank name: there is
    /// nobody here to find one in the language of the user.
    fn complete_roots(&mut self) {
        let mut ids = IdSequence::default();
        self.reserve_ids(&mut ids);
        if self.spaces.is_empty() {
            let known_profile = self.profiles.first().map(|profile| profile.id);
            self.spaces.push(Space {
                id: ids.allocate(),
                name: String::new(),
                icon: spaces::DEFAULT_ICON.into(),
                theme: SpaceTheme::default(),
                profile: known_profile.unwrap_or_else(|| ids.allocate()),
                pinned: Vec::new(),
                today: Vec::new(),
            });
        }
        for space in &mut self.spaces {
            if space.theme.validate().is_err() {
                space.theme = space.theme.clone().normalized();
            }
            // Cookies are filed under the id of the profile: bringing it back under the same id
            // keeps the user signed in.
            if !self.profiles.iter().any(|known| known.id == space.profile) {
                self.profiles.push(unnamed_profile(space.profile));
            }
        }
    }

    fn repair_archive(&mut self) {
        let Self { archive, tabs, .. } = self;
        archive.retain(|entry| !tabs.contains_key(&entry.tab.id));
        archive.sort_by_key(|entry| Reverse(entry.archived_at));
        archive.truncate(MAX_ARCHIVE);
    }
}

/// The parts of the file, each id being used once.
fn readable_parts(mut saved: Saved) -> Workspace {
    saved.spaces.retain(|space| space.profile.0 <= MAX_ID);
    saved.archive.retain(|entry| entry.space.0 <= MAX_ID);
    let tabs = unique(saved.tabs, |tab| tab.id.0);
    let folders = unique(saved.folders, |folder| folder.id.0);
    let splits = unique(saved.splits, |split| split.id.0);
    Workspace {
        profiles: unique(saved.profiles, |profile| profile.id.0),
        spaces: unique(saved.spaces, |space| space.id.0),
        tabs: tabs.into_iter().map(|tab| (tab.id, tab)).collect(),
        folders: folders.into_iter().map(|f| (f.id, f)).collect(),
        splits: splits.into_iter().map(|s| (s.id, s)).collect(),
        archive: unique(saved.archive, |entry| entry.tab.id.0),
        delivered: saved
            .delivered
            .into_iter()
            .map(|entry| (entry.folder, entry.urls))
            .collect(),
    }
}

fn unique<T>(items: Vec<T>, id: impl Fn(&T) -> u64) -> Vec<T> {
    let mut seen = BTreeSet::new();
    items
        .into_iter()
        .filter(|item| id(item) <= MAX_ID && seen.insert(id(item)))
        .collect()
}

fn unnamed_profile(id: ProfileId) -> Profile {
    Profile {
        id,
        name: String::new(),
        favorites: Vec::new(),
        archive_after: ArchiveAfter::default(),
    }
}

/// Which items have found their place so far.
struct Claims<'a> {
    workspace: &'a mut Workspace,
    claimed: BTreeSet<ItemId>,
}

impl<'a> Claims<'a> {
    fn over(workspace: &'a mut Workspace) -> Self {
        Self {
            workspace,
            claimed: BTreeSet::new(),
        }
    }

    fn settle(mut self) {
        for at in 0..self.workspace.profiles.len() {
            let mut favorites = mem::take(&mut self.workspace.profiles[at].favorites);
            let mut room = MAX_FAVORITES;
            favorites.retain(|tab| {
                let accepted = room > 0 && self.claim((*tab).into(), 0).is_some();
                room -= usize::from(accepted);
                accepted
            });
            for tab in &favorites {
                self.workspace.mark_homes((*tab).into(), true);
            }
            self.workspace.profiles[at].favorites = favorites;
        }
        for at in 0..self.workspace.spaces.len() {
            let pinned = mem::take(&mut self.workspace.spaces[at].pinned);
            let mut today = mem::take(&mut self.workspace.spaces[at].today);
            today.retain(|item| !matches!(item, ItemId::Folder(_)));
            self.fill(at, pinned, today);
        }
        self.rescue();
    }

    /// Adds to a space the items that can still be claimed.
    fn fill(&mut self, space: usize, pinned: Vec<ItemId>, today: Vec<ItemId>) {
        for (items, kept) in [(pinned, true), (today, false)] {
            for item in items {
                if let Some(item) = self.claim(item, 0) {
                    self.workspace.mark_homes(item, kept);
                    let space = &mut self.workspace.spaces[space];
                    let list = if kept {
                        &mut space.pinned
                    } else {
                        &mut space.today
                    };
                    insert_at(list, usize::MAX, item);
                }
            }
        }
    }

    /// Gives an item its place, `depth` folders deep, and does the same for what it contains.
    /// Returns what should stand there: a split with one tab left is that tab.
    fn claim(&mut self, item: ItemId, depth: usize) -> Option<ItemId> {
        let is_allowed = match item {
            ItemId::Tab(id) => self.workspace.tabs.contains_key(&id),
            ItemId::Split(id) => self.workspace.splits.contains_key(&id),
            ItemId::Folder(id) => {
                depth < MAX_FOLDER_DEPTH && self.workspace.folders.contains_key(&id)
            }
        };
        if !is_allowed || !self.claimed.insert(item) {
            return None;
        }
        match item {
            ItemId::Tab(_) => Some(item),
            ItemId::Split(id) => self.claim_panes(id),
            ItemId::Folder(id) => {
                self.claim_children(id, depth);
                Some(item)
            }
        }
    }

    fn claim_children(&mut self, id: FolderId, depth: usize) {
        let folder = self.workspace.folders.get_mut(&id);
        let children = folder.map_or_else(Vec::new, |folder| mem::take(&mut folder.children));
        let children = children
            .into_iter()
            .filter_map(|child| self.claim(child, depth + 1))
            .collect();
        if let Some(folder) = self.workspace.folders.get_mut(&id) {
            folder.children = children;
        }
    }

    fn claim_panes(&mut self, id: SplitId) -> Option<ItemId> {
        let mut split = self.workspace.splits.remove(&id)?;
        if split.ratios.len() != split.panes.len() {
            split.ratios = ratios::equal(split.panes.len());
        }
        let (panes, sizes): (Vec<_>, Vec<_>) = mem::take(&mut split.panes)
            .into_iter()
            .zip(mem::take(&mut split.ratios))
            .filter(|(pane, _)| self.claim((*pane).into(), 0).is_some())
            .take(MAX_PANES)
            .unzip();
        if let [] | [_] = panes[..] {
            return panes.first().copied().map(Into::into);
        }
        split.panes = panes;
        split.ratios = if ratios::are_valid(&sizes) {
            sizes
        } else {
            ratios::fitted(&sizes)
        };
        self.workspace.splits.insert(id, split);
        Some(id.into())
    }

    /// Puts the items nobody claimed in the first space. The outermost folders go first, to keep
    /// their content together; those that remain contain each other in a loop.
    fn rescue(&mut self) {
        let unclaimed = |id: &FolderId, claims: &Self| !claims.claimed.contains(&(*id).into());
        let folders: Vec<FolderId> = self.workspace.folders.keys().copied().collect();
        let lost: Vec<FolderId> = folders
            .into_iter()
            .filter(|id| unclaimed(id, self))
            .collect();
        let nested: BTreeSet<ItemId> = lost
            .iter()
            .filter_map(|id| self.workspace.folders.get(id))
            .flat_map(|folder| folder.children.iter().copied())
            .collect();
        let (inner, outer): (Vec<ItemId>, Vec<ItemId>) = lost
            .into_iter()
            .map(ItemId::from)
            .partition(|folder| nested.contains(folder));
        self.fill(0, outer, Vec::new());
        self.fill(0, inner, Vec::new());

        let splits: Vec<ItemId> = self
            .workspace
            .splits
            .keys()
            .map(|id| (*id).into())
            .collect();
        self.rescue_rows(splits);
        let tabs: Vec<ItemId> = self.workspace.tabs.keys().map(|id| (*id).into()).collect();
        self.rescue_rows(tabs);
    }

    /// A home address tells that a tab was kept.
    fn rescue_rows(&mut self, rows: Vec<ItemId>) {
        let was_kept = |row: &ItemId| {
            let tabs = self.workspace.tabs_in(*row);
            tabs.iter()
                .filter_map(|tab| self.workspace.tab(*tab))
                .any(|tab| tab.home_url.is_some())
        };
        let (pinned, today) = rows
            .into_iter()
            .filter(|row| !self.claimed.contains(row))
            .partition(was_kept);
        self.fill(0, pinned, today);
    }
}
