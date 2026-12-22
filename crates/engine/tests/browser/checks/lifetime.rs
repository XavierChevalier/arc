use super::checks;
use crate::session::{Outcome, Session, ensure};
use crate::visit;
use std::path::Path;

checks![
    the_engine_stops_in_order_and_remembers_everything,
    two_engines_cannot_share_their_data,
];

const DIARY: &str = "<script>
    const before = `was [${localStorage.kept}] [${document.cookie}]`;
    localStorage.kept = 'here'; document.cookie = 'crumb=here;max-age=9999';
    // Last: the engine stops as soon as it hears this.
    document.title = before;</script>";

/// Runs an engine in another process. Gives its exit code and what it had to say.
pub(super) fn visit(
    session: &mut Session,
    directory: &Path,
    steps: &[&str],
) -> Result<(Option<i32>, String), String> {
    let mut child = visit::begin(directory, steps)?;
    session.wait("the other process to end", |_| {
        child.try_wait().ok().flatten()
    })?;
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    let said = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    Ok((output.status.code(), said))
}

fn the_engine_stops_in_order_and_remembers_everything(session: &mut Session) -> Outcome {
    let url = session.server.page("/diary", DIARY);
    let directory = session.directory.join("another life");
    let first = visit(session, &directory, &[&url])?;
    ensure!(
        first == (Some(0), "was [undefined] []".into()),
        "first {first:?}"
    );
    // It stopped right after the page wrote, without a chance to save at its own pace.
    let second = visit(session, &directory, &[&url])?;
    ensure!(
        second == (Some(0), "was [here] [crumb=here]".into()),
        "then {second:?}"
    );
    Ok(())
}

fn two_engines_cannot_share_their_data(session: &mut Session) -> Outcome {
    let url = session.server.page("/diary", DIARY);
    let directory = session.directory.clone();
    let (code, said) = visit(session, &directory, &[&url])?;
    ensure!(
        code == Some(2) && said.contains("did not start"),
        "{code:?}: {said}"
    );
    ensure!(
        session.events.is_empty(),
        "the first engine noticed: {:?}",
        session.events
    );
    let tab = session.show("/undisturbed", "<title>still here</title>")?;
    session.title(tab, "still here")
}
