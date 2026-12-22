//! The program as users start it, on a display of its own.
//!
//! What needs a display is skipped where `Xvfb` is not installed.

#![cfg(target_os = "linux")]
// Elsewhere nothing is left of this file, and nothing is unexpected.
#![cfg_attr(
    target_os = "linux",
    expect(
        clippy::expect_used,
        reason = "a test that goes wrong should stop at once"
    )
)]

mod clipboard;
mod display;
mod neighbour;

use display::Display;
use neighbour::Neighbour;
use solstice_app::launch::Data;
use solstice_application::ports::storage::{DocumentKey, Documents as _};
use solstice_domain::settings::{ExternalLinkTarget, Settings};
use solstice_platform::hand_over;
use solstice_storage::Directories;
use solstice_testkit::sandbox;
use solstice_testkit::web_server::{Site, WebServer};
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const PROGRAM: &str = env!("CARGO_BIN_EXE_solstice");
/// Long enough for a busy machine.
const PATIENCE: Duration = Duration::from_secs(90);
const GLANCE: Duration = Duration::from_millis(50);
/// Rare in an interface, and in a sky.
const COLOR: [u8; 3] = [255, 0, 255];

fn wait<T>(what: &str, mut find: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Some(found) = find() {
            return found;
        }
        assert!(Instant::now() < deadline, "waited in vain for {what}");
        thread::sleep(GLANCE);
    }
}

/// A running browser, stopped at the end whatever happens.
struct Running(Child);

impl Running {
    fn start(directory: &Path, display: &Display, address: &str) -> Self {
        Self::start_with(directory, display, address, |_| {})
    }

    fn start_with(
        directory: &Path,
        display: &Display,
        address: &str,
        change: impl FnOnce(&mut Command),
    ) -> Self {
        let mut command = Command::new(PROGRAM);
        command
            .arg("--directory")
            .arg(directory)
            .args((!sandbox::is_possible()).then_some("--no-sandbox"))
            .arg(address)
            .env("DISPLAY", display.name())
            .env_remove("WAYLAND_DISPLAY")
            // Nobody listens there: the test speaks to this machine only.
            .env("https_proxy", "http://127.0.0.1:1")
            .env("HTTPS_PROXY", "http://127.0.0.1:1")
            .stdin(Stdio::null());
        change(&mut command);
        Self(command.spawn().expect("the program"))
    }

    fn end(&mut self) -> ExitStatus {
        wait("the end of the program", || {
            self.0.try_wait().expect("a process")
        })
    }

