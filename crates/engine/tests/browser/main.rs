//! Behaviour of the engine with a real Chromium. One process for everything: Chromium starts once.
//!
//! Arguments that are not options select the checks whose name contains one of them.

#![expect(
    clippy::print_stdout,
    reason = "the outcome of the checks is for people to read"
)]

mod checks;
mod gestures;
mod network_log;
mod pictures;
mod server;
mod session;
mod sound;
mod traces;
mod visit;

use session::{Outcome, SKIPPED, Session};
use solstice_engine::{Display, EngineOptions, Graphics, Sandbox, run_subprocess_if_needed};
use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    if cfg!(target_os = "macos") {
        println!("skipped: Chromium only starts from an application bundle on macOS");
        return ExitCode::SUCCESS;
    }
    if let Some(code) = run_subprocess_if_needed() {
        return code;
    }
    if let Some((directory, steps)) = visit::asked() {
        return visit::run(&directory, &steps);
    }
    if let Some(name) = sound::asked() {
        return checks::hearing(&name).map_or(ExitCode::FAILURE, sound::run);
    }
    let wanted: Vec<String> = std::env::args()
        .skip(1)
        .filter(|argument| !argument.starts_with('-'))
        .collect();
    let checks: Vec<checks::Check> = checks::all()
        .into_iter()
        .filter(|(name, _)| wanted.is_empty() || wanted.iter().any(|part| name.contains(part)))
        .collect();
    match run(&checks) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(failures) => {
            println!("\n{failures} of {} checks failed", checks.len());
            ExitCode::FAILURE
        }
        Err(error) => {
            println!("the engine did not start: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(checks: &[checks::Check]) -> Result<usize, String> {
    let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
    let mut session = Session::start(directory.path(), logged)?;
    let mut failures = 0;
    println!("\nrunning {} checks, sandbox {:?}", checks.len(), sandbox());
    for (name, check) in checks {
        let start = Instant::now();
        let outcome: Outcome = check(&mut session);
        session.tidy();
        let time = start.elapsed().as_millis();
        match outcome {
            Ok(()) => println!("check {name} ... ok ({time} ms)"),
            Err(problem) if problem.starts_with(SKIPPED) => println!("check {name} ... {problem}"),
            Err(problem) => {
                failures += 1;
                println!("check {name} ... FAILED ({time} ms)\n    {problem}");
            }
        }
    }
    drop(session);
    let strangers = network_log::strangers(&directory.path().join("network.json"))?;
    if strangers.is_empty() {
        println!("check nothing_leaves_this_machine ... ok");
    } else {
        failures += 1;
        println!("check nothing_leaves_this_machine ... FAILED\n    {strangers:#?}");
    }
    let engine = directory.path().join("engine");
    let mut traces = Vec::new();
    for site in traces::CLEARED_SITES {
        let files = traces::files_that_name(site, &engine).map_err(|error| error.to_string())?;
        traces.extend(files.into_iter().map(|file| (site, file)));
    }
    if traces.is_empty() {
        println!("check nothing_remains_of_what_was_cleared ... ok");
    } else {
        failures += 1;
        println!("check nothing_remains_of_what_was_cleared ... FAILED\n    {traces:#?}");
    }
    Ok(failures)
}

/// Nearly everything is checked without a display server. The few checks that need one use it when
/// there is one: run the tests with `xvfb-run` to have them all.
fn has_display() -> bool {
    ["DISPLAY", "WAYLAND_DISPLAY"]
        .iter()
        .any(|name| std::env::var_os(name).is_some())
}

/// Keeps a log of everything Chromium asks of the network.
fn logged(options: EngineOptions) -> EngineOptions {
    let log = options.data_directory.with_file_name("network.json");
    let mut options = bare(options);
    options.extra_switches.push((
        "log-net-log".into(),
        Some(log.to_string_lossy().into_owned()),
    ));
    options
}

/// The sandbox starts neither for root, whom containers run tests as, nor where the system keeps
/// ordinary users from making namespaces.
fn sandbox() -> Sandbox {
    let read = |path| std::fs::read_to_string(path).unwrap_or_default();
    let is_root = read("/proc/self/status")
        .lines()
        .any(|line| line.starts_with("Uid:\t0"));
    let restricted = read("/proc/sys/kernel/apparmor_restrict_unprivileged_userns");
    if is_root || restricted.trim() == "1" {
        Sandbox::Disabled
    } else {
        Sandbox::Enabled
    }
}

fn bare(options: EngineOptions) -> EngineOptions {
    EngineOptions {
        sandbox: sandbox(),
        display: if has_display() {
            Display::System
        } else {
            Display::None
        },
        graphics: Graphics::Software,
        extra_switches: vec![
            ("use-fake-device-for-media-stream".into(), None),
            // Sites that are neither secure nor the machine itself, without leaving it.
            (
                "host-resolver-rules".into(),
                Some("MAP *.test 127.0.0.1".into()),
            ),
        ],
        ..options
    }
}
