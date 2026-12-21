//! Developer automation. Run `cargo xtask <task>`.
#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command-line tool talks"
)]

mod architecture;

use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let outcome = match std::env::args().nth(1).as_deref() {
        Some("architecture") => check_architecture(),
        _ => Err("usage: cargo xtask architecture".into()),
    };
    match outcome {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn check_architecture() -> Result<String, String> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .map_err(|error| format!("cannot run cargo metadata: {error}"))?;
    let metadata = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("cannot read cargo metadata: {error}"))?;
    let violations = architecture::violations(&architecture::graph(&metadata));
    if violations.is_empty() {
        Ok("architecture: every dependency points the right way".into())
    } else {
        Err(violations.join("\n"))
    }
}
