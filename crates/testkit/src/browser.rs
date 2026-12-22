//! A whole browser without a window, a network or a disk: the real core, facing an engine that
//! only remembers what it was told.
//!
//! ```
//! # use solstice_testkit::browser::Browser;
//! let mut browser = Browser::new();
//! let tab = browser.open("https://example.com/");
//! assert!(browser.engine().page(tab).unwrap().visible);
//! ```

#![expect(
    clippy::expect_used,
    reason = "a test that goes wrong should stop at once"
)]

mod engine;
mod words;

pub use engine::{FakeEngine, FakePage};
pub use words::TestWords;

use serde::Serialize;
use serde::de::DeserializeOwned;
use solstice_application::effect::{
    Document, FileRequest, HistoryRequest, SystemRequest, VaultRequest, WindowRequest,
};
use solstice_application::event::{StorageEvent, WindowEvent};
use solstice_application::features::tabs::TabCommand;
use solstice_application::internal_page::InternalPage;
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_application::ports::storage::DocumentKey;
use solstice_application::ports::system::{SystemEvent, SystemPreferences};
use solstice_application::state::{Environment, State, Window};
use solstice_application::{Boot, Command, Core, Documents, Effect, Event};
use solstice_domain::geometry::Size;
use solstice_domain::ids::{ItemId, TabId, WindowId};
use solstice_domain::page::{ConnectionSecurity, Disposition};
use solstice_domain::shortcuts::Platform;
use solstice_domain::time::Timestamp;

/// A Tuesday morning.
pub const START: Timestamp = Timestamp(1_760_000_000_000);
pub const WINDOW: Size = Size::new(1_280.0, 800.0);

#[derive(Debug)]
pub struct Browser {
    core: Core,
    now: Timestamp,
    engine: FakeEngine,
    documents: Documents,
    effects: Vec<Effect>,
}

impl Default for Browser {
    fn default() -> Self {
        Self::new()
    }
}

impl Browser {
    /// A new browser with an empty window: the welcome page was closed at once.
    pub fn new() -> Self {
        Self::with_documents(Documents::default())
    }

    /// The first launch, on the welcome page.
    pub fn first_launch() -> Self {
        Self::first_launch_with(boot_with(Documents::default()))
    }

    pub fn first_launch_with(boot: Boot) -> Self {
        Self::start(boot, START)
    }

    /// A launch with data already saved.
    pub fn with_documents(documents: Documents) -> Self {
        Self::boot(boot_with(documents), START)
    }

    /// The welcome page would be in the way of every test: it is closed when it opens.
    pub fn boot(boot: Boot, now: Timestamp) -> Self {
        let mut browser = Self::start(boot, now);
        browser.arrange(close_welcome_page);
        browser
    }

    fn start(boot: Boot, now: Timestamp) -> Self {
        let documents = boot.documents.clone();
        let (core, effects) = Core::new(boot, Box::new(TestWords), now);
        let mut browser = Self {
            core,
            now,
            engine: FakeEngine::default(),
            documents,
            effects: Vec::new(),
        };
        browser.perform(effects);
        browser
    }

    /// Ends the browser and starts it again with what was saved.
    #[must_use]
    pub fn relaunch(self) -> Self {
        Self::start(boot_with(self.documents), self.now)
    }

    pub fn state(&self) -> &State {
        self.core.state()
    }

    pub const fn engine(&self) -> &FakeEngine {
        &self.engine
    }

    /// What is on disk.
    pub const fn documents(&self) -> &Documents {
        &self.documents
    }

    pub const fn now(&self) -> Timestamp {
        self.now
    }

    /// The window used last.
    pub fn window_id(&self) -> WindowId {
        self.state().front_window().expect("a window is open")
    }

    pub fn window(&self) -> &Window {
        self.state()
            .window(self.window_id())
            .expect("the front window exists")
    }

    pub fn active_tab(&self) -> Option<TabId> {
        self.state().active_tab(self.window())
    }

