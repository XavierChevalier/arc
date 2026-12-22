//! How large sites are shown, and what tells that the user changed it from inside a page.

use super::checks;
use crate::server::Response;
use crate::session::{Outcome, STORAGE, Session, ensure, title_of};
use solstice_application::ports::engine::{
    EngineEvent, EngineRequest, Modifiers, PageInput, StorageKind,
};
use solstice_domain::geometry::{Point, Size};
use solstice_domain::ids::{ProfileId, TabId};
use solstice_domain::page::{Zooms, zoom_percent};

checks![
    zoom_changes_the_size_of_things_and_stays_from_page_to_page,
    every_page_of_a_site_has_its_zoom,
    another_site_keeps_its_own_zoom,
    another_profile_keeps_its_own_zoom,
    the_wheel_turned_with_control_zooms_the_site_and_says_so,
    a_page_may_keep_the_wheel_to_itself,
    leaving_for_a_site_that_does_not_answer_changes_no_zoom,
    the_wheel_does_not_make_the_size_of_a_pdf_that_of_its_site,
];

/// Tells its width, which is 800 at its natural size and 400 when things are twice as large.
const RULER: &str = "<script>const say = () => document.title = `w ${innerWidth}`;
    say(); onresize = say</script>";
const OTHER: StorageKind = StorageKind::Persistent(ProfileId(2));

/// Shows the site of an address at this size, the others at their natural one.
fn zoom(session: &mut Session, address: &str, factor: f64) {
    let mut zooms = Zooms::default();
    zooms.set(STORAGE.profile(), address, factor);
    session.request(EngineRequest::SetZooms(zooms));
}

fn go(session: &mut Session, tab: TabId, url: String) {
    session.events.clear();
    session.request(EngineRequest::Navigate { tab, url });
}

fn zoom_changes_the_size_of_things_and_stays_from_page_to_page(session: &mut Session) -> Outcome {
    let tab = session.show("/zoom", RULER)?;
    session.title(tab, "w 800")?;
    let url = session.server.page("/zoom-next", RULER);
    zoom(session, &url, 2.0);
    session.title(tab, "w 400")?;
    go(session, tab, url.clone());
    session.title(tab, "w 400")?;
    zoom(session, &url, 1.0);
    session.title(tab, "w 800")
}

fn every_page_of_a_site_has_its_zoom(session: &mut Session) -> Outcome {
    let url = session.server.page("/first", RULER);
    zoom(session, &url, 2.0);
    let first = session.show("/first", RULER)?;
    session.title(first, "w 400")?;
    session.events.clear();
    let second = session.show("/second", RULER)?;
    session.title(second, "w 400")?;
    session.never("another size of the first page", |event| {
        title_of(event, first)
    })?;
    zoom(session, &url, 0.5);
    session.title(first, "w 1600")?;
    session.title(second, "w 1600")
}

fn another_site_keeps_its_own_zoom(session: &mut Session) -> Outcome {
    let url = session.server.page("/ours", RULER);
    zoom(session, &url, 2.0);
    let tab = session.show("/ours", RULER)?;
    session.title(tab, "w 400")?;
    let elsewhere = session.server.address("localhost", "/ours");
    go(session, tab, elsewhere);
    session.title(tab, "w 800")?;
    go(session, tab, url);
    session.title(tab, "w 400")
}

fn another_profile_keeps_its_own_zoom(session: &mut Session) -> Outcome {
    let url = session.server.page("/profiles", RULER);
    zoom(session, &url, 2.0);
    let ours = session.open(&url);
    session.title(ours, "w 400")?;
    let theirs = session.open_in(&url, OTHER);
    session.title(theirs, "w 800")
}

/// Turns the wheel by one notch, away from the user.
fn turn_with_control(session: &mut Session, tab: TabId) {
    let modifiers = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    session.input(
        tab,
        PageInput::Wheel {
            position: Point::new(200.0, 200.0),
            delta: Point::new(0.0, 120.0),
            precise: false,
            modifiers,
        },
    );
}

fn zoomed(event: &EngineEvent, tab: TabId) -> Option<u32> {
    match event {
        EngineEvent::ZoomChanged { tab: of, factor } if *of == tab => Some(zoom_percent(*factor)),
        _ => None,
    }
}

/// On macOS the wheel never zooms, whatever is held: Chromium follows the other applications.
const fn wheel_zooms() -> bool {
    cfg!(not(target_os = "macos"))
}

fn the_wheel_turned_with_control_zooms_the_site_and_says_so(session: &mut Session) -> Outcome {
    if !wheel_zooms() {
        return Ok(());
    }
    let tab = session.show("/turned", RULER)?;
    session.title(tab, "w 800")?;
    turn_with_control(session, tab);
    let percent = session.event("a new zoom", |event| zoomed(event, tab))?;
    ensure!(percent == 110, "zoomed to {percent} %");
    turn_with_control(session, tab);
    let percent = session.event("another zoom", |event| zoomed(event, tab))?;
    ensure!(percent == 125, "zoomed to {percent} %");
    session.title(tab, "w 640")?;
    // What the application answers is what the page already has.
    let url = session.server.page("/turned-next", RULER);
    zoom(session, &url, 1.25);
    session.never("an echo", |event| zoomed(event, tab))?;
    go(session, tab, url);
    session.title(tab, "w 640")
}

/// Maps and drawings zoom by themselves.
fn a_page_may_keep_the_wheel_to_itself(session: &mut Session) -> Outcome {
    let html = "<script>addEventListener('wheel', event => {
        event.preventDefault(); document.title = 'kept' }, { passive: false })</script>";
    let tab = session.show("/kept", html)?;
    turn_with_control(session, tab);
    session.title(tab, "kept")?;
    session.never("a zoom of the site", |event| zoomed(event, tab))
}

/// What Chromium shows in place of the site has a size too.
fn leaving_for_a_site_that_does_not_answer_changes_no_zoom(session: &mut Session) -> Outcome {
    if !wheel_zooms() {
        return Ok(());
    }
    let tab = session.show("/left", RULER)?;
    turn_with_control(session, tab);
    session.event("a zoom", |event| zoomed(event, tab))?;
    go(session, tab, "http://127.0.0.1:1/".into());
    session.wait("a failure", |session| {
        let failed = |event: &EngineEvent| matches!(event, EngineEvent::LoadFailed { .. });
        session.events.iter().any(failed).then_some(())
    })?;
    session.never("another zoom", |event| zoomed(event, tab))
}

/// The viewer has a zoom of its own.
fn the_wheel_does_not_make_the_size_of_a_pdf_that_of_its_site(session: &mut Session) -> Outcome {
    let sheet = Response::of("application/pdf", super::documents::sheet());
    let url = session.server.publish("/turned.pdf", sheet);
    let tab = session.open_in(&url, STORAGE);
    // With so much room, the sheet starts at its natural size, like sites do.
    let (size, scale) = (Size::new(1_500.0, 1_300.0), 1.0);
    session.request(EngineRequest::Resize { tab, size, scale });
    session.picture(tab, "the sheet", |picture| {
        let (x, y) = (picture.width / 2, picture.height * 3 / 4);
        picture.width == 1_500 && picture.color(x, y) == [255, 0, 0]
    })?;
    for _ in 0..3 {
        turn_with_control(session, tab);
    }
    session.never("a zoom of the site", |event| zoomed(event, tab))
}
