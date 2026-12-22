//! A browser in use, and what can be picked in it.

use super::promises;
use solstice_application::effect::{FileRequest, SystemRequest};
use solstice_application::event::WindowEvent;
use solstice_application::features::downloads::DownloadCommand;
use solstice_application::features::prompts::{Answer, PromptCommand};
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{EngineEvent, RequestId};
use solstice_application::ports::system::{AskId, FetchPurpose, SystemEvent};
use solstice_application::state::{LivePage, State, Window, WindowKind};
use solstice_application::{Command, Documents, Effect, Event};
use solstice_domain::ids::{DownloadId, FolderId, ItemId, ProfileId, SpaceId, SplitId, TabId};
use solstice_domain::page::Disposition;
use solstice_domain::shortcuts::{Platform, ids};
use solstice_domain::workspace::Workspace;
use solstice_testkit::browser::{Browser, START, boot_with};

/// In the address and the title of whatever is seen in private, and nowhere else.
pub(super) const SECRET: &str = "secret";

/// Two arbitrary numbers that choose among what exists.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pick(pub(super) usize, pub(super) usize);

impl Pick {
    pub(super) fn one_of<T: Copy>(self, choices: &[T]) -> Option<T> {
        let index = self.0.checked_rem(choices.len())?;
        choices.get(index).copied()
    }

    pub(super) const fn other(self) -> Self {
        Self(self.1, self.0)
    }
}

pub(super) struct World {
    pub(super) browser: Browser,
    /// Feeds asked for and not answered yet, with their address.
    pub(super) feeds: Vec<(AskId, String)>,
    /// Directories whose content is wanted.
    pub(super) directories: Vec<AskId>,
    questions: u64,
}

impl World {
    pub(super) fn new(platform: Platform, front: WindowKind) -> Self {
        let mut boot = boot_with(Documents::default());
        boot.environment.platform = platform;
        let mut browser = Browser::boot(boot, START);
        for index in 0..3 {
            browser.open_titled(&format!("https://site{index}.example/"), "Site");
        }
        let mut world = Self {
            browser,
            feeds: Vec::new(),
            directories: Vec::new(),
            questions: 0,
        };
        match front {
            WindowKind::Main => {}
            WindowKind::Mini => world.open(Disposition::MiniWindow),
            WindowKind::Private => {
                world.send(WindowCommand::NewPrivate);
                world.open(Disposition::NewTab);
                world.open(Disposition::NewTab);
            }
        }
        world
    }

    fn open(&mut self, disposition: Disposition) {
        let url = self.address(Pick(0, 0));
        self.send(TabCommand::Open { url, disposition });
    }

    pub(super) fn state(&self) -> &State {
        self.browser.state()
    }

    pub(super) fn window(&self) -> Option<&Window> {
        self.state().window(self.state().front_window()?)
    }

    pub(super) fn workspace(&self) -> &Workspace {
        let shown = self
            .window()
            .map(|window| self.state().workspace_of(window));
        shown.unwrap_or(&self.state().workspace)
    }

    /// From the front window. Without any, on macOS, the menu bar opens one.
    pub(super) fn send(&mut self, command: impl Into<Command>) {
        let Some(window) = self.window().map(|window| window.id) else {
            return self
                .browser
                .system(SystemEvent::MenuChosen(ids::NEW_WINDOW.into()));
        };
        self.browser.send_from(window, command);
    }

    /// Refuses what pages on screen ask, and closes what is open over the one in front. Tells
    /// whether there was something.
    pub(super) fn clear_the_screen(&mut self) -> bool {
        let mut had_something = false;
        while self.step_back() {
            had_something = true;
        }
        had_something
    }

    fn step_back(&mut self) -> bool {
        let before = promises::seen(&self.browser);
        let on_screen = self.state().placements();
        let mut prompts = self.state().prompts.iter();
        let prompt = prompts.find(|prompt| on_screen.contains_key(&prompt.tab));
        if let Some(prompt) = prompt.map(|prompt| prompt.id) {
            let answer = Answer::Refuse;
            self.send(PromptCommand { prompt, answer });
        } else {
            self.send(Command::Dismiss);
        }
        promises::seen(&self.browser) != before
    }

    pub(super) fn report(&mut self, fact: EngineEvent) {
        self.browser.report(fact);
    }

    /// What the browser asked for since the last time. Some of it is answered later. When it ended,
    /// the story goes on after another launch.
    pub(super) fn listen(&mut self) -> Vec<Effect> {
        let effects = self.browser.take_effects();
        for effect in &effects {
            match effect {
                Effect::System(SystemRequest::Fetch { ask, request })
                    if request.purpose == FetchPurpose::Feed =>
                {
                    self.feeds.push((*ask, request.url.clone()));
                }
                Effect::File(FileRequest::ListDirectory { ask, .. }) => self.directories.push(*ask),
                _ => {}
            }
        }
        if effects.contains(&Effect::Quit) {
            self.start_again();
        }
        effects
    }

