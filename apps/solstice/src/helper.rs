//! The other processes of Chromium on macOS, each in a small application of its own: they enter
//! their sandbox first, and only then load anything. Elsewhere the browser itself is started
//! again, and this program is not packaged.

use std::process::ExitCode;

fn main() -> ExitCode {
    // Started by anybody but Chromium, it has nothing to do.
    solstice_engine::run_subprocess_if_needed().unwrap_or(ExitCode::FAILURE)
}
