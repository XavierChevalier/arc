//! How large sites are shown.

use super::checks;
use crate::session::{Outcome, STORAGE, Session, title_of};
use solstice_application::ports::engine::{EngineRequest, StorageKind};
use solstice_domain::ids::{ProfileId, TabId};
use solstice_domain::page::Zooms;

checks![
    zoom_changes_the_size_of_things_and_stays_from_page_to_page,
    every_page_of_a_site_has_its_zoom,
    another_site_keeps_its_own_zoom,
    another_profile_keeps_its_own_zoom,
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
