//! The loop: events go to the core, its effects to the world, and windows are drawn when what
//! they show has changed.

mod access;
mod areas;
mod drawing;
mod effects;
mod fitting;
mod focus;
mod input;
mod keys;
mod moving;
mod pages;
mod schedule;
mod view;

use crate::filters::{FilterNews, Filters};
use crate::host::{Engine, Host, HostError};
use crate::launch::Data;
use crate::pictures::{Finding, Gallery};
use crate::workers::{Answer, Answers, Files, Records, Safe};
use pages::PagePictures;
use schedule::Schedule;
use solstice_application::event::StorageEvent;
use solstice_application::ports::storage::{Documents as _, StorageError};
use solstice_application::ports::system::{AskId, Menu, SystemEvent, SystemPreferences};
use solstice_application::state::Environment;
use solstice_application::{Boot, Command, Core, Event, State};
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::shortcuts::Platform;
use solstice_platform::UserFolders;
use solstice_storage::{Directories, DiskCache, FileAssets, JsonDocuments, SqliteHistory, Vault};
use solstice_ui::{Fonts, Input, Time, Wake};
use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use view::WindowView;

/// Questions of the loop itself, such as icons, must not be mistaken for those of the core, which
/// counts from one.
const OWN_ASKS: u64 = 1 << 63;

/// What a browser starts with.
pub struct Outfit {
    pub directories: Directories,
    pub folders: UserFolders,
    pub data: Data,
    pub open_vault: Box<dyn Fn() -> Result<Vault, StorageError> + Send>,
    pub fonts: Fonts,
    pub preferences: SystemPreferences,
    /// Given on the command line.
    pub addresses: Vec<String>,
    /// Called from any thread to have [`Shell::turn`] called.
    pub wake: Arc<dyn Fn() + Send + Sync>,
}

impl fmt::Debug for Outfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Outfit")
            .field("directories", &self.directories)
            .finish_non_exhaustive()
    }
}

/// The running browser.
pub struct Shell {
    core: Core,
    engine: Box<dyn Engine>,
    windows: BTreeMap<WindowId, WindowView>,
    pages: PagePictures,
    /// The page Chromium gives the keyboard to.
    focused_page: Option<TabId>,
    gallery: Gallery,
    filters: Filters,
    fonts: Fonts,
    menus: Vec<Menu>,
    documents: JsonDocuments,
    records: Records,
    safe: Safe,
    files: Files,
    answers: Receiver<Answer>,
    /// Waiting for the core.
    events: VecDeque<Event>,
    schedule: Schedule,
    last_ask: u64,
    failure: Option<HostError>,
}

impl fmt::Debug for Shell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shell")
            .field("core", &self.core)
            .field("windows", &self.windows)
            .finish_non_exhaustive()
    }
}

impl Shell {
    /// Starts from what was saved, and opens the windows of the last session.
    ///
    /// # Errors
    /// When a thread cannot be started, or the directories cannot be used.
    pub fn start(
        outfit: Outfit,
        mut engine: Box<dyn Engine>,
        host: &mut dyn Host,
    ) -> io::Result<Self> {
        let now = host.now();
        let (answers, receiver) = Answers::new(outfit.wake);
        let assets = || FileAssets::open(outfit.directories.assets()).map_err(io::Error::other);
        let cache =
            DiskCache::open(outfit.directories.downloaded_files()).map_err(io::Error::other)?;
        // History first: opening it brings its file to the last version, for the icons too.
        let (records, trouble) = history(&outfit.directories)?;
        let records = Records::new(records, trouble.clone(), answers.clone())?;
        let (icons, _) = history(&outfit.directories)?;
        let gallery = Gallery::new(icons, assets()?, outfit.fonts.clone(), answers.clone(), now)?;
        engine.set_filter(Filters::built_in());
        let boot = Boot {
            environment: environment(&outfit.folders),
            system: outfit.preferences,
            documents: outfit.data.saved,
            recovered: outfit.data.recovered,
            started_over: outfit.data.started_over,
            history_trouble: trouble,
            addresses: outfit.addresses,
        };
        let words = Box::new(solstice_views::Catalogue);
        let (core, effects) = Core::new(boot, words, now);
        let mut shell = Self {
            core,
            engine,
            windows: BTreeMap::new(),
            pages: PagePictures::default(),
            focused_page: None,
            gallery,
            filters: Filters::new(cache, answers.clone())?,
            fonts: outfit.fonts,
            menus: Vec::new(),
            documents: outfit.data.documents,
            records,
            safe: Safe::new(
                outfit.directories.passwords(),
                outfit.open_vault,
                answers.clone(),
            )?,
            files: Files::new(
                assets()?,
                outfit.folders,
                outfit.directories.import_workshop(),
                answers,
            )?,
            answers: receiver,
            events: VecDeque::new(),
            schedule: Schedule::new(host.time()),
            last_ask: OWN_ASKS,
            failure: None,
        };
        for effect in effects {
            shell.perform(host, effect);
        }
        shell.settle(host);
        shell.check_filters(host);
        Ok(shell)
    }

