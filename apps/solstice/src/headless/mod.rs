//! The browser without a screen: the same loop, with windows in memory, input injected by a test
//! and a system that only writes down what it is asked.

mod desk;

pub use desk::{Desk, Errand};

use crate::host::{Host, HostError, Painted, System, SystemClock, WindowInput};
use crate::shell::Shell;
use solstice_application::effect::WindowRequest;
use solstice_application::ports::system::WindowPlacement;
use solstice_application::state::WindowKind;
use solstice_domain::geometry::{Rect, Size};
use solstice_domain::ids::WindowId;
use solstice_domain::time::Timestamp;
use solstice_render::{Image, Offscreen, Pictures};
use solstice_ui::accesskit::TreeUpdate;
use solstice_ui::input::{Cursor, Input};
use solstice_ui::scene::Scene;
use solstice_ui::{Fonts, TextInputArea, Time};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

/// The size of a window that was never moved, in logical pixels.
pub const WINDOW: Size = Size::new(1_280.0, 800.0);

/// Which time it is.
#[derive(Clone, Copy, Debug)]
pub enum Clock {
    Real(RealClock),
    /// Moves when told to.
    Manual {
        now: Timestamp,
        time: Time,
    },
}

/// The clock of this computer.
#[derive(Clone, Copy, Debug)]
pub struct RealClock(SystemClock);

impl Clock {
    pub fn real() -> Self {
        Self::Real(RealClock(SystemClock::new()))
    }

    pub const fn manual(now: Timestamp) -> Self {
        Self::Manual {
            now,
            time: Time::ZERO,
        }
    }

    pub fn now(&self) -> Timestamp {
        match self {
            Self::Real(_) => SystemClock::now(),
            Self::Manual { now, .. } => *now,
        }
    }

    pub fn time(&self) -> Time {
        match self {
            Self::Real(RealClock(clock)) => clock.time(),
            Self::Manual { time, .. } => *time,
        }
    }

    /// Lets time pass. The clock of the computer needs no help.
    pub fn advance(&mut self, millis: i64) {
        if let Self::Manual { now, time } = self {
            *now = now.plus(millis);
            *time = *time + millis as f64;
        }
    }
}

/// What a window looks like from outside.
#[derive(Debug)]
pub struct HeadlessWindow {
    pub kind: WindowKind,
    pub title: String,
    pub size: Size,
    pub scale: f32,
    pub cursor: Cursor,
    pub text_area: Option<TextInputArea>,
    /// Those that only macOS draws.
    pub system_buttons: bool,
    /// The last picture; `None` without a graphics device.
    pub picture: Option<Image>,
    pub scene: Scene,
    /// How many times something new was drawn.
    pub paints: usize,
    /// What the window was asked, except to open.
    pub requests: Vec<WindowRequest>,
    /// What assistive technologies were told, once one of them asked.
    pub said: Vec<TreeUpdate>,
}

struct Screen {
    offscreen: Offscreen,
    scaler: cosmic_text::SwashCache,
}

/// Windows in memory.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one thing a test may ask for"
)]
pub struct HeadlessHost {
    pub clock: Clock,
    pub system: System,
    pub windows: BTreeMap<WindowId, HeadlessWindow>,
    pub has_quit: bool,
    /// Refuses to open windows, like a system that is out of resources.
    pub is_full: bool,
    /// Pretends that the graphics device is gone, once.
    pub loses_device: bool,
    /// Turned off, frames are prepared but no pixel is computed: to measure one without the other.
    pub draws_pixels: bool,
    screen: Option<Screen>,
    focused: Option<WindowId>,
    frames: BTreeSet<WindowId>,
    /// What the system says about the windows, to be read by the loop.
    news: VecDeque<(WindowId, WindowInput)>,
}

impl fmt::Debug for HeadlessHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HeadlessHost")
            .field("windows", &self.windows)
            .field("has_quit", &self.has_quit)
            .finish_non_exhaustive()
    }
}

impl HeadlessHost {
    /// Without a screen, scenes are kept but no pixel is computed.
    pub fn new(clock: Clock, system: System, screen: Option<Offscreen>) -> Self {
        Self {
            clock,
            system,
            windows: BTreeMap::new(),
            has_quit: false,
            is_full: false,
            loses_device: false,
            draws_pixels: true,
            screen: screen.map(|offscreen| Screen {
                offscreen,
                scaler: cosmic_text::SwashCache::new(),
            }),
            focused: None,
            frames: BTreeSet::new(),
            news: VecDeque::new(),
        }
    }

    fn open(&mut self, id: WindowId, kind: WindowKind, placement: Option<WindowPlacement>) {
        let size = placement.map_or(WINDOW, |placement| {
            Size::new(placement.frame.width, placement.frame.height)
        });
        let scale = 1.0;
        self.windows.insert(
            id,
            HeadlessWindow {
                kind,
                title: String::new(),
                size,
                scale,
                cursor: Cursor::Default,
                text_area: None,
                system_buttons: true,
                picture: None,
                scene: Scene::default(),
                paints: 0,
                requests: Vec::new(),
                said: Vec::new(),
            },
        );
        self.news
            .push_back((id, WindowInput::Resized { size, scale }));
        self.focus(Some(id));
    }

