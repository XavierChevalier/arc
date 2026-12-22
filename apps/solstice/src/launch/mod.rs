//! From the command line to the running loop.

mod arguments;
mod data;
mod languages;

pub use data::Data;

use crate::desktop::{Application, Dialogs, Signal, icon};
use crate::host::{Host, Printer, System};
use crate::shell::{Outfit, Shell};
use arguments::Arguments;
use languages::accepted_languages;
use solstice_application::ports::storage::StorageError;
use solstice_application::ports::system::{Preferences as _, SystemPreferences};
use solstice_engine::{CefEngine, Display, EngineOptions, Sandbox, StartError, Wake};
use solstice_platform::{
    InstanceListener, PreferencesWatcher, Reporter, SystemClipboard, SystemDesktop, SystemDialogs,
    SystemNotifier, TerminationWatcher, UserFolders, WebFetcher, hand_over,
    invitation_of_the_launch,
};
use solstice_storage::{Directories, InstanceLock, SystemKeychain, Vault};
use solstice_ui::Fonts;
use std::cell::RefCell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use std::{env, io};
use thiserror::Error;
use tracing_subscriber::EnvFilter;
use winit::error::EventLoopError;
use winit::event_loop::{EventLoop, EventLoopProxy};

/// What is written about the running browser unless `SOLSTICE_LOG` says otherwise.
const USUAL_LOG: &str = "warn,solstice=info,solstice_app=info";
/// The other instance may be starting, or leaving.
const ATTEMPTS: u32 = 20;
const PAUSE: Duration = Duration::from_millis(150);

#[derive(Debug, Error)]
enum LaunchError {
    #[error("this user has no home directory")]
    NoHome,
    #[error("the data of the browser cannot be used: {0}")]
    Data(#[from] StorageError),
    #[error("another browser uses the same data, and does not answer")]
    Busy,
    #[error("no desktop can be reached: {0}")]
    Desktop(#[from] EventLoopError),
    #[error("Chromium did not start: {0}")]
    Engine(#[from] StartError),
    #[error("{0}")]
    Stopped(String),
}

/// Runs the browser until the user leaves it.
pub fn run() -> ExitCode {
    // Before anything else: Chromium starts this program again for its other processes.
    if let Some(code) = solstice_engine::run_subprocess_if_needed() {
        return code;
    }
    let here = env::current_dir().unwrap_or_default();
    let arguments = Arguments::parse(env::args_os().skip(1), &here);
    if arguments.shows_version {
        say_version();
        return ExitCode::SUCCESS;
    }
    start_log();
    match launch(arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "Solstice cannot run");
            ExitCode::FAILURE
        }
    }
}

#[expect(clippy::print_stdout, reason = "it is what was asked for")]
fn say_version() {
    println!("Solstice {}", env!("CARGO_PKG_VERSION"));
}

fn start_log() {
    let filter = EnvFilter::try_from_env("SOLSTICE_LOG").unwrap_or_else(|_| USUAL_LOG.into());
    let log = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(io::stderr);
    if log.try_init().is_err() {
        // Somebody listens already: nothing is lost.
    }
}

fn launch(arguments: Arguments) -> Result<(), LaunchError> {
    let folders = UserFolders::find().ok_or(LaunchError::NoHome)?;
    let directories = match &arguments.directory {
        Some(root) => Directories::rooted_at(root),
        None => Directories::for_user().ok_or(LaunchError::NoHome)?,
    };
    directories.create()?;
    let invited = invitation_of_the_launch();
    let lock = lock_or_hand_over(&directories, &arguments.addresses, invited.as_deref())?;
    let Some(_lock) = lock else {
        return Ok(());
    };
    let event_loop = event_loop()?;
    let signals = event_loop.create_proxy();
    let wake = waker(&signals);
    let (reporter, events) = {
        let wake = Arc::clone(&wake);
        Reporter::new(move || wake())
    };
    if let Some(token) = invited {
        reporter.invite(token);
    }
    let invitation = reporter.invitation();
    let _listener = InstanceListener::start(directories.runtime(), reporter.clone())
        .inspect_err(|error| tracing::warn!(%error, "later launches will not find this one"));
    #[cfg(target_os = "macos")]
    let _receiver = solstice_platform::AddressReceiver::new(reporter.clone())
        .inspect_err(|error| tracing::warn!(%error, "the system cannot send addresses"));
    let watcher = PreferencesWatcher::new(reporter.clone());
    let preferences = watcher.preferences();
    let fonts = load_fonts(preferences.locale.clone());
    let data = Data::load(&directories)?;
    let engine = CefEngine::start(&engine_options(
        &directories,
        &arguments,
        &preferences,
        &data,
        &signals,
    ))?;
    let _end = termination_watcher(&signals)
        .inspect_err(|error| tracing::warn!(%error, "the end of the session will be abrupt"));
    let dialogs = Dialogs(Rc::new(RefCell::new(SystemDialogs::new(reporter.clone()))));
    let system = System {
        clipboard: Box::new(SystemClipboard::new()),
        dialogs: Box::new(dialogs.clone()),
        fetcher: Box::new(WebFetcher::new(reporter.clone())),
        desktop: Box::new(SystemDesktop::new(reporter.clone())),
        notifier: Box::new(SystemNotifier::new(reporter.clone())),
        printer: Box::new(Paper::default()),
        menu_bar: menu_bar(reporter),
        events,
    };
    let passwords = directories.passwords();
    let start = move |host: &mut dyn Host| {
        let outfit = Outfit {
            directories,
            folders,
            data,
            open_vault: Box::new(move || Vault::open(&passwords, SystemKeychain)),
            fonts: fonts.join().unwrap_or_else(|_| Fonts::embedded()),
            preferences,
            addresses: arguments.addresses,
            wake,
        };
        Shell::start(outfit, Box::new(engine), host)
    };
    let start = Box::new(start);
    let mut application = Application::new(system, dialogs, signals, icon(), invitation, start);
    event_loop.run_app(&mut application)?;
    application
        .failure()
        .map_or(Ok(()), |reason| Err(LaunchError::Stopped(reason)))
}

fn event_loop() -> Result<EventLoop<Signal>, LaunchError> {
    // Chromium needs an application of its own kind, created before winit makes a plain one.
    #[cfg(target_os = "macos")]
    solstice_engine::prepare_application()?;
    let mut builder = EventLoop::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::EventLoopBuilderExtMacOS as _;
        // Ours takes its place.
        builder.with_default_menu(false);
    }
    Ok(builder.build()?)
}

