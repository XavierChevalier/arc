//! A browser in use: the loop of the program with windows in memory, and a real Chromium.

use crate::elements::{Element, Elements, Query};
use solstice_app::headless::{Clock, Desk, Headless, HeadlessHost, HeadlessWindow};
use solstice_app::launch::Data;
use solstice_app::{Outfit, Shell};
use solstice_application::State;
use solstice_application::ports::system::{
    AskId, FetchRequest, Fetcher, SystemEvent, SystemPreferences,
};
use solstice_application::state::Window;
use solstice_domain::ids::WindowId;
use solstice_domain::web_address::host_of;
use solstice_engine::{CefEngine, Display, EngineOptions, Graphics, Sandbox, Wake};
use solstice_platform::{Reporter, UserFolders, WebFetcher};
use solstice_render::{AdapterChoice, Offscreen};
use solstice_storage::{Directories, MemoryKeyStore, Vault};
use solstice_testkit::sandbox;
use solstice_testkit::web_server::WebServer;
use solstice_ui::{Fonts, Point, Wake as Alarm};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use std::{env, fs};

/// Long enough for a busy machine; what works takes a fraction of a second.
const PATIENCE: Duration = Duration::from_secs(30);
/// For what must not happen: the browser has this long to be wrong.
const CAUTION: Duration = Duration::from_millis(500);
/// Between two pictures, as on a usual screen.
const REFRESH: Duration = Duration::from_millis(16);

/// What wakes the loop up.
enum Signal {
    Wake,
    /// Chromium wants to work at this moment.
    Engine(Instant),
}

pub(crate) struct Session {
    pub(crate) browser: Headless,
    pub(crate) desk: Desk,
    pub(crate) server: WebServer,
    pub(crate) pointer: Point,
    pub(crate) root: PathBuf,
    signals: Receiver<Signal>,
    /// What the network answers.
    fetched: Receiver<SystemEvent>,
    last_step: Instant,
}

impl Session {
    pub(crate) fn start(root: &Path, server: WebServer) -> Self {
        Self::start_with(root, server, |_| {})
    }

    /// Starts as if something else had been saved.
    pub(crate) fn start_with(
        root: &Path,
        server: WebServer,
        prepare: impl FnOnce(&mut Data),
    ) -> Self {
        let (sender, signals) = mpsc::channel();
        let wake: Arc<dyn Fn() + Send + Sync> = {
            let sender = sender.clone();
            // Nobody listens any more once the browser is closing.
            Arc::new(move || drop(sender.send(Signal::Wake)))
        };
        let engine_wake = Wake::new(move |delay| {
            drop(sender.send(Signal::Engine(Instant::now() + delay)));
        });
        let (mut system, desk) = Desk::new();
        let (reporter, fetched) = {
            let wake = Arc::clone(&wake);
            Reporter::new(move || wake())
        };
        system.fetcher = Box::new(LocalNetwork {
            open: WebFetcher::new(reporter),
            elsewhere: desk.clone(),
        });
        let screen = Offscreen::new(AdapterChoice::Software)
            .or_else(|_| Offscreen::new(AdapterChoice::Hardware))
            .expect("a graphics driver");
        let mut host = HeadlessHost::new(Clock::real(), system, Some(screen));
        let mut outfit = outfit(root, wake);
        prepare(&mut outfit.data);
        let engine = CefEngine::start(&engine_options(&outfit, engine_wake)).expect("Chromium");
        let shell = Shell::start(outfit, Box::new(engine), &mut host).expect("a browser");
        let mut session = Self {
            browser: Headless { shell, host },
            desk,
            server,
            pointer: Point::default(),
            root: root.to_owned(),
            signals,
            fetched,
            last_step: Instant::now(),
        };
        session.wait("the first picture", |session| {
            session.frame().picture.is_some().then_some(())
        });
        session
    }

    pub(crate) fn state(&self) -> &State {
        self.browser.shell.state()
    }

    pub(crate) fn window_id(&self) -> WindowId {
        self.state().front_window().expect("a window is open")
    }

    pub(crate) fn window(&self) -> &Window {
        self.state().window(self.window_id()).expect("it is open")
    }

    /// The window as the system shows it.
    pub(crate) fn frame(&self) -> &HeadlessWindow {
        &self.browser.host.windows[&self.window_id()]
    }

    pub(crate) fn elements(&self) -> Elements {
        let tree = self.browser.shell.accessibility_tree(self.window_id());
        Elements::new(tree.expect("the window is open"))
    }

    pub(crate) fn exists(&self, query: impl Into<Query>) -> bool {
        !self.elements().all(&query.into()).is_empty()
    }

    /// Waits for the only element that matches to be there.
    pub(crate) fn find(&mut self, query: impl Into<Query>) -> Element {
        let query = query.into();
        self.wait(&query.to_string(), |session| {
            let elements = session.elements();
            match elements.all(&query).as_slice() {
                [only] => Some((*only).clone()),
                _ => None,
            }
        })
    }

    pub(crate) fn wait_until_gone(&mut self, query: impl Into<Query>) {
        let query = query.into();
        self.wait(&format!("{query} to leave"), |session| {
            (!session.exists(query.clone())).then_some(())
        });
    }

