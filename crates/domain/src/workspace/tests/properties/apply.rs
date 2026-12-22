//! Turning a random step into a call.

use super::steps::{Arrangement, Disposal, Management, Place, Step};
use crate::feeds::FeedEntry;
use crate::time::HOUR;
use crate::workspace::tests::*;
use proptest::sample::Index;

/// Picks one of the existing ids, or one that does not exist if there is none.
fn pick<T: Copy + From<u64>>(index: Index, among: &[T]) -> T {
    if among.is_empty() {
        T::from(u64::MAX)
    } else {
        *index.get(among)
    }
}

impl World {
    /// Starts with a bit of everything, close to every limit, so that few random steps are enough
    /// to run into them.
    pub(super) fn furnished() -> Self {
        let mut world = Self::new();
        world.tabs::<{ MAX_FAVORITES - 1 }>(world.favorites());
        let mut folder = world.folder(world.pinned());
        world.follow(folder, true).unwrap();
        world.refresh(folder, &[1, 2, 3]).unwrap();
        for _ in 2..MAX_FOLDER_DEPTH {
            folder = world.folder(inside(folder));
            world.tab(inside(folder));
        }
        let panes: [TabId; 2] = world.tabs(world.pinned());
        world.split(&panes);
        let panes: [TabId; 3] = world.tabs(world.today());
        world.split(&panes);
        world.tab(world.today());
        let work = world.other_profile();
        world.other_space(work);
        world
    }

    pub(super) fn all_tabs(&self) -> Vec<TabId> {
        self.ws.tabs().map(|tab| tab.id).collect()
    }

    fn all_folders(&self) -> Vec<FolderId> {
        self.ws.folders().map(|folder| folder.id).collect()
    }

    fn all_splits(&self) -> Vec<SplitId> {
        self.ws.splits().map(|split| split.id).collect()
    }

    pub(super) fn pick_item(&self, index: Index) -> ItemId {
        let mut all = items(&self.all_tabs());
        all.extend(items(&self.all_folders()));
        all.extend(items(&self.all_splits()));
        if all.is_empty() {
            return TabId(u64::MAX).into();
        }
        *index.get(&all)
    }

    pub(super) fn pick_tab(&self, index: Index) -> TabId {
        pick(index, &self.all_tabs())
    }

    fn pick_pane(&self, index: Index) -> TabId {
        let panes: Vec<TabId> = self.ws.splits().flat_map(|s| s.panes.clone()).collect();
        pick(index, &panes)
    }

    fn pick_live_folder(&self, index: Index) -> FolderId {
        let folders = self.ws.folders().filter(|folder| folder.feed.is_some());
        pick(index, &folders.map(|folder| folder.id).collect::<Vec<_>>())
    }

    fn pick_folder(&self, index: Index) -> FolderId {
        pick(index, &self.all_folders())
    }

    fn pick_split(&self, index: Index) -> SplitId {
        pick(index, &self.all_splits())
    }

    fn pick_space(&self, index: Index) -> SpaceId {
        index.get(self.ws.spaces()).id
    }

    fn pick_profile(&self, index: Index) -> ProfileId {
        index.get(self.ws.profiles()).id
    }

    fn pick_archived(&self, index: Index) -> TabId {
        pick(index, &self.archived())
    }

    fn pick_place(&self, place: &Place) -> Destination {
        let index = place.index;
        let mut places = Vec::new();
        for space in self.ws.spaces().iter().map(|space| space.id) {
            places.push(Destination::Pinned { space, index });
            places.push(Destination::Today { space, index });
        }
        for profile in self.ws.profiles().iter().map(|profile| profile.id) {
            places.push(Destination::Favorites { profile, index });
        }
        for folder in self.all_folders() {
            places.push(Destination::Folder { folder, index });
        }
        *place.list.get(&places)
    }

    pub(super) fn apply(&mut self, step: &Step) -> Result<(), WorkspaceError> {
        self.now = self.now.plus(HOUR / 4);
        match step {
            Step::Insert(place) => {
                let destination = self.pick_place(place);
                let tab = Tab::new(self.ids.allocate(), "https://a.test/", self.now);
                self.ws.insert_tab(tab, destination)
            }
            Step::Arrange(arrangement) => self.arrange(arrangement),
            Step::PutAway(disposal) => self.put_away(disposal),
            Step::Manage(management) => self.manage(management),
        }
    }