/// The lock on the data, or `None` when a running browser took over.
fn lock_or_hand_over(
    directories: &Directories,
    addresses: &[String],
    invitation: Option<&str>,
) -> Result<Option<InstanceLock>, LaunchError> {
    for _ in 0..ATTEMPTS {
        if let Some(lock) = InstanceLock::acquire(directories.data())? {
            return Ok(Some(lock));
        }
        match hand_over(directories.runtime(), addresses, invitation) {
            Ok(()) => return Ok(None),
            Err(error) => tracing::info!(%error, "the running browser does not answer yet"),
        }
        thread::sleep(PAUSE);
    }
    Err(LaunchError::Busy)
}

fn waker(signals: &EventLoopProxy<Signal>) -> Arc<dyn Fn() + Send + Sync> {
    let signals = signals.clone();
    Arc::new(move || {
        // Too late if the loop is over: nobody has anything to do any more.
        let _ = signals.send_event(Signal::Wake);
    })
}

fn termination_watcher(signals: &EventLoopProxy<Signal>) -> io::Result<TerminationWatcher> {
    let signals = signals.clone();
    TerminationWatcher::new(move || drop(signals.send_event(Signal::Leave)))
}

/// The folders of fonts are long to read: it is done while Chromium starts.
fn load_fonts(locale: String) -> JoinHandle<Fonts> {
    thread::spawn(move || Fonts::with_system(locale))
}

fn engine_options(
    directories: &Directories,
    arguments: &Arguments,
    preferences: &SystemPreferences,
    data: &Data,
    signals: &EventLoopProxy<Signal>,
) -> EngineOptions {
    let signals = signals.clone();
    let wake = Wake::new(move |delay| {
        let _ = signals.send_event(Signal::Engine(Instant::now() + delay));
    });
    let sandbox = if arguments.no_sandbox {
        tracing::warn!("sites are not isolated from this computer");
        Sandbox::Disabled
    } else {
        Sandbox::Enabled
    };
    EngineOptions {
        locale: preferences.locale.clone(),
        accept_languages: accepted_languages(&preferences.locale),
        sandbox,
        display: display(),
        first_download: data.first_download(),
        ..EngineOptions::new(directories.browser_profiles(), wake)
    }
}

/// The display server of pages, which may not be the one of our windows.
#[cfg(target_os = "linux")]
fn display() -> Display {
    if solstice_platform::has_x11() {
        Display::System
    } else {
        tracing::info!("pages keep their clipboard for themselves: Xwayland is missing");
        Display::Wayland
    }
}

#[cfg(target_os = "macos")]
const fn display() -> Display {
    Display::System
}

#[cfg(target_os = "macos")]
#[expect(clippy::unnecessary_wraps, reason = "other systems have none")]
fn menu_bar(reporter: Reporter) -> Option<Box<dyn solstice_application::ports::system::MenuBar>> {
    Some(Box::new(solstice_platform::SystemMenuBar::new(reporter)))
}

#[cfg(not(target_os = "macos"))]
fn menu_bar(_: Reporter) -> Option<Box<dyn solstice_application::ports::system::MenuBar>> {
    None
}

/// The print dialog.
#[derive(Debug, Default)]
struct Paper(solstice_platform::SystemPrinter);

impl Printer for Paper {
    fn print(&mut self, file: PathBuf) {
        self.0.print(file, "Solstice");
    }
}
