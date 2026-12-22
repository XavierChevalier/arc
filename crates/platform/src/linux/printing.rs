//! The print dialog of the desktop, through its portal.

use super::bus::Bus;
use super::programs::Programs;
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{Fd, OwnedObjectPath, OwnedValue, Value};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

type Options<'a> = HashMap<&'a str, Value<'a>>;
type Results = HashMap<String, OwnedValue>;

/// Prints PDF files.
#[derive(Clone, Debug, Default)]
pub struct SystemPrinter {
    bus: Bus,
    programs: Programs,
}

impl SystemPrinter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows the print dialog, then deletes the file, printed or not. On desktops without such a
    /// dialog the file opens in the viewer of the user, who can print from there; it is then kept.
    pub fn print(&self, path: PathBuf, title: &str) {
        let (printer, title) = (self.clone(), title.to_owned());
        let started = thread::Builder::new()
            .name("printer".into())
            .spawn(move || printer.print_now(&path, &title));
        if let Err(error) = started {
            tracing::error!(%error, "cannot start a thread");
        }
    }

    fn print_now(&self, path: &Path, title: &str) {
        match self.through_portal(path, title) {
            Ok(()) => {
                if let Err(error) = std::fs::remove_file(path) {
                    tracing::warn!(%error, "a printed page was not removed");
                }
            }
            Err(error) => {
                tracing::info!(%error, "the desktop has no print dialog");
                if let Err(error) = self.programs.launch("xdg-open", path) {
                    tracing::warn!(%error, "a page cannot be printed");
                }
            }
        }
    }

    fn through_portal(&self, path: &Path, title: &str) -> zbus::Result<()> {
        let file = File::open(path).map_err(|error| zbus::Error::InputOutput(error.into()))?;
        let portal = Portal::connect(&self.bus)?;
        let none = Options::new;
        let prepared = portal.ask(|print, options| {
            print.call(
                "PreparePrint",
                &("", title, none(), none(), with(options, "modal", true)),
            )
        })?;
        // The token stands for the choices made in the dialog.
        let token = prepared
            .as_ref()
            .and_then(|results| u32::try_from(results.get("token")?).ok());
        let Some(token) = token else { return Ok(()) };
        portal.ask(|print, options| {
            let options = with(options, "token", token);
            print.call("Print", &("", title, Fd::from(&file), options))
        })?;
        Ok(())
    }
}

fn with<'a>(mut options: Options<'a>, name: &'a str, value: impl Into<Value<'a>>) -> Options<'a> {
    options.insert(name, value.into());
    options
}

struct Portal {
    connection: Connection,
}

impl Portal {
    fn connect(bus: &Bus) -> zbus::Result<Self> {
        let connection = bus.connect()?;
        Ok(Self { connection })
    }

    /// Portals answer with a signal, on an object whose name is agreed upon in advance. `None`
    /// when the user cancelled.
    fn ask(
        &self,
        call: impl FnOnce(&Proxy<'_>, Options<'_>) -> zbus::Result<OwnedObjectPath>,
    ) -> zbus::Result<Option<Results>> {
        static ASKED: AtomicU64 = AtomicU64::new(0);
        let token = format!("solstice_print_{}", ASKED.fetch_add(1, Ordering::Relaxed));
        let caller = self.connection.unique_name().map(ToString::to_string);
        let caller = caller.unwrap_or_default().replace('.', "_");
        let path = format!(
            "{PORTAL_PATH}/request/{}/{token}",
            caller.trim_start_matches(':')
        );
        let request = Proxy::new(
            &self.connection,
            PORTAL,
            path,
            "org.freedesktop.portal.Request",
        )?;
        // Listening before asking: the answer cannot be missed.
        let mut answers = request.receive_signal("Response")?;
        let print = Proxy::new(
            &self.connection,
            PORTAL,
            PORTAL_PATH,
            "org.freedesktop.portal.Print",
        )?;
        call(&print, with(Options::new(), "handle_token", token.as_str()))?;
        let answer = answers.next().ok_or(zbus::Error::InvalidReply)?;
        let (refused, results): (u32, Results) = answer.body().deserialize()?;
        Ok((refused == 0).then_some(results))
    }
}

#[cfg(test)]
#[expect(
    clippy::used_underscore_binding,
    reason = "the code made for the bus reads every argument"
)]
mod tests {
    use super::super::bus::testing::PrivateBus;
    use super::super::programs::testing::scripts;
    use super::*;
    use std::io::Read;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use zbus::message::Header;
    use zbus::zvariant::OwnedFd;

