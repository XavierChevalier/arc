use solstice_app::headless::{Clock, Desk, Headless, HeadlessHost, HeadlessWindow};
use solstice_app::launch::Data;
use solstice_app::{Engine, Outfit, Shell};
use solstice_application::features::tabs::TabCommand;
use solstice_application::ports::engine::{
    Cursor, EngineEvent, EngineRequest, FrameLayer, FrameSink, PageFrame, PageInput, WebEngine,
};
use solstice_application::ports::system::SystemPreferences;
use solstice_application::state::Window;
use solstice_domain::geometry::Rect;
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::page::{ConnectionSecurity, Disposition};
use solstice_domain::time::Timestamp;
use solstice_engine::{PageDescription, RequestFilter, Telling};
use solstice_platform::UserFolders;
use solstice_render::{AdapterChoice, Offscreen};
use solstice_storage::{Directories, MemoryKeyStore, Vault};
use solstice_ui::accesskit::{ActionRequest, NodeId};
use solstice_ui::input::{Input, PointerButton};
use solstice_ui::{Fonts, Point};
use std::cell::{Ref, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use tempfile::TempDir;

/// A Tuesday morning.
pub(crate) const START: Timestamp = Timestamp(1_760_000_000_000);

/// Remembers what it is told, and says what the test wants.
#[derive(Debug, Default)]
pub(crate) struct Script {
    pub(crate) requests: Vec<EngineRequest>,
    pub(crate) inputs: Vec<(TabId, PageInput)>,
    pub(crate) events: Vec<EngineEvent>,
    pub(crate) sheets: Vec<Sheet>,
    pub(crate) cursor: Cursor,
    pub(crate) composition: Option<Rect>,
    pub(crate) pumps: usize,
    pub(crate) filters: usize,
    /// Whether pages were asked to say what they show.
    pub(crate) describes: bool,
    /// What pages say to assistive technologies, until it is told.
    pub(crate) descriptions: BTreeMap<TabId, PageDescription>,
    pub(crate) tellings: Vec<(TabId, Telling)>,
    pub(crate) acts: Vec<(TabId, ActionRequest)>,
    /// Pictures per second asked of pages.
    pub(crate) frame_rate: u32,
}

/// A plain picture of a page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sheet {
    pub(crate) tab: TabId,
    pub(crate) layer: FrameLayer,
    /// Blue, green, red, opacity.
    pub(crate) color: [u8; 4],
}

#[derive(Debug)]
struct ScriptedEngine(Rc<RefCell<Script>>);

impl WebEngine for ScriptedEngine {
    fn request(&mut self, request: EngineRequest) {
        let mut script = self.0.borrow_mut();
        if let EngineRequest::Close { tab } = request {
            script.events.push(EngineEvent::Closed { tab });
        }
        script.requests.push(request);
    }

    fn input(&mut self, tab: TabId, input: PageInput) {
        self.0.borrow_mut().inputs.push((tab, input));
    }

    fn cursor(&self, _tab: TabId) -> Cursor {
        self.0.borrow().cursor
    }

    fn composition_area(&self, _tab: TabId) -> Option<Rect> {
        self.0.borrow().composition
    }

    fn pump(&mut self, frames: &mut dyn FrameSink) -> Vec<EngineEvent> {
        let mut script = self.0.borrow_mut();
        script.pumps += 1;
        for Sheet { tab, layer, color } in std::mem::take(&mut script.sheets) {
            frames.paint(PageFrame {
                tab,
                layer,
                width: 4,
                height: 4,
                pixels: &color.repeat(16),
                damage: &[],
            });
        }
        std::mem::take(&mut script.events)
    }
}

impl Engine for ScriptedEngine {
    fn set_filter(&mut self, _filter: Arc<dyn RequestFilter>) {
        self.0.borrow_mut().filters += 1;
    }

    fn describe_pages(&mut self, wanted: bool) {
        self.0.borrow_mut().describes = wanted;
    }

    fn has_news(&self, tab: TabId) -> bool {
        self.0.borrow().descriptions.contains_key(&tab)
    }

    fn page_description(&mut self, tab: TabId, telling: Telling) -> Option<PageDescription> {
        let mut script = self.0.borrow_mut();
        script.tellings.push((tab, telling));
        script.descriptions.remove(&tab)
    }

    /// The nodes of a page start with the number of its tab.
    fn is_in_page(&self, tab: TabId, node: NodeId) -> bool {
        node.0 / 100 == tab.0
    }

    fn act_on_page(&mut self, tab: TabId, request: &ActionRequest) {
        self.0.borrow_mut().acts.push((tab, request.clone()));
    }

    fn set_frame_rate(&mut self, per_second: u32) {
        self.0.borrow_mut().frame_rate = per_second;
    }
}

/// A browser on a workbench.
pub(crate) struct Bench {
    pub(crate) browser: Headless,
    pub(crate) desk: Desk,
    pub(crate) engine: Rc<RefCell<Script>>,
    pub(crate) root: TempDir,
}

impl Bench {
    /// The first launch.
    pub(crate) fn new() -> Self {
        Self::on(tempfile::tempdir().expect("a directory"))
    }

