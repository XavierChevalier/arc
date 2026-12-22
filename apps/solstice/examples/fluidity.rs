//! How long the interface takes to prepare a frame while something moves: the view, its layout and
//! its scene, without the pixels, which a graphics card draws. Everything is played several times and
//! the fastest one counts, so that a busy machine does not. Nothing is checked: run it before and
//! after a change.
//!
//! ```sh
//! cargo run -p solstice --example fluidity --release -- 300
//! ```

#![allow(
    clippy::expect_used,
    clippy::print_stdout,
    reason = "a tool for developers"
)]

use solstice_app::headless::{Clock, Desk, Headless, HeadlessHost};
use solstice_app::launch::Data;
use solstice_app::{Engine, Outfit, Shell};
use solstice_application::Command;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::ports::engine::{
    Cursor, EngineEvent, EngineRequest, FrameLayer, FrameSink, PageFrame, PageInput, WebEngine,
};
use solstice_application::ports::system::SystemPreferences;
use solstice_domain::geometry::{Rect, Size};
use solstice_domain::ids::{IdSequence, TabId, WindowId};
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::time::Timestamp;
use solstice_domain::workspace::{Destination, NewSpace, Tab, Workspace};
use solstice_engine::{PageDescription, RequestFilter, Telling};
use solstice_platform::UserFolders;
use solstice_render::{AdapterChoice, Offscreen};
use solstice_storage::{Directories, MemoryKeyStore, Vault};
use solstice_ui::accesskit::{ActionRequest, NodeId};
use solstice_ui::input::{Input, WheelDelta};
use solstice_ui::{Fonts, Point};
use std::sync::Arc;
use std::time::Instant;

const NOW: Timestamp = Timestamp(1_760_000_000_000);
/// Between two frames of a usual screen, in milliseconds.
const REFRESH: i64 = 16;
/// Above the identifiers the browser gives by itself.
const FIRST_TAB: u64 = 1_000;
const FRAMES: usize = 60;
const TAKES: usize = 7;

fn main() {
    let tabs = std::env::args().nth(1).and_then(|it| it.parse().ok());
    let tabs = tabs.unwrap_or(300);
    let root = tempfile::tempdir().expect("a directory");
    let mut browser = start(&root, tabs);
    let mut results = vec![vec![f64::INFINITY; FRAMES]; SCENES.len()];
    for _ in 0..TAKES {
        for ((_, act), best) in SCENES.iter().zip(&mut results) {
            settle(&mut browser);
            let window = browser.shell.state().front_window().expect("a window");
            for (best, time) in best.iter_mut().zip(measure(&mut browser, window, *act)) {
                *best = best.min(time);
            }
        }
    }
    println!("{tabs} tabs; a frame takes, in milliseconds");
    println!("{:<44}{:>8}{:>8}{:>8}", "", "usual", "worst", "frames");
    for ((name, _), times) in SCENES.iter().zip(results) {
        report(name, times);
    }
    browser.finish();
}

/// What happens before each frame, told how many there were already.
type Act = fn(&mut Headless, WindowId, usize);

const SCENES: &[(&str, Act)] = &[
    ("the list of tabs scrolls", |browser, window, frame| {
        let y = if frame < FRAMES / 2 { -30.0 } else { 30.0 };
        browser.input(window, Input::PointerMoved(Point::new(120.0, 500.0)));
        browser.input(window, Input::Wheel(WheelDelta::Pixels { x: 0.0, y }));
    }),
    (
        "the pointer runs over the tabs",
        |browser, window, frame| {
            let y = 300.0 + (frame * 5) as f32;
            browser.input(window, Input::PointerMoved(Point::new(120.0, y)));
        },
    ),
    ("the sidebar slides away", |browser, window, frame| {
        browser.input(window, Input::PointerMoved(Point::new(700.0, 400.0)));
        if frame == 0 {
            order(browser, window, SidebarCommand::Toggle);
        }
    }),
    ("the sidebar comes back", |browser, window, frame| {
        if frame == 0 {
            order(browser, window, SidebarCommand::Toggle);
        }
    }),
    ("a space is swiped", |browser, window, frame| {
        let x = if frame < FRAMES / 2 { -8.0 } else { 8.0 };
        browser.input(window, Input::PointerMoved(Point::new(120.0, 500.0)));
        browser.input(window, Input::Wheel(WheelDelta::Pixels { x, y: 0.0 }));
    }),
    ("the command bar opens", |browser, window, frame| {
        if frame == 0 {
            order(
                browser,
                window,
                CommandBarCommand::Open(CommandBarMode::NewTab),
            );
        }
    }),
    ("words are typed in it", |browser, window, frame| {
        order(
            browser,
            window,
            CommandBarCommand::SetText("page number 12"[..=frame % 13].into()),
        );
    }),
    ("the command bar closes", |browser, window, frame| {
        if frame == 0 {
            order(browser, window, CommandBarCommand::Close);
        }
    }),
    ("the window is resized", |browser, window, frame| {
        let size = Size::new(1_280.0 + frame as f32 * 4.0, 800.0 + frame as f32);
        browser.resize(window, size, 1.0);
    }),
    ("a page plays a video", |_, _, _| {}),
];