    /// Gives the keyboard to a window, or to another application.
    pub fn focus(&mut self, id: Option<WindowId>) {
        if self.focused == id {
            return;
        }
        for (window, focused) in [(self.focused, false), (id, true)] {
            if let Some(window) = window {
                let input = WindowInput::Input(Input::WindowFocused(focused));
                self.news.push_back((window, input));
            }
        }
        self.focused = id;
    }

    fn close(&mut self, id: WindowId) {
        self.windows.remove(&id);
        self.frames.remove(&id);
        if self.focused == Some(id) {
            self.focused = None;
            let next = self.windows.keys().next_back().copied();
            self.focus(next);
        }
    }

    fn set_fullscreen(&mut self, id: WindowId, fullscreen: bool) {
        if let Some(window) = self.windows.get(&id) {
            let placement = WindowPlacement {
                frame: Rect::new(0.0, 0.0, window.size.width, window.size.height),
                maximized: false,
                fullscreen,
            };
            self.news.push_back((id, WindowInput::Placed(placement)));
        }
    }
}

impl Host for HeadlessHost {
    fn now(&self) -> Timestamp {
        self.clock.now()
    }

    fn time(&self) -> Time {
        self.clock.time()
    }

    fn utc_offset_minutes(&self) -> i32 {
        0
    }

    fn system(&mut self) -> &mut System {
        &mut self.system
    }

    fn window(&mut self, id: WindowId, request: WindowRequest) -> Result<(), HostError> {
        match &request {
            WindowRequest::Open { .. } if self.is_full => {
                return Err(HostError::Window("no room left".into()));
            }
            WindowRequest::Open { kind, placement } => {
                self.open(id, *kind, *placement);
                return Ok(());
            }
            WindowRequest::Close => self.close(id),
            WindowRequest::Focus => self.focus(Some(id)),
            WindowRequest::SetFullscreen(fullscreen) => self.set_fullscreen(id, *fullscreen),
            _ => {}
        }
        if let Some(window) = self.windows.get_mut(&id) {
            if let WindowRequest::SetTitle(title) = &request {
                window.title.clone_from(title);
            }
            window.requests.push(request);
        }
        Ok(())
    }

    fn request_frame(&mut self, id: WindowId) {
        self.frames.insert(id);
    }

    fn show_cursor(&mut self, id: WindowId, cursor: Cursor) {
        if let Some(window) = self.windows.get_mut(&id) {
            window.cursor = cursor;
        }
    }

    fn show_system_buttons(&mut self, id: WindowId, shown: bool) {
        if let Some(window) = self.windows.get_mut(&id) {
            window.system_buttons = shown;
        }
    }

    fn set_text_area(&mut self, id: WindowId, area: Option<TextInputArea>) {
        if let Some(window) = self.windows.get_mut(&id) {
            window.text_area = area;
        }
    }

    fn publish(&mut self, id: WindowId, describe: &mut dyn FnMut() -> TreeUpdate) {
        if let Some(window) = self.windows.get_mut(&id) {
            window.said.push(describe());
        }
    }

    fn pictures(&mut self) -> Option<&mut Pictures> {
        let screen = self.screen.as_mut()?;
        Some(screen.offscreen.renderer().pictures())
    }

    fn paint(&mut self, id: WindowId, scene: &Scene, fonts: &Fonts) -> Painted {
        let Some(window) = self.windows.get_mut(&id) else {
            return Painted::Later;
        };
        if std::mem::take(&mut self.loses_device) {
            if let Some(screen) = &mut self.screen {
                screen.offscreen = Offscreen::on(screen.offscreen.gpu());
            }
            return Painted::Reset;
        }
        window.paints += 1;
        window.scene.clone_from(scene);
        if self.draws_pixels
            && let Some(Screen { offscreen, scaler }) = &mut self.screen
        {
            let side = |length: f32| (length * window.scale).round() as u32;
            let size = [side(window.size.width), side(window.size.height)];
            let image = fonts.with_font_system(|fonts| {
                let mut glyphs = solstice_render::FontGlyphs { fonts, scaler };
                offscreen.draw(scene, size, window.scale, &mut glyphs)
            });
            match image {
                Ok(image) => window.picture = Some(image),
                Err(error) => tracing::error!(%error, "nothing was drawn"),
            }
        }
        Painted::Shown
    }

    fn quit(&mut self) {
        self.has_quit = true;
    }
}

/// The browser and its windows in memory.
#[derive(Debug)]
pub struct Headless {
    pub shell: Shell,
    pub host: HeadlessHost,
}

impl Headless {
    /// One iteration of the loop: what the system says, a turn, then the frames asked for.
    pub fn step(&mut self) {
        while let Some((id, input)) = self.host.news.pop_front() {
            self.shell.input(&mut self.host, id, input);
        }
        self.shell.turn(&mut self.host);
        for id in std::mem::take(&mut self.host.frames) {
            self.shell.draw(&mut self.host, id);
        }
    }

    pub fn input(&mut self, id: WindowId, input: Input) {
        self.shell
            .input(&mut self.host, id, WindowInput::Input(input));
    }

    /// The user makes a window larger or smaller, or moves it to another screen.
    pub fn resize(&mut self, id: WindowId, size: Size, scale: f32) {
        if let Some(window) = self.host.windows.get_mut(&id) {
            (window.size, window.scale) = (size, scale);
            let input = WindowInput::Resized { size, scale };
            self.host.news.push_back((id, input));
        }
    }

    /// Stops as the program does.
    pub fn finish(self) {
        self.shell.finish();
    }
}
