//! Chromium runs each site in a process of its own. This module starts and recognises them.

mod app;
#[cfg(target_os = "macos")]
mod application;
#[cfg(target_os = "linux")]
mod desktop;
#[cfg(target_os = "linux")]
mod locale;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod memory;
pub(crate) mod switches;

use crate::engine::options::{EngineOptions, Sandbox};
use crate::engine::profile;
use crate::strings::int;
use app::Application;
use cef::{App, CefString, LogSeverity, Settings, args::Args};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

#[cfg(target_os = "macos")]
pub use application::prepare_application;
#[cfg(target_os = "linux")]
pub(crate) use desktop::Desktop;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StartError {
    /// Chromium cannot start twice in the life of a process.
    #[error("the engine was already started in this process")]
    AlreadyStarted,
    #[error("the data directory must be an absolute path: {0}")]
    RelativeDataDirectory(String),
    /// Usually because another instance uses the same data directory.
    #[error("Chromium did not start (code {0})")]
    Refused(i32),
    #[error("Chromium's library could not be loaded")]
    LibraryNotFound,
    #[error("the application must be prepared on the main thread")]
    NotOnMainThread,
    /// Something created an application object that does not suit Chromium.
    #[error("another application object was created before ours")]
    ApplicationTaken,
}

/// The version of Chromium this program was built with, as people know it: `158.0.8127.108`.
pub fn chromium_version() -> String {
    use cef::sys::{
        CHROME_VERSION_BUILD, CHROME_VERSION_MAJOR, CHROME_VERSION_MINOR, CHROME_VERSION_PATCH,
    };
    let (major, minor) = (CHROME_VERSION_MAJOR, CHROME_VERSION_MINOR);
    let (build, patch) = (CHROME_VERSION_BUILD, CHROME_VERSION_PATCH);
    format!("{major}.{minor}.{build}.{patch}")
}

/// Must be the first thing `main` does. Chromium starts this same program again for its other
/// processes; for those, the work is done here and `main` must return the code at once.
///
/// On macOS the other processes are separate helper bundles, whose `main` is this one call.
pub fn run_subprocess_if_needed() -> Option<ExitCode> {
    #[cfg(target_os = "macos")]
    if !macos::prepare() {
        return Some(ExitCode::FAILURE);
    }
    #[cfg(target_os = "linux")]
    {
        locale::write_every_name();
        // Not this program itself: what it starts, such as the viewer of a file, would inherit it.
        if std::env::args().any(|argument| argument.starts_with("--type=")) {
            memory::never_write_down();
        }
    }
    declare_version();
    let args = Args::new();
    let code = cef::execute_process(Some(args.as_main_args()), None, std::ptr::null_mut());
    u8::try_from(code)
        .ok()
        .map(ExitCode::from)
        .or_else(|| (code >= 0).then_some(ExitCode::FAILURE))
}

/// Starts Chromium in this process, which becomes its interface thread.
pub(crate) fn initialize(options: &EngineOptions) -> Result<(), StartError> {
    if !options.data_directory.is_absolute() {
        let path = options.data_directory.display().to_string();
        return Err(StartError::RelativeDataDirectory(path));
    }
    // Chromium opens a profile of its own next to ours, and bases private storages on it.
    if let Err(error) = profile::prepare(&options.data_directory.join("Default")) {
        tracing::warn!(%error, "Chromium's own profile could not be prepared");
    }
    declare_version();
    let args = Args::new();
    let switches = Arc::new(switches::switches(options));
    let mut app: App = Application::new(switches, options.wake.clone());
    let started = cef::initialize(
        Some(args.as_main_args()),
        Some(&settings(options)),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    if started == 1 {
        Ok(())
    } else {
        Err(StartError::Refused(cef::get_exit_code()))
    }
}

fn settings(options: &EngineOptions) -> Settings {
    let mut settings = Settings {
        no_sandbox: int(options.sandbox == Sandbox::Disabled),
        windowless_rendering_enabled: 1,
        external_message_pump: 1,
        // Our own command line is for our user, not a way to weaken Chromium.
        command_line_args_disabled: 1,
        root_cache_path: path(&options.data_directory),
        cache_path: path(&options.data_directory.join("Default")),
        log_file: path(&options.data_directory.join("chromium.log")),
        log_severity: LogSeverity::ERROR,
        locale: text(&options.locale),
        accept_language_list: text(&options.accept_languages.join(",")),
        user_agent_product: text(options.user_agent_product.as_deref().unwrap_or_default()),
        remote_debugging_port: options.remote_debugging_port.map_or(0, i32::from),
        background_color: 0xffff_ffff,
        ..Settings::default()
    };
    if let Some(resources) = &options.resources {
        settings.resources_dir_path = path(resources);
        settings.locales_dir_path = path(&resources.join("locales"));
    }
    settings
}

/// Tells the library which version of its interface this program was built for. Must come before
/// any other call.
fn declare_version() {
    let _ = cef::api_hash(cef::sys::CEF_API_VERSION_LAST, 0);
}

fn path(path: &Path) -> CefString {
    text(&path.to_string_lossy())
}

fn text(text: &str) -> CefString {
    CefString::from(text)
}

/// Chromium is linked with programs on Linux; on macOS they load it by hand, and so does a test
/// that calls it, even for a string.
#[cfg(test)]
pub(crate) fn load_for_a_test() {
    #[cfg(target_os = "macos")]
    macos::load_for_a_test();
}