    /// Sends a command from the front window.
    pub fn send(&mut self, command: impl Into<Command>) {
        let window = self.window_id();
        self.send_from(window, command);
    }

    pub fn send_from(&mut self, window: WindowId, command: impl Into<Command>) {
        self.handle(Event::Command(window, command.into()));
    }

    pub fn report(&mut self, fact: EngineEvent) {
        self.handle(Event::Engine(fact));
    }

    pub fn system(&mut self, fact: SystemEvent) {
        self.handle(Event::System(fact));
    }

    pub fn storage(&mut self, fact: StorageEvent) {
        self.handle(Event::Storage(fact));
    }

    pub fn handle(&mut self, event: Event) {
        let effects = self.core.handle(event, self.now);
        self.perform(effects);
    }

    /// Changes the state directly, to test a view in a situation that is long to reach.
    pub fn arrange(&mut self, change: impl FnOnce(&mut State)) {
        let effects = self.core.arrange(self.now, change);
        self.perform(effects);
    }

    /// Lets time pass, then ticks.
    pub fn advance(&mut self, millis: i64) {
        self.now = self.now.plus(millis);
        self.handle(Event::Tick);
    }

    /// Opens an address in a new tab, and has the engine load it.
    pub fn open(&mut self, url: &str) -> TabId {
        self.send(TabCommand::Open {
            url: url.into(),
            disposition: Disposition::NewTab,
        });
        let tab = self.active_tab().expect("the new tab is on screen");
        self.load(tab, url, "");
        tab
    }

    /// Opens a page with a title and leaves it on screen.
    pub fn open_titled(&mut self, url: &str, title: &str) -> TabId {
        let tab = self.open(url);
        self.report(EngineEvent::TitleChanged {
            tab,
            title: title.into(),
        });
        tab
    }

    /// What the engine says when a page arrives. A blank title is not reported.
    pub fn load(&mut self, tab: TabId, url: &str, title: &str) {
        let security = if url.starts_with("https:") {
            ConnectionSecurity::Secure
        } else {
            ConnectionSecurity::Insecure
        };
        self.report(EngineEvent::Navigated {
            tab,
            url: url.into(),
            in_page: false,
            security,
        });
        if !title.is_empty() {
            self.report(EngineEvent::TitleChanged {
                tab,
                title: title.into(),
            });
        }
        self.report(EngineEvent::LoadingChanged {
            tab,
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        });
    }

    pub fn activate(&mut self, item: impl Into<ItemId>) {
        self.send(TabCommand::Activate(item.into()));
    }

    /// The user typed something in a page: closing it will ask first.
    pub fn leave_unsaved(&mut self, tab: TabId) {
        self.engine.hold(tab);
    }

    /// Everything the core asked for since the last call, saves excepted.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// The requests to the system since the last call; other effects are dropped.
    pub fn take_system_requests(&mut self) -> Vec<SystemRequest> {
        self.take_only(|effect| match effect {
            Effect::System(request) => Some(request),
            _ => None,
        })
    }

    pub fn take_engine_requests(&mut self) -> Vec<EngineRequest> {
        self.take_only(|effect| match effect {
            Effect::Engine(request) => Some(request),
            _ => None,
        })
    }

    pub fn take_file_requests(&mut self) -> Vec<FileRequest> {
        self.take_only(|effect| match effect {
            Effect::File(request) => Some(request),
            _ => None,
        })
    }

    pub fn take_vault_requests(&mut self) -> Vec<VaultRequest> {
        self.take_only(|effect| match effect {
            Effect::Vault(request) => Some(request),
            _ => None,
        })
    }

    pub fn take_history_requests(&mut self) -> Vec<HistoryRequest> {
        self.take_only(|effect| match effect {
            Effect::History(request) => Some(request),
            _ => None,
        })
    }

    fn take_only<T>(&mut self, kind: impl FnMut(Effect) -> Option<T>) -> Vec<T> {
        self.take_effects().into_iter().filter_map(kind).collect()
    }

