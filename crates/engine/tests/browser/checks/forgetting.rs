//! What is left once something was cleared. Every check has a profile of its own: the others clear
//! theirs too.

use super::checks;
use super::lifetime::visit;
use crate::session::{Outcome, Session, ensure, title_of};
use crate::traces::{LEAVING_SITE, files_that_name};
use crate::visit::{FORGET_EVERYTHING, FORGET_VISITS};
use solstice_application::ports::engine::{EngineEvent, EngineRequest, StorageKind};
use solstice_domain::ids::{ProfileId, TabId};
use std::path::Path;

checks![
    what_sites_kept_can_be_cleared_after_the_history_alone_was,
    only_sites_that_kept_something_are_named_once_the_history_is_cleared,
    what_is_cleared_right_before_the_end_is_cleared,
    what_a_local_file_kept_is_cleared_with_everything,
    what_the_developer_tools_kept_is_cleared_with_everything,
    a_page_that_closes_has_no_last_word,
    a_site_is_known_as_soon_as_its_page_arrives,
];

const KEEP: &str = "<script>localStorage.kept = 'here'; document.title = 'was kept'</script>";
/// Looking must not write.
const LOOK: &str = "<script>document.title = `was [${localStorage.kept}]`</script>";

fn clear(session: &mut Session, profile: ProfileId, cookies: bool) {
    session.request(EngineRequest::ClearData {
        profile,
        origin: None,
        cookies,
        cache: cookies,
    });
}

fn close(session: &mut Session, tab: TabId) -> Outcome {
    session.request(EngineRequest::Close { tab });
    session.event("the page to close", |event| {
        matches!(event, EngineEvent::Closed { tab: t } if *t == tab).then_some(())
    })
}

/// Opens an address and closes it again once it said something.
fn say(session: &mut Session, url: &str, profile: ProfileId) -> Result<String, String> {
    let tab = session.open_in(url, StorageKind::Persistent(profile));
    let said = session.report(tab, "was ")?;
    close(session, tab)?;
    Ok(said)
}

/// Looks again and again until there is nothing to see: nobody tells when something is cleared.
fn forgets(session: &mut Session, url: &str, profile: ProfileId) -> Outcome {
    for _ in 0..20 {
        if say(session, url, profile)? == "[undefined]" {
            return Ok(());
        }
    }
    Err(format!("{url} still remembers"))
}

fn what_sites_kept_can_be_cleared_after_the_history_alone_was(session: &mut Session) -> Outcome {
    let profile = ProfileId(11);
    let (keep, look) = (
        session.server.page("/keeps", KEEP),
        session.server.page("/looks", LOOK),
    );
    say(session, &keep, profile)?;
    let kept = say(session, &look, profile)?;
    ensure!(kept == "[here]", "nothing was kept: {kept}");
    clear(session, profile, false);
    clear(session, profile, true);
    forgets(session, &look, profile)
}

/// Goes through `steps` in another process, with data of its own. Gives what the pages said.
fn live(session: &mut Session, directory: &Path, steps: &[&str]) -> Result<String, String> {
    let (code, said) = visit(session, directory, steps)?;
    ensure!(code == Some(0), "stopped with {code:?}: {said}");
    Ok(said)
}

fn leaves_no_trace(site: &str, directory: &Path) -> Outcome {
    let traces = files_that_name(site, directory).map_err(|error| error.to_string())?;
    ensure!(traces.is_empty(), "{site} is still in {traces:#?}");
    Ok(())
}

/// The engine writes down which sites to clear. That list must not be a history, and must still
/// hold what there is to clear.
fn only_sites_that_kept_something_are_named_once_the_history_is_cleared(
    session: &mut Session,
) -> Outcome {
    session.server.page("/passes", "<title>was there</title>");
    session.server.page("/keeps", KEEP);
    session.server.page("/looks", LOOK);
    let passes = session.server.address("passed.test", "/passes");
    let keeps = session.server.address("stayed.test", "/keeps");
    let looks = session.server.address("stayed.test", "/looks");
    let directory = session.directory.join("a life with a past");
    live(session, &directory, &[&passes, &keeps, FORGET_VISITS])?;
    leaves_no_trace("passed.test", &directory)?;
    let kept = live(session, &directory, &[&looks, FORGET_EVERYTHING])?;
    ensure!(kept == "was [here]", "it kept nothing: {kept}");
    let left = live(session, &directory, &[&looks])?;
    ensure!(left == "was [undefined]", "after everything went: {left}");
    Ok(())
}

