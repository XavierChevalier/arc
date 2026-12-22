//! Opening things in other applications, and being the default browser.

use super::bus::Bus;
use super::desktop_entry::{self, ApplicationDirectories};
use super::programs::Programs;
use crate::addresses::{existing, external};
use crate::reporter::Reporter;
use solstice_application::ports::system::{DefaultBrowser, Desktop, SystemError, SystemEvent};
use std::env;
use std::io;
use std::path::Path;
use std::thread;
use url::Url;

const OPEN: &str = "xdg-open";
const SETTINGS: &str = "xdg-settings";
const PROPERTY: &str = "default-web-browser";

#[derive(Clone, Debug)]
pub struct SystemDesktop {
    reporter: Reporter,
    bus: Bus,
    programs: Programs,
    applications: Option<ApplicationDirectories>,
}

impl SystemDesktop {
    pub fn new(reporter: Reporter) -> Self {
        Self {
            reporter,
            bus: Bus::default(),
            programs: Programs::default(),
            applications: ApplicationDirectories::from_environment(|name| env::var_os(name)),
        }
    }

    /// D-Bus calls and the `xdg` scripts take too long for the thread of the interface.
    fn in_background(&self, work: impl FnOnce(&Self) + Send + 'static) {
        let desktop = self.clone();
        let started = thread::Builder::new()
            .name("desktop".into())
            .spawn(move || work(&desktop));
        if let Err(error) = started {
            tracing::error!(%error, "cannot start a thread");
        }
    }

    fn show_in_file_manager(&self, path: &Path) -> zbus::Result<()> {
        let address = Url::from_file_path(path).map_err(|()| zbus::Error::InvalidField)?;
        self.bus.connect()?.call_method(
            Some("org.freedesktop.FileManager1"),
            "/org/freedesktop/FileManager1",
            Some("org.freedesktop.FileManager1"),
            "ShowItems",
            &(&[address.as_str()][..], ""),
        )?;
        Ok(())
    }

    fn register(&self) -> io::Result<()> {
        if let Some(applications) = &self.applications
            && let Some(changed) = applications.declare(&desktop_entry::executable()?)?
        {
            // Only speeds things up; many systems do without it.
            let _ = self
                .programs
                .launch("update-desktop-database", changed.as_os_str());
        }
        self.programs
            .ask(SETTINGS, &["set", PROPERTY, desktop_entry::FILE_NAME])
            .map(|_| ())
            .ok_or_else(|| io::Error::other("xdg-settings refused"))
    }

    fn report_default_browser(&self) {
        let answer = self
            .programs
            .ask(SETTINGS, &["check", PROPERTY, desktop_entry::FILE_NAME]);
        let status = match answer.as_deref() {
            Some("yes") => DefaultBrowser::Yes,
            Some("no") => DefaultBrowser::No,
            _ => DefaultBrowser::Unknown,
        };
        self.reporter
            .report(SystemEvent::DefaultBrowserChecked(status));
    }
}

impl Desktop for SystemDesktop {
    fn open_address(&self, url: &str) -> Result<(), SystemError> {
        self.programs
            .launch(OPEN, external(url)?)
            .map_err(|error| failure(&error))
    }

    fn open_file(&self, path: &Path) -> Result<(), SystemError> {
        self.programs
            .launch(OPEN, existing(path)?)
            .map_err(|error| failure(&error))
    }

    fn reveal_file(&self, path: &Path) -> Result<(), SystemError> {
        let path = existing(path)?.to_owned();
        self.in_background(move |desktop| {
            if let Err(error) = desktop.show_in_file_manager(&path) {
                tracing::info!(%error, "the file manager cannot select a file");
                let directory = path.parent().unwrap_or(&path);
                if let Err(error) = desktop.programs.launch(OPEN, directory) {
                    tracing::warn!(%error, "cannot open a directory");
                }
            }
        });
        Ok(())
    }

    fn check_default_browser(&self) {
        self.in_background(Self::report_default_browser);
    }

    fn become_default_browser(&self) {
        self.in_background(|desktop| {
            if let Err(error) = desktop.register() {
                tracing::warn!(%error, "cannot become the default browser");
            }
            desktop.report_default_browser();
        });
    }
}