    /// Runs the browser until something is true.
    pub(crate) fn wait<T>(
        &mut self,
        what: &str,
        mut find: impl FnMut(&mut Self) -> Option<T>,
    ) -> T {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(found) = find(self) {
                return found;
            }
            if Instant::now() > deadline {
                let picture = self.keep_picture("failure");
                let elements = self.elements();
                panic!("waited in vain for {what}; see {picture}\n{elements}");
            }
            self.rest();
            self.step();
        }
    }

    /// Checks that something stays true while the browser has time to be wrong.
    pub(crate) fn always(&mut self, what: &str, is_true: impl Fn(&Self) -> bool) {
        let end = Instant::now() + CAUTION;
        while Instant::now() < end {
            assert!(
                is_true(self),
                "{what} is no longer true\n{}",
                self.elements()
            );
            self.rest();
            self.step();
        }
    }

    pub(crate) fn run_for(&mut self, time: Duration) {
        let end = Instant::now() + time;
        while Instant::now() < end {
            self.rest();
            self.step();
        }
    }

    /// One iteration of the loop.
    pub(crate) fn step(&mut self) {
        self.last_step = Instant::now();
        while let Ok(event) = self.fetched.try_recv() {
            self.desk.report(event);
        }
        self.browser.step();
    }

    /// Sleeps until the browser has something to do. Returns early when woken up.
    pub(crate) fn rest(&mut self) {
        let clock = self.browser.host.clock;
        let left = |at: solstice_ui::Time| {
            let millis = at.since(clock.time()).max(0.0);
            Duration::from_secs_f64(millis / 1_000.0)
        };
        let pause = match self.browser.shell.next_turn() {
            Alarm::Now => REFRESH.saturating_sub(self.last_step.elapsed()),
            Alarm::At(at) => left(at).max(REFRESH.saturating_sub(self.last_step.elapsed())),
            Alarm::Idle => PATIENCE,
        };
        let mut signal = self.signals.recv_timeout(pause).ok();
        while let Some(received) = signal {
            if let Signal::Engine(moment) = received {
                let delay = moment.saturating_duration_since(Instant::now());
                let at = clock.time() + delay.as_secs_f64() * 1_000.0;
                self.browser.shell.engine_wants(at);
            }
            signal = self.signals.try_recv().ok();
        }
    }

    /// Saves what the window shows, for a person to look at.
    pub(crate) fn keep_picture(&self, name: &str) -> String {
        let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("end-to-end");
        let check = env::args().nth(2).unwrap_or_default();
        let path = directory.join(format!("{check}-{name}.png"));
        let Some(picture) = &self.frame().picture else {
            return "nothing: the window was never drawn".into();
        };
        let (width, height) = (picture.width, picture.height);
        let image = image::RgbaImage::from_raw(width, height, picture.data.clone());
        let saved = fs::create_dir_all(&directory).map_err(image::ImageError::IoError);
        let saved = saved.and_then(|()| image.expect("a whole picture").save(&path));
        saved.map_or_else(|error| error.to_string(), |()| path.display().to_string())
    }

    /// Leaves the browser as the program does.
    pub(crate) fn quit(self) {
        self.browser.finish();
    }
}

fn outfit(root: &Path, wake: Arc<dyn Fn() + Send + Sync>) -> Outfit {
    let directories = Directories::rooted_at(&root.join("data"));
    let passwords = directories.passwords();
    let home = root.join("home");
    let folders = UserFolders {
        downloads: home.join("Downloads"),
        pictures: home.join("Pictures"),
        home,
    };
    fs::create_dir_all(&folders.downloads).expect("a writable directory");
    Outfit {
        data: Data::load(&directories).expect("usable directories"),
        directories,
        folders,
        open_vault: Box::new(move || Vault::open(&passwords, MemoryKeyStore::default())),
        fonts: Fonts::embedded(),
        preferences: SystemPreferences::default(),
        addresses: Vec::new(),
        wake,
    }
}

/// Chromium only finds this machine: no scenario depends on the network, nor speaks to it.
const NOTHING_ELSE: &str = "MAP * ~NOTFOUND , EXCLUDE 127.0.0.1";

fn engine_options(outfit: &Outfit, wake: Wake) -> EngineOptions {
    EngineOptions {
        sandbox: if sandbox::is_possible() {
            Sandbox::Enabled
        } else {
            Sandbox::Disabled
        },
        display: display(),
        graphics: Graphics::Software,
        first_download: outfit.data.first_download(),
        extra_switches: vec![
            ("no-proxy-server".into(), None),
            ("host-resolver-rules".into(), Some(NOTHING_ELSE.into())),
        ],
        ..EngineOptions::new(outfit.directories.browser_profiles(), wake)
    }
}

fn display() -> Display {
    let is_there = |name| env::var_os(name).is_some();
    if is_there("DISPLAY") {
        Display::System
    } else if is_there("WAYLAND_DISPLAY") {
        Display::Wayland
    } else {
        Display::None
    }
}

/// Chromium refuses some permissions without asking when there is no screen.
pub(crate) fn has_display() -> bool {
    display() != Display::None
}

/// The real network adapter for this machine. What goes further is only written down.
#[derive(Debug)]
struct LocalNetwork {
    open: WebFetcher,
    elsewhere: Desk,
}

impl Fetcher for LocalNetwork {
    fn fetch(&mut self, ask: AskId, request: FetchRequest) {
        let host = host_of(&request.url).unwrap_or_default();
        if host == "127.0.0.1" || host.ends_with("localhost") {
            self.open.fetch(ask, request);
        } else {
            self.elsewhere.fetch(ask, request);
        }
    }

    fn cancel(&mut self, ask: AskId) {
        self.open.cancel(ask);
    }
}
