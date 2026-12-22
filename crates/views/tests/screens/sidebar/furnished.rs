//! A browser somebody has been living in: spaces, favourites, folders, tabs.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use solstice_application::Documents;
use solstice_application::features::sidebar::Sidebar;
use solstice_application::features::tabs::TabCommand;
use solstice_application::ports::engine::StorageKind;
use solstice_application::state::LivePage;
use solstice_domain::ids::{FolderId, IdSequence, ItemId, SpaceId, SplitId, TabId};
use solstice_domain::page::{ConnectionSecurity, Page};
use solstice_domain::theme::{PRESETS, SpaceTheme};
use solstice_domain::workspace::{
    ArchiveAfter, Destination, NewSpace, SpaceUpdate, SplitSide, Tab, Workspace,
};
use solstice_testkit::browser::{Browser, START};
use solstice_ui::prelude::Role;
use solstice_ui::testing::{Query, role};

/// Opens the pages of some tabs as if they had been visited, and arranges each of them. They have
/// arrived: nothing turns on the screen unless `arrange` says so.
pub(crate) fn wake(browser: &mut Browser, tabs: &[TabId], arrange: impl Fn(&mut Page)) {
    let now = browser.now();
    browser.arrange(|state| {
        for tab in tabs {
            let tab = *tab;
            let known = state.workspace.tab(tab).unwrap();
            let storage = StorageKind::Persistent(state.workspace.profiles()[0].id);
            let live = LivePage::new(tab, known.url.clone(), storage, now);
            let live = state.pages.entry(tab).or_insert(live);
            live.page.security = ConnectionSecurity::Secure;
            live.page.loading = false;
            arrange(&mut live.page);
        }
    });
}

/// Builds a workspace, then a browser that opens on its first space.
pub(crate) struct Home {
    ids: IdSequence,
    pub workspace: Workspace,
}

impl Home {
    pub(crate) fn new() -> Self {
        let mut ids = IdSequence::default();
        let workspace = Workspace::new_default(&mut ids, "Personal", "Home");
        Self { ids, workspace }
    }

    pub(crate) fn space(&self) -> SpaceId {
        self.workspace.spaces()[0].id
    }

    pub(crate) fn theme(&mut self, space: SpaceId, preset: &str) -> &mut Self {
        let update = SpaceUpdate {
            theme: Some(theme(preset)),
            ..Default::default()
        };
        self.workspace.update_space(space, update).unwrap();
        self
    }

    pub(crate) fn add_space(&mut self, name: &str, icon: &str, preset: &str) -> SpaceId {
        let new = NewSpace {
            name: name.to_owned(),
            icon: icon.to_owned(),
            theme: theme(preset),
            profile: self.workspace.profiles()[0].id,
        };
        self.workspace.create_space(&mut self.ids, new).unwrap()
    }

    /// Puts some spaces in a profile of their own.
    pub(crate) fn add_profile(&mut self, name: &str, spaces: &[SpaceId]) {
        let after = ArchiveAfter::default();
        let profile = self.workspace.create_profile(&mut self.ids, name, after);
        let profile = profile.unwrap();
        for space in spaces {
            let update = SpaceUpdate {
                profile: Some(profile),
                ..Default::default()
            };
            self.workspace.update_space(*space, update).unwrap();
        }
    }

    pub(crate) fn tab(&mut self, destination: Destination, url: &str, title: &str) -> TabId {
        let tab = Tab {
            title: title.to_owned(),
            ..Tab::new(self.ids.allocate(), url, START)
        };
        let id = tab.id;
        self.workspace.insert_tab(tab, destination).unwrap();
        id
    }

    pub(crate) fn favorite(&mut self, url: &str, title: &str) -> TabId {
        let profile = self.workspace.profiles()[0].id;
        let index = usize::MAX;
        self.tab(Destination::Favorites { profile, index }, url, title)
    }

    pub(crate) fn pinned(&mut self, url: &str, title: &str) -> TabId {
        let (space, index) = (self.space(), usize::MAX);
        self.tab(Destination::Pinned { space, index }, url, title)
    }

    pub(crate) fn today(&mut self, url: &str, title: &str) -> TabId {
        let (space, index) = (self.space(), usize::MAX);
        self.tab(Destination::Today { space, index }, url, title)
    }

    pub(crate) fn folder(&mut self, name: &str) -> FolderId {
        let (space, index) = (self.space(), usize::MAX);
        let destination = Destination::Pinned { space, index };
        self.workspace
            .create_folder(&mut self.ids, name, destination)
            .unwrap()
    }

    pub(crate) fn filed(&mut self, folder: FolderId, url: &str, title: &str) -> TabId {
        let index = usize::MAX;
        self.tab(Destination::Folder { folder, index }, url, title)
    }

    pub(crate) fn split(&mut self, left: TabId, right: TabId) -> SplitId {
        self.workspace
            .split_with(&mut self.ids, ItemId::from(left), right, SplitSide::Right)
            .unwrap()
    }

    pub(crate) fn browser(&self) -> Browser {
        Browser::with_documents(Documents {
            workspace: Some(self.workspace.clone()),
            ..Documents::default()
        })
    }
}

/// Changes how the sidebar of the only window stands.
pub(crate) fn with_sidebar(mut browser: Browser, change: impl Fn(&mut Sidebar)) -> Browser {
    let window = browser.window_id();
    browser.arrange(|state| change(&mut state.windows.get_mut(&window).unwrap().sidebar));
    browser
}

pub(crate) fn theme(preset: &str) -> SpaceTheme {
    let preset = PRESETS.iter().find(|known| known.id == preset);
    preset.unwrap().theme()
}

/// A small sidebar whose every row is known. Pinned: Handbook, then a folder, Flats, that holds
/// Canal. Today: News, Map (asleep) and Talk, which is on screen.
pub(crate) struct Known {
    pub browser: Browser,
    pub space: SpaceId,
    pub handbook: TabId,
    pub flats: FolderId,
    pub canal: TabId,
    pub news: TabId,
    pub map: TabId,
    pub talk: TabId,
}

pub(crate) fn known() -> Known {
    known_in(Home::new())
}

pub(crate) fn known_in(mut home: Home) -> Known {
    let handbook = home.pinned("https://docs.example.org/", "Handbook");
    let flats = home.folder("Flats");
    let canal = home.filed(flats, "https://flats.example.com/12", "Canal");
    let news = home.today("https://news.example.com/", "News");
    let map = home.today("https://map.example.com/", "Map");
    let talk = home.today("https://talks.example.com/", "Talk");
    let mut browser = home.browser();
    browser.send(TabCommand::Activate(talk.into()));
    wake(&mut browser, &[handbook, canal, news, talk], |_| {});
    Known {
        browser,
        space: home.space(),
        handbook,
        flats,
        canal,
        news,
        map,
        talk,
    }
}

/// The row of a tab or of a folder.
pub(crate) fn row(title: &str) -> Query {
    role(Role::TreeItem).named(title)
}