    pub fn state(&self) -> &State {
        self.core.state()
    }

    /// Does everything that is due: call it when something woke the loop up, and at the time given
    /// by [`Self::next_turn`].
    pub fn turn(&mut self, host: &mut dyn Host) {
        self.tell_moves(host);
        self.notice_unseen(host);
        while let Ok(event) = host.system().events.try_recv() {
            self.hear_system(host, event);
        }
        while let Ok(answer) = self.answers.try_recv() {
            self.hear_answer(host, answer);
        }
        if self
            .schedule
            .take_engine_turn(host.time(), self.pages.any())
        {
            self.let_engine_work(host);
        }
        if self.schedule.take_tick(host.time()) {
            self.tick(host);
        }
        self.settle(host);
        self.stop_without_window(host);
    }

    /// An application outlives its windows on macOS, but not when it could not open one: nothing
    /// would say why there is none.
    fn stop_without_window(&mut self, host: &mut dyn Host) {
        if self.failure.is_none() {
            return;
        }
        if self.core.state().windows.is_empty() {
            host.quit();
        } else {
            // The others go on, and their end will be the choice of the user.
            self.failure = None;
        }
    }

    /// When to call [`Self::turn`] if nothing happens before.
    pub fn next_turn(&self) -> Wake {
        let windows = self.windows.values();
        windows
            .map(WindowView::next_turn)
            .fold(self.schedule.next(self.pages.any()), Wake::or_sooner)
    }

    /// The engine wants to work at this moment, whatever it asked before.
    pub fn engine_wants(&mut self, at: Time) {
        self.schedule.engine_wants(at);
    }

    /// Runs a command as if the user had asked for it in this window.
    pub fn command(&mut self, host: &mut dyn Host, window: WindowId, command: Command) {
        self.dispatch(host, Event::Command(window, command));
        self.settle(host);
    }

    /// Why the browser stops, when something went wrong.
    pub fn failure(&self) -> Option<&HostError> {
        self.failure.as_ref()
    }

    /// Waits until everything is on disk, then stops Chromium.
    pub fn finish(self) {
        for failure in self.documents.flush() {
            tracing::error!(key = ?failure.key, error = %failure.error, "a document was not saved");
        }
        // The threads finish their jobs when they are dropped.
        drop((
            self.records,
            self.safe,
            self.files,
            self.gallery,
            self.filters,
        ));
        drop(self.engine);
    }

    fn dispatch(&mut self, host: &mut dyn Host, event: Event) {
        self.events.push_back(event);
        self.drain(host);
    }

    /// Gives the core what waits for it, in order.
    fn drain(&mut self, host: &mut dyn Host) {
        while let Some(event) = self.events.pop_front() {
            for effect in self.core.handle(event, host.now()) {
                self.perform(host, effect);
            }
            self.view_again();
        }
    }

