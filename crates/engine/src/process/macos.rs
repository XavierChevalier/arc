//! On macOS Chromium lives in a framework of the application bundle, loaded by hand, and its
//! other processes are helper bundles that enter the sandbox before they load it.

use cef::args::Args;
use cef::library_loader::LibraryLoader;
use cef::sandbox::Sandbox;

/// Loads the framework, after entering the sandbox when this is a helper. Returns whether it was
/// found.
pub(super) fn prepare() -> bool {
    let helper = std::env::args().any(|argument| argument.starts_with("--type="));
    if helper && !std::env::args().any(|argument| argument == "--no-sandbox") {
        let mut sandbox = Sandbox::new();
        sandbox.initialize(Args::new().as_main_args());
        // Leaving the sandbox is not an option: it lasts as long as the process.
        std::mem::forget(sandbox);
    }
    let Ok(executable) = std::env::current_exe() else {
        return false;
    };
    if !framework_exists(&executable, helper) {
        return false;
    }
    let loader = LibraryLoader::new(&executable, helper);
    let loaded = loader.load();
    // Everything below this point calls into the framework, until the process ends.
    std::mem::forget(loader);
    loaded
}

/// The loader panics when the framework is missing, which is worth a proper error instead.
fn framework_exists(executable: &std::path::Path, helper: bool) -> bool {
    let from = if helper { "../../.." } else { "../Frameworks" };
    executable.parent().is_some_and(|directory| {
        directory
            .join(from)
            .join("Chromium Embedded Framework.framework")
            .exists()
    })
}