fn what_is_cleared_right_before_the_end_is_cleared(session: &mut Session) -> Outcome {
    session.server.page("/keeps", KEEP);
    let keeps = session.server.address("stayed.test", "/keeps");
    let directory = session.directory.join("a life without a trace");
    live(session, &directory, &[&keeps, FORGET_EVERYTHING])?;
    leaves_no_trace("stayed.test", &directory)
}

fn what_a_local_file_kept_is_cleared_with_everything(session: &mut Session) -> Outcome {
    let profile = ProfileId(13);
    let local = |name: &str, html| -> Result<String, String> {
        let path = session.directory.join(name);
        std::fs::write(&path, html).map_err(|error| error.to_string())?;
        Ok(format!("file://{}", path.display()))
    };
    let (keep, look) = (local("keeps.html", KEEP)?, local("looks.html", LOOK)?);
    say(session, &keep, profile)?;
    let kept = say(session, &look, profile)?;
    ensure!(kept == "[here]", "nothing was kept: {kept}");
    clear(session, profile, true);
    forgets(session, &look, profile)
}

/// They keep their settings, and what was typed in their console, like a site would.
fn what_the_developer_tools_kept_is_cleared_with_everything(session: &mut Session) -> Outcome {
    let profile = ProfileId(14);
    let url = session
        .server
        .page("/examined", "<title>was examined</title>");
    let tab = session.open_in(&url, StorageKind::Persistent(profile));
    session.title(tab, "was examined")?;
    session.request(EngineRequest::ToggleDevTools { tab });
    let address = session.event("the tools to open", |event| match event {
        EngineEvent::OpenRequested { url, .. } => Some(url.clone()),
        _ => None,
    })?;
    let tools = session.open_in(&address, StorageKind::Persistent(profile));
    session.event("the tools to know the page", |event| {
        title_of(event, tools)?.ends_with("/examined").then_some(())
    })?;
    // They leave with the page, and Chromium writes down what they kept.
    close(session, tab)?;
    let place = session.directory.join("engine/profile-14");
    let keep = move |wanted: bool| {
        let named = files_that_name("devtools://devtools", &place);
        named.is_ok_and(|files| files.is_empty() != wanted)
    };
    session.wait("the tools to keep something", |_| keep(true).then_some(()))?;
    clear(session, profile, true);
    session.wait("the tools to forget it", |_| keep(false).then_some(()))
}

/// What closes and what is cleared are often decided together, as when a profile is deleted. The
/// files are looked at once Chromium stopped: see [`crate::traces`].
fn a_page_that_closes_has_no_last_word(session: &mut Session) -> Outcome {
    let profile = ProfileId(15);
    session.server.page(
        "/leaves",
        "<script>onpagehide = () => localStorage.last = 'word'; document.title = 'was there'</script>",
    );
    let url = session.server.address(LEAVING_SITE, "/leaves");
    let tab = session.open_in(&url, StorageKind::Persistent(profile));
    session.report(tab, "was ")?;
    session.request(EngineRequest::Close { tab });
    clear(session, profile, true);
    session.event("the page to close", |event| {
        matches!(event, EngineEvent::Closed { tab: t } if *t == tab).then_some(())
    })
}

/// The documents of a page are announced on their own time, sometimes after what they have to say.
/// A page that closes at its first word must be known by then. Once would prove little.
fn a_site_is_known_as_soon_as_its_page_arrives(session: &mut Session) -> Outcome {
    let place = session.directory.join("engine/profile-16");
    session.server.page("/arrives", "<title>was there</title>");
    for site in (0..10).map(|number| format!("arrival-{number}.test")) {
        let url = session.server.address(&site, "/arrives");
        session.open_in(&url, StorageKind::Persistent(ProfileId(16)));
        session.event("the page to arrive", |event| {
            matches!(event, EngineEvent::Navigated { url: there, .. } if *there == url)
                .then_some(())
        })?;
        let named = files_that_name(&site, &place).map_err(|error| error.to_string())?;
        // The cache, further down, names it too, but nobody reads that to know what to clear.
        let is_known = named.iter().any(|file| file.parent() == Some(&place));
        ensure!(is_known, "only {named:#?} name {site}");
    }
    Ok(())
}
