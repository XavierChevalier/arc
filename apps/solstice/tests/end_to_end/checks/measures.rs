//! How fast the browser is, and how little it does when nobody uses it. The figures depend on the
//! machine: they are printed, and only what no machine excuses fails.

use crate::act::{launch, serve};
use crate::elements::sidebar;
use crate::page::{paper, sheet};
use crate::session::Session;
use crate::theater::NOTE;
use solstice_app::launch::Data;
use solstice_domain::ids::{IdSequence, TabId};
use solstice_domain::time::Timestamp;
use solstice_domain::workspace::{Destination, Tab, Workspace};
use solstice_testkit::web_server::Site;
use solstice_ui::input::{Input, WheelDelta};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

const TABS: usize = 100;
const FRAMES: usize = 60;
/// Long enough for everything that moves to come to rest, and for a tick of the core.
const STILLNESS: Duration = Duration::from_secs(6);

pub(crate) fn the_first_picture_comes_at_once(directory: &Path) {
    let start = Instant::now();
    let mut session = launch(
        directory,
        Site::new().page("/", sheet("Lagoon", [0, 160, 170])),
    );
    println!(
        "{NOTE}first picture after {} ms",
        start.elapsed().as_millis()
    );
    let start = Instant::now();
    session.visit("/", "Lagoon");
    session.wait_for_color([0, 160, 170]);
    println!(
        "{NOTE}a page typed and shown in {} ms",
        start.elapsed().as_millis()
    );
    session.quit();
}

fn many_tabs(data: &mut Data) {
    let mut ids = IdSequence::default();
    let mut workspace = Workspace::new_default(&mut ids, "Everyday", "Home");
    let space = workspace.spaces()[0].id;
    let now = Timestamp(1_760_000_000_000);
    for index in 0..TABS {
        let mut tab = Tab::new(
            TabId(ids.allocate::<TabId>().0),
            format!("https://{index}.test/"),
            now,
        );
        tab.title = format!("Page number {index} of a long reading list");
        let destination = Destination::Pinned { space, index };
        workspace
            .insert_tab(tab, destination)
            .expect("room for a tab");
    }
    data.saved.workspace = Some(workspace);
    data.saved.session.welcomed = true;
}

/// The usual time of a frame while the sidebar scrolls, and the longest, in milliseconds.
fn time_of_frames(session: &mut Session) -> [f64; 2] {
    let mut times = Vec::new();
    for frame in 0..FRAMES {
        let y = if frame < FRAMES / 2 { -30.0 } else { 30.0 };
        let paints = session.frame().paints;
        let start = Instant::now();
        session.input(Input::Wheel(WheelDelta::Pixels { x: 0.0, y }));
        session.step();
        times.push(start.elapsed().as_secs_f64() * 1_000.0);
        assert!(session.frame().paints > paints, "nothing moved");
    }
    times.sort_unstable_by(f64::total_cmp);
    [times[FRAMES / 2], times[FRAMES - 1]]
}

pub(crate) fn a_hundred_tabs_scroll_without_effort(directory: &Path) {
    let server = serve(directory, Site::new());
    let mut session = Session::start_with(directory, server, many_tabs);
    session.hover(sidebar());
    let [usual, worst] = time_of_frames(&mut session);
    session.browser.host.draws_pixels = false;
    let [prepared, _] = time_of_frames(&mut session);
    println!(
        "{NOTE}{TABS} tabs scroll at {usual:.1} ms per frame, {worst:.1} at worst; \
        {prepared:.1} without the pixels, which no graphics card draws here"
    );
    session.quit();
}

/// The work of this process, without those of the pages, in hundredths of a second.
fn work() -> u64 {
    let status = fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let fields = status.rsplit(')').next().unwrap_or_default();
    let numbers = fields.split_whitespace().skip(11).take(2);
    numbers
        .filter_map(|number| number.parse::<u64>().ok())
        .sum()
}

pub(crate) fn nothing_is_drawn_while_nothing_happens(directory: &Path) {
    let text = "<p>A page at rest.";
    let mut session = launch(
        directory,
        Site::new().page("/", paper("Rest", [240; 3], text)),
    );
    session.visit("/", "Rest");
    session.run_for(STILLNESS);
    let (paints, before) = (session.frame().paints, work());
    session.run_for(STILLNESS);
    let work = (work() - before) as f64 / STILLNESS.as_secs_f64();
    println!("{NOTE}at rest with a page open: {work:.1} % of a processor");
    assert_eq!(
        session.frame().paints,
        paints,
        "the window was drawn for nothing"
    );
    session.quit();
}
