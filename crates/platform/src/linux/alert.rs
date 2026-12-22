//! What the user must know when there is no browser to say it.

use super::bus::Bus;
use super::programs::Programs;
use std::collections::HashMap;
use std::time::Duration;
use zbus::blocking::Proxy;
use zbus::zvariant::Value;

const SERVICE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// Until the user closes it: they may be looking elsewhere, and it is not said twice.
const NO_TIMEOUT: i32 = 0;
const PATIENCE: Duration = Duration::from_secs(2);

/// Shows a message and returns once it was read. Without a program that can do it, a notification
/// says it, and nobody waits.
pub fn show_alert(title: &str, text: &str) {
    Alert::default().show(title, text);
}

#[derive(Debug, Default)]
struct Alert {
    programs: Programs,
    bus: Bus,
}

impl Alert {
    fn show(&self, title: &str, text: &str) {
        // One of them comes with nearly every desktop. What they answer does not matter: closing
        // the window with the keyboard counts as a failure for some.
        let zenity = ["--error", "--no-markup", "--title", title, "--text", text];
        let kdialog = ["--title", title, "--error", text];
        let is_shown = self.programs.run("zenity", &zenity).is_ok()
            || self.programs.run("kdialog", &kdialog).is_ok();
        if !is_shown && let Err(error) = self.notify(title, text) {
            tracing::warn!(%error, "the desktop cannot show a message");
        }
    }

    fn notify(&self, title: &str, text: &str) -> zbus::Result<()> {
        let connection = self.bus.connect_with(PATIENCE)?;
        let desktop = Proxy::new(&connection, SERVICE, PATH, SERVICE)?;
        // Neither the name of our desktop entry nor an action: some desktops take away the
        // notifications of an application that has left, which is about to happen.
        let hints = HashMap::from([("urgency", Value::from(2_u8))]);
        let actions: [&str; 0] = [];
        let icon = crate::APPLICATION_NAME;
        let (replaced, actions) = (0_u32, &actions[..]);
        let message = (
            "Solstice", replaced, icon, title, text, actions, hints, NO_TIMEOUT,
        );
        desktop.call::<_, _, u32>("Notify", &message).map(drop)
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
    use crate::reporter::testing::next;
    use std::fs;
    use std::sync::mpsc::{self, Sender};

    /// Writes down what it is given, and ends as if the user had pressed Escape.
    const WRITES: &str = "printf '%s|' \"$@\" > said; exit 1";

    #[test]
    fn a_message_goes_to_the_first_program_that_can_show_it() {
        for (programs, expected) in [
            (
                &[("zenity", WRITES), ("kdialog", "exit 3")][..],
                "--error|--no-markup|--title|Oh|--text|Two\nlines|",
            ),
            (&[("kdialog", WRITES)], "--title|Oh|--error|Two\nlines|"),
        ] {
            let (directory, programs) = scripts(programs);
            let bus = Bus::default();
            Alert { programs, bus }.show("Oh", "Two\nlines");
            let said = fs::read_to_string(directory.path().join("said")).unwrap();
            assert_eq!(said, expected);
        }
    }

    struct Desktop(Sender<String>);

    #[expect(clippy::too_many_arguments, reason = "imposed by the protocol")]
    #[zbus::interface(name = "org.freedesktop.Notifications")]
    impl Desktop {
        fn notify(
            &self,
            application: &str,
            _replaces: u32,
            _icon: &str,
            title: &str,
            body: &str,
            _actions: Vec<String>,
            _hints: HashMap<String, Value<'_>>,
            timeout: i32,
        ) -> u32 {
            let line = format!("{application}: {title}/{body} for {timeout}");
            self.0.send(line).unwrap();
            1
        }
    }

    #[test]
    fn a_desktop_without_such_a_program_shows_a_notification_that_stays() {
        let Some(private) = PrivateBus::start() else {
            return;
        };
        let (sender, log) = mpsc::channel();
        let service = private.bus.connect().unwrap();
        service.object_server().at(PATH, Desktop(sender)).unwrap();
        service.request_name(SERVICE).unwrap();
        let (_directory, programs) = scripts(&[]);
        let bus = private.bus.clone();
        Alert { programs, bus }.show("Oh", "No");
        assert_eq!(next(&log), "Solstice: Oh/No for 0");
    }
}