fn failure(error: &io::Error) -> SystemError {
    SystemError::Failed(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::bus::testing::PrivateBus;
    use super::super::programs::testing::scripts;
    use super::*;
    use crate::reporter::testing::next;
    use std::fs;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use tempfile::TempDir;

    struct Setup {
        directory: TempDir,
        desktop: SystemDesktop,
        events: Receiver<SystemEvent>,
    }

    fn setup(programs: &[(&str, &str)], bus: Bus) -> Setup {
        let (directory, programs) = scripts(programs);
        let (reporter, events) = Reporter::new(|| {});
        let data = directory.path().join("data");
        let applications = ApplicationDirectories::from_environment(|name| match name {
            "XDG_DATA_HOME" | "XDG_DATA_DIRS" => Some(data.clone().into()),
            _ => None,
        });
        let desktop = SystemDesktop {
            reporter,
            bus,
            programs,
            applications,
        };
        Setup {
            directory,
            desktop,
            events,
        }
    }

    fn default_browser(setup: &Setup) -> DefaultBrowser {
        match next(&setup.events) {
            SystemEvent::DefaultBrowserChecked(status) => status,
            other => panic!("unexpected event: {other:?}"),
        }
    }

    /// Opening a named pipe waits for the other side: no need to look at the clock.
    fn pipe(directory: &TempDir) -> std::path::PathBuf {
        let path = directory.path().join("opened");
        let made = std::process::Command::new("mkfifo").arg(&path).status();
        assert!(made.unwrap().success());
        path
    }

    #[test]
    fn an_address_is_given_as_a_single_harmless_argument() {
        let setup = setup(&[(OPEN, "printf '%s|' \"$@\" > opened")], Bus::default());
        let opened = pipe(&setup.directory);
        setup
            .desktop
            .open_address("mailto:a@b.test?body=$(touch x); `id`")
            .unwrap();
        assert_eq!(
            fs::read_to_string(opened).unwrap(),
            "mailto:a@b.test?body=%24%28touch%20x%29;%20%60id%60|"
        );
    }

    #[test]
    fn only_existing_files_are_opened() {
        let setup = setup(&[(OPEN, "printf '%s' \"$1\" > opened")], Bus::default());
        let opened = pipe(&setup.directory);
        for path in ["relative", "--help", "/does/not/exist"] {
            assert!(setup.desktop.open_file(Path::new(path)).is_err(), "{path}");
        }
        let file = setup.directory.path().join(OPEN);
        setup.desktop.open_file(&file).unwrap();
        assert_eq!(fs::read_to_string(opened).unwrap(), file.to_str().unwrap());
    }

    #[test]
    fn becoming_the_default_browser_declares_the_application_first() {
        let script = r#"
            if [ "$1" = set ]; then test -f "data/applications/$3" && touch default
            elif [ -f default ]; then echo yes; else echo no; fi"#;
        let setup = setup(&[(SETTINGS, script)], Bus::default());
        setup.desktop.check_default_browser();
        assert_eq!(default_browser(&setup), DefaultBrowser::No);
        setup.desktop.become_default_browser();
        assert_eq!(default_browser(&setup), DefaultBrowser::Yes);
    }

    #[test]
    fn a_system_without_the_tools_does_not_know() {
        let setup = setup(&[], Bus::default());
        setup.desktop.check_default_browser();
        assert_eq!(default_browser(&setup), DefaultBrowser::Unknown);
    }

    struct FileManager(Sender<Vec<String>>);

    #[zbus::interface(name = "org.freedesktop.FileManager1")]
    impl FileManager {
        fn show_items(&self, addresses: Vec<String>, startup: &str) {
            assert_eq!(startup, "");
            self.0.send(addresses).unwrap();
        }
    }

    #[test]
    fn a_file_is_selected_in_the_file_manager() {
        let Some(private) = PrivateBus::start() else {
            return;
        };
        let (sender, shown) = channel();
        let service = private.bus.connect().unwrap();
        service
            .object_server()
            .at("/org/freedesktop/FileManager1", FileManager(sender))
            .unwrap();
        service
            .request_name("org.freedesktop.FileManager1")
            .unwrap();
        let setup = setup(&[], private.bus.clone());
        let file = setup.directory.path().join("a b");
        fs::write(&file, "").unwrap();
        setup.desktop.reveal_file(&file).unwrap();
        let expected = Url::from_file_path(&file).unwrap().to_string();
        assert_eq!(next(&shown), [expected]);
    }

    #[test]
    fn without_file_manager_service_the_directory_is_opened() {
        let Some(private) = PrivateBus::start() else {
            return;
        };
        let programs = [(OPEN, "printf '%s' \"$1\" > opened")];
        let setup = setup(&programs, private.bus.clone());
        let opened = pipe(&setup.directory);
        let file = setup.directory.path().join(OPEN);
        setup.desktop.reveal_file(&file).unwrap();
        assert_eq!(
            fs::read_to_string(opened).unwrap(),
            setup.directory.path().to_str().unwrap()
        );
    }
}