    /// What the system does when the session of the user ends.
    fn ask_to_leave(&self) {
        let number = self.0.id().to_string();
        let sent = Command::new("kill").args(["-TERM", &number]).status();
        assert!(sent.expect("a system with kill").success());
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Too late when it ended by itself, which is what the tests want.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Links given by other programs become tabs, as the user chose.
fn choose_tabs(directories: &Directories) {
    let data = Data::load(directories).expect("a usable directory");
    let settings = Settings {
        external_links: ExternalLinkTarget::ActiveSpace,
        ..Settings::default()
    };
    data.documents.save(DocumentKey::Settings, settings);
    assert!(data.documents.flush().is_empty());
}

/// One that fills the display with a color, and another.
fn two_pages() -> WebServer {
    let [red, green, blue] = COLOR;
    let sheet = format!("<title>Sheet</title><body style='background: rgb({red} {green} {blue})'>");
    let site = Site::new()
        .page("/first", sheet)
        .page("/second", "<title>Second</title>");
    WebServer::start(site).expect("a free port")
}

fn wait_for_second(server: &WebServer) {
    wait("the second page", || {
        (!server.requests_for("/second").is_empty()).then_some(())
    });
}

#[test]
fn the_program_says_its_version_without_starting() {
    let answer = Command::new(PROGRAM).arg("--version").output();
    let answer = answer.expect("the program");
    let expected = format!("Solstice {}\n", env!("CARGO_PKG_VERSION"));
    assert!(answer.status.success());
    assert_eq!(String::from_utf8_lossy(&answer.stdout), expected);
}

#[test]
fn a_page_is_on_screen_then_everything_is_saved_when_the_session_ends() {
    let Some(display) = Display::start() else {
        eprintln!("skipped: Xvfb is not installed");
        return;
    };
    let server = two_pages();
    let directory = tempfile::tempdir().expect("a directory");
    let directories = Directories::rooted_at(directory.path());
    choose_tabs(&directories);
    let first = server.url("/first");
    let mut browser = Running::start(directory.path(), &display, &first);

    let shown = wait("the page on the display", || display.share_of(COLOR));
    assert!(shown > 0.3, "only {shown} of the display shows the page");

    // Another launch gives its address to the first one, and leaves.
    let second = server.url("/second");
    let mut other = Running::start(directory.path(), &display, &second);
    assert!(other.end().success());
    wait_for_second(&server);
    browser.ask_to_leave();
    assert!(browser.end().success());

    let saved = Data::load(&directories).expect("sane files");
    assert!(!saved.recovered);
    let workspace = saved.saved.workspace.expect("a saved workspace");
    for address in [first, second] {
        let is_there = workspace.tabs().any(|tab| tab.url == address);
        assert!(is_there, "{address} is not among the saved tabs");
    }
}

#[test]
fn a_window_that_was_minimized_is_drawn_again_when_it_is_back() {
    let Some(display) = Display::start() else {
        eprintln!("skipped: Xvfb is not installed");
        return;
    };
    let page = "<body style='background: rgb(255 0 255)'><script>
        document.onvisibilitychange = () => {
            fetch(document.hidden ? '/away' : '/back');
            document.body.style.background = 'rgb(0 255 255)';
        }</script>";
    let server = WebServer::start(Site::new().page("/", page)).expect("a free port");
    let directory = tempfile::tempdir().expect("a directory");
    choose_tabs(&Directories::rooted_at(directory.path()));
    let _browser = Running::start(directory.path(), &display, &server.url("/"));
    wait("the page on the display", || display.share_of(COLOR));

    let manager = Neighbour::on(&display.name()).expect("a display");
    let window = wait("the window", || manager.window().expect("a display"));
    manager.give_keyboard_to(window).expect("a window");
    manager.minimize(window).expect("a window");
    let asked = |path| (!server.requests_for(path).is_empty()).then_some(());
    wait("the page to know that it is hidden", || asked("/away"));
    manager.restore(window).expect("a window");
    wait("a new picture", || display.share_of([0, 255, 255]));
}

#[test]
fn a_launch_while_another_browser_ends_waits_for_its_turn() {
    let Some(display) = Display::start() else {
        eprintln!("skipped: Xvfb is not installed");
        return;
    };
    let server = two_pages();
    let directory = tempfile::tempdir().expect("a directory");
    let directories = Directories::rooted_at(directory.path());
    choose_tabs(&directories);
    let mut browser = Running::start(directory.path(), &display, &server.url("/first"));
    wait("the page on the display", || display.share_of(COLOR));

    browser.ask_to_leave();
    wait("the end of the window", || {
        display.share_of(COLOR).is_none().then_some(())
    });
    // It is still saving, and would never open what it is given.
    assert!(hand_over(directories.runtime(), &[], None).is_err());
    let mut other = Running::start(directory.path(), &display, &server.url("/second"));
    wait_for_second(&server);
    assert!(browser.end().success());
    other.ask_to_leave();
    assert!(other.end().success());
}

/// A program of the desktop that would show a message, and writes it down instead.
const ZENITY: &str = "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$0.said\"\n";

/// Starts the browser on settings that cannot be read, with `tools` as the only programs of the
/// desktop.
fn start_on_unreadable_settings(root: &Path, display: &Display, tools: &Path) -> ExitStatus {
    let directories = Directories::rooted_at(root);
    directories.create().expect("a usable directory");
    // Not even an administrator reads a directory as if it were a file.
    fs::create_dir(directories.documents().join("settings.json")).expect("a free name");
    let mut browser = Running::start_with(root, display, "https://example.com/", |command| {
        command
            .env("PATH", tools)
            .env("LC_ALL", "fr_FR.UTF-8")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .env_remove("XDG_RUNTIME_DIR");
    });
    browser.end()
}

#[test]
fn a_refused_launch_says_why_in_a_window_of_the_desktop() {
    let Some(display) = Display::start() else {
        eprintln!("skipped: Xvfb is not installed");
        return;
    };
    let root = tempfile::tempdir().expect("a directory");
    let tools = tempfile::tempdir().expect("a directory");
    let zenity = tools.path().join("zenity");
    fs::write(&zenity, ZENITY).expect("a script");
    fs::set_permissions(&zenity, Permissions::from_mode(0o755)).expect("our own file");
    let end = start_on_unreadable_settings(root.path(), &display, tools.path());
    assert!(!end.success());
    let said = fs::read_to_string(tools.path().join("zenity.said")).expect("a message");
    assert!(said.contains("Solstice ne peut pas démarrer"), "{said}");
    assert!(said.contains("settings.json"), "{said}");
}

#[test]
fn a_refused_launch_that_nobody_can_show_is_written_down() {
    let Some(display) = Display::start() else {
        eprintln!("skipped: Xvfb is not installed");
        return;
    };
    let root = tempfile::tempdir().expect("a directory");
    let nothing = tempfile::tempdir().expect("a directory");
    let end = start_on_unreadable_settings(root.path(), &display, nothing.path());
    assert!(!end.success());
    let data = Directories::rooted_at(root.path()).data().to_owned();
    let written = fs::read_to_string(data.join("refused-launch.txt")).expect("a trace");
    assert!(written.contains("settings.json"), "{written}");
}
