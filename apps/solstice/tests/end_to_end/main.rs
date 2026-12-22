//! The whole browser: the interface, the core and a real Chromium, without a screen.
//!
//! Each check is a scenario in one or several acts. An act is a process of its own, because
//! Chromium starts only once per process: it launches the browser, uses it the way a person does,
//! by role and by name, then leaves it. The acts of a scenario share a directory, like the launches
//! of the browser of one user.
//!
//! Arguments that are not options select the checks whose name contains one of them.

#![expect(
    clippy::print_stdout,
    reason = "the outcome of the checks is for people to read"
)]
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a check that goes wrong should stop at once"
)]

mod act;
mod checks;
mod elements;
mod gestures;
mod page;
mod session;
mod theater;

use std::process::ExitCode;

fn main() -> ExitCode {
    if cfg!(target_os = "macos") {
        println!("skipped: Chromium only starts from an application bundle on macOS");
        return ExitCode::SUCCESS;
    }
    // Chromium starts this program again for its other processes.
    if let Some(code) = solstice_engine::run_subprocess_if_needed() {
        return code;
    }
    if let Some(asked) = act::Asked::from_command_line() {
        return asked.play();
    }
    let wanted: Vec<String> = std::env::args()
        .skip(1)
        .filter(|argument| !argument.starts_with('-'))
        .collect();
    let mut checks = checks::all();
    checks.retain(|check| wanted.is_empty() || wanted.iter().any(|part| check.name.contains(part)));
    theater::run(&checks)
}