    fn arrange(&mut self, arrangement: &Arrangement) -> Result<(), WorkspaceError> {
        use Arrangement as A;
        let shown = self.ws.spaces()[0].id;
        match arrangement {
            A::Move(item, to) => self
                .ws
                .move_item(self.pick_item(*item), self.pick_place(to)),
            A::TogglePin(item) => self.ws.toggle_pin(self.pick_item(*item), shown),
            A::ToggleFavorite(tab) => self.ws.toggle_favorite(self.pick_tab(*tab), shown),
            A::CreateFolder(place) => {
                let destination = self.pick_place(place);
                let ids = &mut self.ids;
                self.ws.create_folder(ids, "Folder", destination).map(drop)
            }
            A::Wrap(selection) => {
                let selection: Vec<_> = selection.iter().map(|i| self.pick_item(*i)).collect();
                let ids = &mut self.ids;
                self.ws.wrap_in_folder(ids, "Folder", &selection).map(drop)
            }
            A::Unwrap(folder) => {
                let folder = self.pick_folder(*folder);
                self.ws
                    .delete_folder(folder, FolderContent::Keep, self.now)
                    .map(drop)
            }
            A::Split(target, tab, side) => {
                let (target, tab) = (self.pick_item(*target), self.pick_tab(*tab));
                self.ws
                    .split_with(&mut self.ids, target, tab, *side)
                    .map(drop)
            }
            A::AddPane(split, tab, at) => {
                let (split, tab) = (self.pick_split(*split), self.pick_tab(*tab));
                self.ws.add_pane(split, tab, *at)
            }
            A::RemovePane(tab) => self.ws.remove_pane(self.pick_pane(*tab)),
            A::Separate(split) => self.ws.separate(self.pick_split(*split)).map(drop),
            A::Resize(split, divider, to) => {
                let split = self.pick_split(*split);
                self.ws.resize_divider(split, *divider, *to)
            }
            A::SetRatios(split, sizes) => {
                let split = self.pick_split(*split);
                let panes = self.ws.tabs_in(split).len();
                self.ws.set_ratios(split, &sizes[..panes])
            }
            A::MovePane(tab, at) => self.ws.move_pane(self.pick_pane(*tab), *at),
            A::Reorder(order) => {
                let order: Vec<_> = order.iter().map(|i| self.pick_item(*i)).collect();
                self.ws.reorder_today(shown, &order)
            }
            A::Collapse(folder, on) => self.ws.set_collapsed(self.pick_folder(*folder), *on),
            A::Navigate(tab) => self.ws.set_url(self.pick_tab(*tab), "https://b.test/"),
            A::ResetHome(tab) => self.ws.reset_home(self.pick_tab(*tab)).map(drop),
        }
    }

    fn put_away(&mut self, disposal: &Disposal) -> Result<(), WorkspaceError> {
        use Disposal as D;
        let shown = self.ws.spaces()[0].id;
        let now = self.now;
        match disposal {
            D::Close(item) => self.ws.close(self.pick_item(*item), now).map(drop),
            D::Archive(item) => {
                let item = self.pick_item(*item);
                self.ws
                    .archive_item(item, ArchiveReason::Closed, now)
                    .map(drop)
            }
            D::Remove(item) => self.ws.remove(self.pick_item(*item)).map(drop),
            D::CloseOthers(item) => self.ws.close_others(self.pick_item(*item), now).map(drop),
            D::CloseBelow(item) => self.ws.close_below(self.pick_item(*item), now).map(drop),
            D::Clear(keep) => {
                let kept: Vec<_> = keep.iter().map(|index| self.pick_item(*index)).collect();
                self.ws.clear_today(shown, &kept, now).map(drop)
            }
            D::Expire(spared, hours) => {
                let spared = self.pick_item(*spared);
                let row = self.ws.row_of(spared);
                let existed = self.ws.locate(row).is_some();
                self.later(hours * HOUR);
                self.ws.expire(&[spared], self.now);
                assert_eq!(self.ws.locate(row).is_some(), existed);
                Ok(())
            }
            D::DeleteFolder(folder) => {
                let folder = self.pick_folder(*folder);
                self.ws
                    .delete_folder(folder, FolderContent::Archive, now)
                    .map(drop)
            }
            D::Restore(tab) => {
                let tab = self.pick_archived(*tab);
                self.ws.restore(tab, shown, now).map(drop)
            }
            D::Reopen => self.ws.reopen_last_closed(shown, now).map(drop),
            D::Forget(tab) => self.ws.remove_from_archive(self.pick_archived(*tab)),
        }
    }

    fn manage(&mut self, management: &Management) -> Result<(), WorkspaceError> {
        use Management as M;
        match management {
            M::Duplicate(item) => {
                let item = self.pick_item(*item);
                self.ws.duplicate(item, &mut self.ids, self.now).map(drop)
            }
            M::CreateSpace(profile) => {
                self.other_space(self.pick_profile(*profile));
                Ok(())
            }
            M::DeleteSpace(space) => {
                let space = self.pick_space(*space);
                self.ws.delete_space(space, self.now).map(drop)
            }
            M::MoveSpace(space, at) => self.ws.move_space(self.pick_space(*space), *at),
            M::ChangeProfile(space, profile) => {
                let update = SpaceUpdate {
                    profile: Some(self.pick_profile(*profile)),
                    ..SpaceUpdate::default()
                };
                self.ws.update_space(self.pick_space(*space), update)
            }
            M::CreateProfile => {
                self.other_profile();
                Ok(())
            }
            M::DeleteProfile(profile) => {
                let profile = self.pick_profile(*profile);
                self.ws.delete_profile(profile, self.now).map(drop)
            }
            M::Follow(folder, on) => self.follow(self.pick_folder(*folder), *on),
            M::Refresh(folder, entries) => self.refresh(self.pick_live_folder(*folder), entries),
        }
    }

    fn follow(&mut self, folder: FolderId, on: bool) -> Result<(), WorkspaceError> {
        let feed = on.then(|| FeedSource {
            url: "https://news.test/feed".into(),
            refresh_minutes: 30,
        });
        self.ws.set_feed(folder, feed)
    }

    fn refresh(&mut self, folder: FolderId, entries: &[u8]) -> Result<(), WorkspaceError> {
        let entries: Vec<_> = entries
            .iter()
            .map(|n| FeedEntry {
                title: n.to_string(),
                url: format!("https://news.test/{n}"),
            })
            .collect();
        self.ws
            .sync_live_folder(&mut self.ids, folder, &entries, self.now)
            .map(drop)
    }
}