    fn hear_system(&mut self, host: &mut dyn Host, event: SystemEvent) {
        if let SystemEvent::Fetched { ask, result } = &event
            && Self::is_own(*ask)
        {
            let now = host.now();
            let _ = self.gallery.downloaded(*ask, result, now)
                || self.filters.downloaded(*ask, result, now);
            return;
        }
        match event {
            SystemEvent::EditChosen(command) => self.edit(host, command),
            SystemEvent::TextChosen(text) => {
                if let Some(id) = self.core.state().front_window() {
                    self.forward(host, id, Input::ImeCommit(text));
                }
            }
            event => self.dispatch(host, Event::System(event)),
        }
    }

    fn hear_answer(&mut self, host: &mut dyn Host, answer: Answer) {
        match answer {
            Answer::Storage(event) => self.dispatch(host, Event::Storage(event)),
            Answer::Picture(finding) => self.hang(host, finding),
            Answer::Filter(FilterNews::Ready(filter)) => self.engine.set_filter(filter),
            Answer::Filter(FilterNews::Due(lists)) => {
                for list in lists {
                    let ask = self.own_ask();
                    if let Some(request) = self.filters.download(ask, list) {
                        host.system().fetcher.fetch(ask, request);
                    }
                }
            }
        }
    }

    fn hang(&mut self, host: &mut dyn Host, finding: Finding) {
        let now = host.now();
        match finding {
            Finding::Ready(key, bitmap) => {
                if let Some(textures) = host.pictures() {
                    self.gallery.hang(key, &bitmap, textures, now);
                }
                self.view_again();
            }
            Finding::NotHere(url) => {
                let ask = self.own_ask();
                let request = self.gallery.download(ask, url, self.core.state(), now);
                if let Some(request) = request {
                    host.system().fetcher.fetch(ask, request);
                }
            }
            Finding::Unusable(key) => self.gallery.give_up(key, now),
        }
    }

    fn view_again(&mut self) {
        for view in self.windows.values_mut() {
            view.is_old = true;
        }
    }

    fn own_ask(&mut self) -> AskId {
        self.last_ask += 1;
        AskId(self.last_ask)
    }

    fn let_engine_work(&mut self, host: &mut dyn Host) {
        let mut painter = self.pages.painter(host.pictures());
        let events = self.engine.pump(&mut painter);
        for tab in self.pages.take_fresh() {
            for view in self.windows.values_mut().filter(|view| view.shows(tab)) {
                view.is_unpainted = true;
            }
        }
        if !events.is_empty() {
            self.schedule.stir_engine();
        }
        for event in events {
            self.hear_engine(host, event);
        }
    }

    fn tick(&mut self, host: &mut dyn Host) {
        self.dispatch(host, Event::Tick);
        for failure in self.documents.failures() {
            self.dispatch(host, Event::Storage(StorageEvent::NotSaved(failure)));
        }
        self.documents.retry();
        if self.gallery.try_again(host.now()) {
            self.view_again();
        }
        self.check_filters(host);
    }

    fn check_filters(&mut self, host: &dyn Host) {
        if self.core.state().settings.block_trackers {
            self.filters.check(host.now());
        }
    }
}

fn environment(folders: &UserFolders) -> Environment {
    Environment {
        platform: if cfg!(target_os = "macos") {
            Platform::MacOs
        } else {
            Platform::Linux
        },
        home: Some(folders.home.clone()),
        downloads: folders.downloads.clone(),
        version: env!("CARGO_PKG_VERSION").into(),
        engine_version: solstice_engine::chromium_version(),
    }
}

/// Browsing without a history is better than not browsing: when that of the user does not open,
/// says why and gives one that lives in memory.
fn history(directories: &Directories) -> io::Result<(SqliteHistory, Option<StorageError>)> {
    match SqliteHistory::open(directories.history()) {
        Ok(history) => Ok((history, None)),
        Err(error) => {
            tracing::error!(%error, "the history cannot be used");
            let memory = SqliteHistory::in_memory().map_err(io::Error::other)?;
            Ok((memory, Some(error)))
        }
    }
}
