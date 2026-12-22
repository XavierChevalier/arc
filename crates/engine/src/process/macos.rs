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
        explain();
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

/// Whoever starts the program with `cargo run` would otherwise see it end without a word.
#[expect(clippy::print_stderr, reason = "nothing else is ready to tell it")]
fn explain() {
    eprintln!(
        "Chromium's framework is not beside this program: on macOS it only starts from an \
         application bundle, which `cargo xtask bundle` makes."
    );
}

/// From the distribution the program was built with: tests have no bundle.
#[cfg(test)]
pub(super) fn load_for_a_test() {
    use std::os::unix::ffi::OsStrExt as _;
    static LOADED: std::sync::Once = std::sync::Once::new();
    LOADED.call_once(|| {
        let framework = cef::sys::get_cef_dir()
            .unwrap()
            .join(cef::sys::FRAMEWORK_PATH);
        let path = std::ffi::CString::new(framework.as_os_str().as_bytes()).unwrap();
        #[expect(unsafe_code, reason = "the path is asked for by its first character")]
        // SAFETY: the pointer comes from a string that outlives the call.
        let first = unsafe { &*path.as_ptr() };
        assert_eq!(cef::load_library(Some(first)), 1);
    });
}