    /// A desktop whose user accepts or refuses to print.
    struct PrintPortal {
        accepts: bool,
        printed: Sender<String>,
    }

    #[zbus::interface(name = "org.freedesktop.portal.Print")]
    impl PrintPortal {
        #[expect(clippy::too_many_arguments, reason = "imposed by the protocol")]
        async fn prepare_print(
            &self,
            #[zbus(header)] header: Header<'_>,
            #[zbus(connection)] connection: &zbus::Connection,
            _parent: &str,
            title: &str,
            _settings: HashMap<String, Value<'_>>,
            _page: HashMap<String, Value<'_>>,
            options: HashMap<String, Value<'_>>,
        ) -> OwnedObjectPath {
            self.printed.send(format!("dialog {title}")).unwrap();
            let results = HashMap::from([("token", Value::from(7_u32))]);
            respond(connection, &header, &options, self.accepts, results).await
        }

        #[expect(clippy::too_many_arguments, reason = "imposed by the protocol")]
        async fn print(
            &self,
            #[zbus(header)] header: Header<'_>,
            #[zbus(connection)] connection: &zbus::Connection,
            _parent: &str,
            title: &str,
            file: OwnedFd,
            options: HashMap<String, Value<'_>>,
        ) -> OwnedObjectPath {
            assert_eq!(options["token"], Value::from(7_u32));
            let mut content = String::new();
            let mut file = File::from(std::os::fd::OwnedFd::from(file));
            file.read_to_string(&mut content).unwrap();
            self.printed.send(format!("{title}: {content}")).unwrap();
            respond(connection, &header, &options, true, HashMap::new()).await
        }
    }

    async fn respond(
        connection: &zbus::Connection,
        header: &Header<'_>,
        options: &HashMap<String, Value<'_>>,
        accepts: bool,
        results: HashMap<&str, Value<'_>>,
    ) -> OwnedObjectPath {
        let caller = header.sender().unwrap().trim_start_matches(':');
        let token: &str = options["handle_token"].downcast_ref().unwrap();
        let path = format!("{PORTAL_PATH}/request/{}/{token}", caller.replace('.', "_"));
        let interface = "org.freedesktop.portal.Request";
        let body = (u32::from(!accepts), results);
        connection
            .emit_signal(None::<&str>, &*path, interface, "Response", &body)
            .await
            .unwrap();
        OwnedObjectPath::try_from(path).unwrap()
    }

    /// Prints a page on this bus and tells what the desktop saw.
    fn print(bus: &PrivateBus, accepts: bool) -> (Receiver<String>, bool) {
        let (printed, log) = channel();
        let desktop = bus.bus.connect().unwrap();
        let portal = PrintPortal { accepts, printed };
        desktop.object_server().at(PORTAL_PATH, portal).unwrap();
        desktop.request_name(PORTAL).unwrap();
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("page.pdf");
        std::fs::write(&path, "%PDF").unwrap();
        let printer = SystemPrinter {
            bus: bus.bus.clone(),
            programs: Programs::default(),
        };
        printer.print_now(&path, "Report");
        (log, path.exists())
    }

    #[test]
    fn a_page_goes_to_the_printer_once_the_user_agrees() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        let (log, kept) = print(&bus, true);
        let seen: Vec<_> = log.try_iter().collect();
        assert_eq!(seen, ["dialog Report", "Report: %PDF"]);
        assert!(!kept);
    }

    #[test]
    fn a_page_the_user_does_not_print_is_deleted_too() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        let (log, kept) = print(&bus, false);
        assert_eq!(log.try_iter().collect::<Vec<_>>(), ["dialog Report"]);
        assert!(!kept);
    }

    #[test]
    fn without_a_print_dialog_the_page_opens_in_a_viewer() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        // A pipe: reading it waits for the viewer.
        let (directory, programs) = scripts(&[("xdg-open", "printf '%s' \"$1\" > opened")]);
        let opened = directory.path().join("opened");
        let made = std::process::Command::new("mkfifo").arg(&opened).status();
        assert!(made.unwrap().success());
        let path = directory.path().join("page.pdf");
        std::fs::write(&path, "%PDF").unwrap();
        let printer = SystemPrinter {
            bus: bus.bus.clone(),
            programs,
        };
        printer.print_now(&path, "Report");
        let opened = std::fs::read_to_string(opened).unwrap();
        assert_eq!(opened, path.to_string_lossy());
        assert!(path.exists());
    }
}