fn order(browser: &mut Headless, window: WindowId, command: impl Into<Command>) {
    let Headless { shell, host } = browser;
    shell.command(host, window, command.into());
}

/// The time of each frame; infinite when nothing had to be drawn.
fn measure(browser: &mut Headless, window: WindowId, act: Act) -> Vec<f64> {
    let mut times = Vec::new();
    for frame in 0..FRAMES {
        let paints = browser.host.windows[&window].paints;
        let start = Instant::now();
        act(browser, window, frame);
        browser.step();
        let time = start.elapsed().as_secs_f64() * 1_000.0;
        let is_drawn = browser.host.windows[&window].paints > paints;
        times.push(if is_drawn { time } else { f64::INFINITY });
        browser.host.clock.advance(REFRESH);
    }
    times
}

fn report(name: &str, mut times: Vec<f64>) {
    times.retain(|time| time.is_finite());
    times.sort_unstable_by(f64::total_cmp);
    let count = times.len();
    let usual = times.get(count / 2).copied().unwrap_or_default();
    let worst = times.last().copied().unwrap_or_default();
    println!("{name:<44}{usual:>8.2}{worst:>8.2}{count:>8}");
}

fn settle(browser: &mut Headless) {
    for _ in 0..200 {
        browser.step();
        browser.host.clock.advance(REFRESH);
    }
}

fn start(root: &tempfile::TempDir, tabs: usize) -> Headless {
    let screen = Offscreen::new(AdapterChoice::Software).ok();
    let (system, _) = Desk::new();
    let mut host = HeadlessHost::new(Clock::manual(NOW), system, screen);
    host.draws_pixels = false;
    let directories = Directories::rooted_at(root.path());
    let passwords = directories.passwords();
    let mut data = Data::load(&directories).expect("usable directories");
    fill(&mut data, tabs);
    let home = root.path().join("home");
    let outfit = Outfit {
        data,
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
    };
    let mut shell = Shell::start(outfit, Box::new(Film::default()), &mut host).expect("a browser");
    let window = shell.state().front_window().expect("a window");
    let open = TabCommand::Activate(TabId(FIRST_TAB).into());
    shell.command(&mut host, window, open.into());
    Headless { shell, host }
}

/// Two spaces, the first one with folders of tabs.
fn fill(data: &mut Data, tabs: usize) {
    let mut ids = IdSequence::default();
    let mut workspace = Workspace::new_default(&mut ids, "Everyday", "Home");
    let first = workspace.spaces()[0].clone();
    let space = first.id;
    let second = NewSpace {
        name: "Garden".into(),
        icon: first.icon,
        theme: first.theme,
        profile: first.profile,
    };
    workspace
        .create_space(&mut ids, second)
        .expect("a second space");
    for index in 0..tabs {
        let id = TabId(FIRST_TAB + index as u64);
        let mut tab = Tab::new(id, format!("https://{index}.test/"), NOW);
        tab.title = format!("Page number {index} of a long reading list");
        // Half of the sites sign their titles, and the sidebar takes the signature out.
        if index % 2 == 0 {
            tab.title.push_str(" | Example");
        }
        let destination = if index % 3 == 0 {
            Destination::Pinned {
                space,
                index: index / 3,
            }
        } else {
            Destination::Today { space, index: 0 }
        };
        workspace
            .insert_tab(tab, destination)
            .expect("room for a tab");
    }
    data.saved.workspace = Some(workspace);
    data.saved.session.welcomed = true;
}

/// Plays a small picture at every turn, on the page shown last.
#[derive(Debug, Default)]
struct Film {
    shown: Option<TabId>,
}

impl WebEngine for Film {
    fn request(&mut self, request: EngineRequest) {
        if let EngineRequest::SetVisible { tab, visible } = request {
            self.shown = visible.then_some(tab);
        }
    }

    fn input(&mut self, _: TabId, _: PageInput) {}

    fn cursor(&self, _: TabId) -> Cursor {
        Cursor::Default
    }

    fn composition_area(&self, _: TabId) -> Option<Rect> {
        None
    }

    fn pump(&mut self, frames: &mut dyn FrameSink) -> Vec<EngineEvent> {
        if let Some(tab) = self.shown {
            frames.paint(PageFrame {
                tab,
                layer: FrameLayer::View,
                width: 4,
                height: 4,
                pixels: &[128; 64],
                damage: &[],
            });
        }
        Vec::new()
    }
}

impl Engine for Film {
    fn set_filter(&mut self, _: Arc<dyn RequestFilter>) {}

    fn describe_pages(&mut self, _: bool) {}

    fn has_news(&self, _: TabId) -> bool {
        false
    }

    fn page_description(&mut self, _: TabId, _: Telling) -> Option<PageDescription> {
        None
    }

    fn is_in_page(&self, _: TabId, _: NodeId) -> bool {
        false
    }

    fn act_on_page(&mut self, _: TabId, _: &ActionRequest) {}

    fn set_frame_rate(&mut self, _: u32) {}
}