    /// What the outside world answers comes after all the effects of an event, as for real.
    fn perform(&mut self, effects: Vec<Effect>) {
        let mut answers = Vec::new();
        let mut has_forgotten = false;
        for effect in effects {
            match &effect {
                Effect::Save(document) => {
                    assert!(!has_forgotten, "this save keeps a copy of what was erased");
                    self.save((**document).clone());
                    continue;
                }
                Effect::ForgetPrevious(_) => has_forgotten = true,
                Effect::DeleteDocument(key) => self.delete(*key),
                Effect::Engine(request) => self.engine.obey(request.clone()),
                Effect::Window(window, request) => answers.extend(answer(*window, request)),
                _ => {}
            }
            self.effects.push(effect);
        }
        answers.extend(self.engine.take_facts().into_iter().map(Event::Engine));
        for event in answers {
            self.handle(event);
        }
    }

    fn save(&mut self, document: Document) {
        let saved = &mut self.documents;
        match document {
            Document::Workspace(workspace) => saved.workspace = Some(on_disk(&workspace)),
            Document::Settings(settings) => saved.settings = on_disk(&settings),
            Document::Tweaks(tweaks) => saved.tweaks = on_disk(&tweaks),
            Document::RoutingRules(rules) => saved.rules = on_disk(&rules),
            Document::Permissions(grants) => saved.grants = on_disk(&grants),
            Document::NeverSavePasswords(sites) => saved.never_save = on_disk(&sites),
            Document::Downloads(downloads) => saved.downloads = on_disk(&downloads),
            Document::Session(session) => saved.session = on_disk(&session),
            Document::Board(board) => {
                saved.boards.retain(|other| other.id != board.id);
                saved.boards.push(on_disk(&board));
            }
            Document::Note(note) => {
                saved.notes.retain(|other| other.id != note.id);
                saved.notes.push(on_disk(&note));
            }
        }
    }

    fn delete(&mut self, key: DocumentKey) {
        let saved = &mut self.documents;
        match key {
            DocumentKey::Board(id) => saved.boards.retain(|board| board.id != id),
            DocumentKey::Note(id) => saved.notes.retain(|note| note.id != id),
            _ => {}
        }
    }
}

/// The value as the next launch reads it. One that cannot be read back is lost: whatever a test
/// does, that must not happen.
fn on_disk<T: Serialize + DeserializeOwned>(value: &T) -> T {
    let written = serde_json::to_string(value).expect("a document can be written");
    serde_json::from_str(&written).expect("a document that was written can be read")
}

fn close_welcome_page(state: &mut State) {
    let mut tabs = state.workspace.tabs();
    let welcome = tabs.find(|tab| InternalPage::parse(&tab.url) == Some(InternalPage::Welcome));
    let Some(welcome) = welcome.map(|tab| tab.id) else {
        return;
    };
    drop(tabs);
    state
        .workspace
        .remove(welcome)
        .expect("the tab was just found");
    for window in state.windows.values_mut() {
        window.active.retain(|_, tab| *tab != welcome);
        window.recent.retain(|tab| *tab != welcome);
    }
}

/// Windows appear and come to the front at once.
fn answer(window: WindowId, request: &WindowRequest) -> Vec<Event> {
    let focused = Event::Window(window, WindowEvent::Focused(true));
    match request {
        WindowRequest::Open { .. } => {
            let (size, scale) = (WINDOW, 1.0);
            let resized = Event::Window(window, WindowEvent::Resized { size, scale });
            vec![resized, focused]
        }
        WindowRequest::Focus => vec![focused],
        _ => Vec::new(),
    }
}

/// A computer running Linux, in English and in light colours.
pub fn boot_with(documents: Documents) -> Boot {
    Boot {
        environment: Environment {
            platform: Platform::Linux,
            home: Some("/home/ada".into()),
            downloads: "/home/ada/Downloads".into(),
            version: "0.0.0".into(),
            engine_version: "100.0.0.0".into(),
        },
        system: SystemPreferences::default(),
        documents,
        recovered: false,
        addresses: Vec::new(),
    }
}
