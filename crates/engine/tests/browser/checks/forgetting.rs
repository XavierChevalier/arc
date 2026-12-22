//! What is left once something was cleared. Every check has a profile of its own: the others clear
//! theirs too.

use super::checks;
use crate::session::{Outcome, Session, ensure};
use solstice_application::ports::engine::{EngineEvent, EngineRequest, StorageKind};
use solstice_domain::ids::{ProfileId, TabId};

checks![what_sites_kept_can_be_cleared_after_the_history_alone_was,];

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
