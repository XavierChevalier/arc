//! What was pointed at in a page, shown by its developer tools.

use super::checks;
use crate::session::{Outcome, STORAGE, Session, ensure, title_of};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_domain::geometry::Point;
use solstice_domain::ids::TabId;
use solstice_domain::page::{Disposition, Zooms};
use std::time::{Duration, Instant};

checks![
    the_tools_show_what_was_pointed_at_and_stay_open,
    what_is_pointed_at_is_found_in_a_page_scrolled_and_zoomed,
    the_tools_show_what_was_pointed_at_in_another_site,
];

/// Three things, far from each other. A page tells what its developer tools do to it, even when
/// another one shows it.
const PAGE: &str = "<style>button { position: absolute; width: 80px; height: 40px }</style>
    <body style='margin:0;height:4000px'>
    <button id=first style='left:20px;top:20px'>1</button>
    <button id=second style='left:20px;top:120px'>2</button>
    <button id=deep style='left:300px;top:1100px'>3</button>
    <script>new MutationObserver(all => top.postMessage(all[0].target.id, '*'))
        .observe(document, { subtree: true, attributeFilter: ['class'] });
    onmessage = event => document.title = `hidden ${event.data}`</script>";

/// Points at a place of the page. Answers with the address of the tools. They are asked for each
/// time, since only the application knows whether they are on screen.
fn inspect(session: &mut Session, tab: TabId, x: f32, y: f32) -> Result<String, String> {
    let position = Point::new(x, y);
    session.request(EngineRequest::Inspect { tab, position });
    let (url, disposition) = session.event("the tools to be asked for", |event| match event {
        EngineEvent::OpenRequested {
            opener,
            url,
            disposition,
            user_gesture: true,
        } if *opener == tab => Some((url.clone(), *disposition)),
        _ => None,
    })?;
    let beside = disposition == Disposition::Split;
    ensure!(beside, "opens as {disposition:?}");
    Ok(url)
}

/// Waits until the tools show an element. On a press of H they hide the one they show, or show it
/// again, and the page tells which one that was.
fn is_shown(session: &mut Session, tools: TabId, page: TabId, id: &str) -> Outcome {
    let expected = format!("hidden {id}");
    let mut pressed: Option<Instant> = None;
    session.wait(&format!("{id} to be shown"), |session| {
        let mut titles = session.events.iter().filter_map(|it| title_of(it, page));
        if titles.any(|title| title == expected) {
            return Some(());
        }
        // Until they are ready, nobody hears it.
        if pressed.is_none_or(|last| last.elapsed() > Duration::from_millis(300)) {
            session.press(tools, 0x48, Some("h"), <_>::default());
            pressed = Some(Instant::now());
        }
        None
    })
}

fn the_tools_show_what_was_pointed_at_and_stay_open(session: &mut Session) -> Outcome {
    let tab = session.show("/pointed", PAGE)?;
    let url = inspect(session, tab, 40.0, 140.0)?;
    let tools = session.open(&url);
    is_shown(session, tools, tab, "second")?;
    inspect(session, tab, 40.0, 40.0)?;
    is_shown(session, tools, tab, "first")
}

fn what_is_pointed_at_is_found_in_a_page_scrolled_and_zoomed(session: &mut Session) -> Outcome {
    let html = format!("{PAGE}<script>scrollTo(0, 1000)</script>");
    let tab = session.show("/pointed-deep", &html)?;
    let mut zooms = Zooms::default();
    let address = session.server.page("/pointed-deep", &html);
    zooms.set(STORAGE.profile(), &address, 1.5);
    session.request(EngineRequest::SetZooms(zooms));
    session.obeyed(tab)?;
    let url = inspect(session, tab, 480.0, 180.0)?;
    let tools = session.open(&url);
    is_shown(session, tools, tab, "deep")
}

fn the_tools_show_what_was_pointed_at_in_another_site(session: &mut Session) -> Outcome {
    session.server.page("/pointed-inner", PAGE);
    let inner = session.server.address("localhost", "/pointed-inner");
    let html = format!(
        "<body style='margin:0'><iframe src='{inner}' style='position:absolute;left:100px;top:50px;
            width:200px;height:200px;border:5px solid;padding:10px'></iframe>
        <script>onmessage = event => document.title = `hidden ${{event.data}}`</script>"
    );
    let tab = session.show("/pointed-outer", &html)?;
    session.obeyed(tab)?;
    let url = inspect(session, tab, 155.0, 205.0)?;
    let tools = session.open(&url);
    is_shown(session, tools, tab, "second")
}