    /// A launch with what a previous one left there.
    pub(crate) fn on(root: TempDir) -> Self {
        Self::start(root, None, |_| {})
    }

    /// With pixels; `None` on machines without any graphics driver.
    pub(crate) fn with_screen() -> Option<Self> {
        let screen = Offscreen::new(AdapterChoice::Software)
            .or_else(|_| Offscreen::new(AdapterChoice::Hardware))
            .ok()?;
        let root = tempfile::tempdir().expect("a directory");
        Some(Self::start(root, Some(screen), |_| {}))
    }

    pub(crate) fn start(
        root: TempDir,
        screen: Option<Offscreen>,
        prepare: impl FnOnce(&mut HeadlessHost),
    ) -> Self {
        let engine = Rc::new(RefCell::new(Script::default()));
        let (system, desk) = Desk::new();
        let mut host = HeadlessHost::new(Clock::manual(START), system, screen);
        prepare(&mut host);
        let scripted = Box::new(ScriptedEngine(Rc::clone(&engine)));
        let shell = Shell::start(outfit(&root), scripted, &mut host).expect("a browser");
        let mut bench = Self {
            browser: Headless { shell, host },
            desk,
            engine,
            root,
        };
        bench.settle();
        bench
    }

    /// Lets the loop run until it has nothing left to do at once.
    pub(crate) fn settle(&mut self) {
        for _ in 0..200 {
            self.browser.step();
            self.browser.host.clock.advance(16);
        }
    }

    /// Lets the loop run for a while, one frame of a usual screen after the other.
    pub(crate) fn run(&mut self, millis: i64) {
        for _ in 0..millis / 16 {
            self.browser.step();
            self.browser.host.clock.advance(16);
        }
    }

    pub(crate) fn window_id(&self) -> WindowId {
        let state = self.browser.shell.state();
        state.front_window().expect("a window is open")
    }

    pub(crate) fn window(&self) -> &Window {
        let state = self.browser.shell.state();
        state.window(self.window_id()).expect("it is open")
    }

    /// The window as the system shows it.
    pub(crate) fn frame(&self) -> &HeadlessWindow {
        &self.browser.host.windows[&self.window_id()]
    }

    /// Opens a page and has the engine load it.
    pub(crate) fn open(&mut self, url: &str) -> TabId {
        let window = self.window_id();
        let command = TabCommand::Open {
            url: url.into(),
            disposition: Disposition::NewTab,
        };
        let Headless { shell, host } = &mut self.browser;
        shell.command(host, window, command.into());
        let state = shell.state();
        let tab = state
            .window(window)
            .and_then(|window| state.active_tab(window));
        let tab = tab.expect("the new tab is on screen");
        self.report(EngineEvent::Navigated {
            tab,
            url: url.into(),
            in_page: false,
            security: ConnectionSecurity::Secure,
        });
        self.report(EngineEvent::LoadingChanged {
            tab,
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        });
        self.settle();
        tab
    }

    pub(crate) fn report(&self, event: EngineEvent) {
        self.engine.borrow_mut().events.push(event);
    }

    pub(crate) fn input(&mut self, input: Input) {
        let window = self.window_id();
        self.browser.input(window, input);
    }

    pub(crate) fn hover(&mut self, x: f32, y: f32) {
        self.input(Input::PointerMoved(Point::new(x, y)));
    }

    pub(crate) fn click(&mut self) {
        self.input(Input::PointerPressed(PointerButton::Primary));
        self.input(Input::PointerReleased(PointerButton::Primary));
    }

    /// Where the page of a tab is.
    pub(crate) fn place_of(&self, tab: TabId) -> Rect {
        self.browser.shell.state().placements()[&tab].rect
    }

    /// What pages received since the last call.
    pub(crate) fn take_inputs(&self) -> Vec<PageInput> {
        let inputs = std::mem::take(&mut self.engine.borrow_mut().inputs);
        inputs.into_iter().map(|(_, input)| input).collect()
    }

    /// The orders given to the engine since the last call.
    pub(crate) fn take_requests(&self) -> Vec<EngineRequest> {
        std::mem::take(&mut self.engine.borrow_mut().requests)
    }

    pub(crate) fn script(&self) -> Ref<'_, Script> {
        self.engine.borrow()
    }

    /// Leaves the browser, and starts it again on the same files.
    pub(crate) fn relaunch(self) -> Self {
        Self::on(self.finish())
    }

    /// Leaves the browser; its files remain.
    pub(crate) fn finish(self) -> TempDir {
        self.browser.finish();
        self.root
    }
}

pub(crate) fn outfit(root: &TempDir) -> Outfit {
    let directories = Directories::rooted_at(root.path());
    let passwords = directories.passwords();
    let home = root.path().join("home");
    Outfit {
        data: Data::load(&directories).expect("usable directories"),
        directories,
        folders: UserFolders {
            downloads: home.join("Downloads"),
            pictures: home.join("Pictures"),
            home,
        },
        open_vault: Box::new(move || Vault::open(&passwords, MemoryKeyStore::default())),
        fonts: Fonts::embedded(),
        preferences: SystemPreferences::default(),
        addresses: Vec::new(),
        wake: Arc::new(|| {}),
    }
}