    fn start_again(&mut self) {
        let mut boot = boot_with(self.browser.documents().clone());
        boot.environment = self.state().environment.clone();
        self.browser = Browser::boot(boot, self.browser.now());
        self.feeds.clear();
        self.directories.clear();
    }

    pub(super) fn window_event(&mut self, pick: Pick, event: WindowEvent) {
        let windows: Vec<_> = self.state().windows.keys().copied().collect();
        if let Some(window) = pick.one_of(&windows) {
            self.browser.handle(Event::Window(window, event));
        }
    }

    pub(super) fn question(&mut self) -> RequestId {
        self.questions += 1;
        RequestId(self.questions)
    }

    pub(super) fn download(&mut self) -> DownloadId {
        self.questions += 1;
        // Far from the identifiers the core gives.
        DownloadId(500_000 + self.questions)
    }

    /// A tab of the front window most of the time, else of another one, or that is gone.
    pub(super) fn tab(&self, pick: Pick) -> TabId {
        let mut tabs: Vec<TabId> = self.workspace().tabs().map(|tab| tab.id).collect();
        let others = [
            Some(&*self.state().workspace),
            self.state().private.as_ref(),
        ];
        let others = others.into_iter().flatten().flat_map(Workspace::tabs);
        tabs.extend(others.map(|tab| tab.id));
        tabs.extend(self.state().pages.keys());
        tabs.push(TabId(999_999));
        pick.one_of(&tabs).unwrap_or(TabId(999_999))
    }

    pub(super) fn page(&self, pick: Pick) -> TabId {
        let pages: Vec<TabId> = self.state().pages.keys().copied().collect();
        pick.one_of(&pages).unwrap_or(TabId(999_999))
    }

    pub(super) fn item(&self, pick: Pick) -> ItemId {
        let workspace = self.workspace();
        let folders = workspace.folders().map(|folder| folder.id.into());
        let splits = workspace.splits().map(|split| split.id.into());
        let tabs = workspace.tabs().map(|tab| tab.id.into());
        let items: Vec<ItemId> = folders.chain(splits).chain(tabs).collect();
        pick.one_of(&items).unwrap_or_else(|| TabId(999_999).into())
    }

    pub(super) fn space(&self, pick: Pick) -> SpaceId {
        let spaces = self.workspace().spaces().iter();
        let spaces: Vec<_> = spaces.map(|space| space.id).collect();
        pick.one_of(&spaces).unwrap_or(SpaceId(999_999))
    }

    pub(super) fn profile(&self, pick: Pick) -> ProfileId {
        let profiles = self.workspace().profiles().iter();
        let profiles: Vec<_> = profiles.map(|profile| profile.id).collect();
        pick.one_of(&profiles).unwrap_or(ProfileId(999_999))
    }

    pub(super) fn folder(&self, pick: Pick) -> FolderId {
        let folders: Vec<_> = self.workspace().folders().map(|it| it.id).collect();
        pick.one_of(&folders).unwrap_or(FolderId(999_999))
    }

    pub(super) fn split(&self, pick: Pick) -> SplitId {
        let splits: Vec<_> = self.workspace().splits().map(|it| it.id).collect();
        pick.one_of(&splits).unwrap_or(SplitId(999_999))
    }

    /// Somewhere the front window can go.
    pub(super) fn address(&self, pick: Pick) -> String {
        let is_private = |window: &Window| window.kind == WindowKind::Private;
        address(self.window().is_some_and(is_private), pick)
    }

    /// Somewhere a page can go.
    pub(super) fn address_from(&self, tab: TabId, pick: Pick) -> String {
        let page = self.state().page(tab);
        address(page.is_some_and(LivePage::is_private), pick)
    }

    pub(super) fn downloads(&self) -> Vec<DownloadId> {
        let downloads = self.state().downloads.iter();
        downloads.map(|download| download.id).collect()
    }

    pub(super) fn on_download(&mut self, pick: Pick, command: fn(DownloadId) -> DownloadCommand) {
        if let Some(download) = pick.one_of(&self.downloads()) {
            self.send(command(download));
        }
    }
}

fn address(is_private: bool, pick: Pick) -> String {
    let (site, page) = (pick.0 % 4, pick.1 % 3);
    if is_private {
        format!("https://{SECRET}{site}.example/{page}")
    } else {
        format!("https://site{site}.example/{page}")
    }
}
