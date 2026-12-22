//! Appearance and motion, as told by the settings portal of the desktop.

use super::bus::Bus;
use super::locale;
use crate::preferences::CurrentPreferences;
use crate::reporter::Reporter;
use solstice_application::ports::system::{Preferences, SystemPreferences};
use std::collections::HashMap;
use std::env;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;
use zbus::blocking::Proxy;
use zbus::zvariant::{OwnedValue, Value};

const APPEARANCE: &str = "org.freedesktop.appearance";
/// Older desktops only say whether they use animations.
const GNOME: &str = "org.gnome.desktop.interface";
/// The first picture had better have the right colours, but not at any price.
const PATIENCE: Duration = Duration::from_millis(250);

/// Knows the preferences of the system, and reports when they change.
#[derive(Debug)]
pub struct PreferencesWatcher {
    current: CurrentPreferences,
}

impl PreferencesWatcher {
    pub fn new(reporter: Reporter) -> Self {
        let locale = locale::from_environment(|name| env::var_os(name));
        Self::on(Bus::default(), locale, reporter)
    }

    fn on(bus: Bus, locale: String, reporter: Reporter) -> Self {
        let initial = SystemPreferences {
            locale,
            ..SystemPreferences::default()
        };
        let current = CurrentPreferences::new(initial, reporter);
        let (ready, wait) = mpsc::channel();
        let watch = Watch {
            settings: Settings::default(),
            current: current.clone(),
        };
        let started = thread::Builder::new()
            .name("preferences".into())
            .spawn(move || {
                if let Err(error) = watch.run(&bus, ready) {
                    tracing::info!(%error, "the desktop does not tell its preferences");
                }
            });
        if started.is_ok() {
            // An error means that the desktop has nothing to say, or takes too long.
            let _ = wait.recv_timeout(PATIENCE);
        }
        Self { current }
    }
}

impl Preferences for PreferencesWatcher {
    fn preferences(&self) -> SystemPreferences {
        self.current.get()
    }
}

struct Watch {
    settings: Settings,
    current: CurrentPreferences,
}

impl Watch {
    /// Ends with the session.
    fn run(mut self, bus: &Bus, ready: Sender<()>) -> zbus::Result<()> {
        type Namespaces = HashMap<String, HashMap<String, OwnedValue>>;
        let connection = bus.connect()?;
        let portal = Proxy::new(
            &connection,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
        )?;
        // Listening before reading: no change can fall in between.
        let changes = portal.receive_signal("SettingChanged")?;
        let all: Namespaces = portal.call("ReadAll", &(&[APPEARANCE, GNOME][..],))?;
        for (namespace, keys) in &all {
            for (key, value) in keys {
                self.settings.learn(namespace, key, value);
            }
        }
        self.publish();
        drop(ready);
        for change in changes {
            let body = change.body();
            let (namespace, key, value): (&str, &str, Value<'_>) = body.deserialize()?;
            self.settings.learn(namespace, key, &value);
            self.publish();
        }
        Ok(())
    }

    fn publish(&self) {
        let Settings {
            dark,
            wants_less_motion,
            without_animations,
        } = self.settings;
        self.current.update(|preferences| {
            preferences.dark = dark;
            preferences.reduced_motion = wants_less_motion || without_animations;
        });
    }
}

#[derive(Debug, Default)]
struct Settings {
    dark: bool,
    wants_less_motion: bool,
    without_animations: bool,
}

impl Settings {
    fn learn(&mut self, namespace: &str, key: &str, value: &Value<'_>) {
        // Some portals wrap the value once more.
        let value = match value {
            Value::Value(inner) => inner,
            other => other,
        };
        match (namespace, key, value) {
            (APPEARANCE, "color-scheme", Value::U32(scheme)) => self.dark = *scheme == 1,
            (APPEARANCE, "reduced-motion", Value::U32(wish)) => {
                self.wants_less_motion = *wish == 1;
            }
            (GNOME, "enable-animations", Value::Bool(enabled)) => {
                self.without_animations = !enabled;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::bus::testing::PrivateBus;
    use super::*;
    use crate::reporter::testing::next;
    use solstice_application::ports::system::SystemEvent;
    use zbus::object_server::SignalEmitter;

    const PATH: &str = "/org/freedesktop/portal/desktop";

    struct Portal {
        scheme: u32,
    }

    #[expect(clippy::needless_pass_by_value, reason = "imposed by the macro")]
    #[zbus::interface(name = "org.freedesktop.portal.Settings")]
    impl Portal {
        fn read_all(
            &self,
            namespaces: Vec<String>,
        ) -> HashMap<String, HashMap<String, OwnedValue>> {
            assert!(namespaces.contains(&APPEARANCE.to_owned()));
            let scheme = HashMap::from([("color-scheme".to_owned(), self.scheme.into())]);
            HashMap::from([(APPEARANCE.to_owned(), scheme)])
        }

        #[zbus(signal)]
        async fn setting_changed(
            emitter: &SignalEmitter<'_>,
            namespace: &str,
            key: &str,
            value: Value<'_>,
        ) -> zbus::Result<()>;
    }

    #[test]
    fn preferences_are_known_at_once_and_followed_afterwards() {
        let Some(private) = PrivateBus::start() else {
            return;
        };
        let service = private.bus.connect().unwrap();
        service
            .object_server()
            .at(PATH, Portal { scheme: 1 })
            .unwrap();
        service
            .request_name("org.freedesktop.portal.Desktop")
            .unwrap();

        let (reporter, events) = Reporter::new(|| {});
        let watcher = PreferencesWatcher::on(private.bus.clone(), "fr".into(), reporter);
        let dark = SystemPreferences {
            dark: true,
            reduced_motion: false,
            locale: "fr".into(),
        };
        assert_eq!(next(&events), SystemEvent::PreferencesChanged(dark.clone()));
        assert_eq!(watcher.preferences(), dark);

        let change = (GNOME, "enable-animations", Value::from(false));
        service
            .emit_signal(
                None::<&str>,
                PATH,
                "org.freedesktop.portal.Settings",
                "SettingChanged",
                &change,
            )
            .unwrap();
        let calm = SystemPreferences {
            reduced_motion: true,
            ..dark
        };
        assert_eq!(next(&events), SystemEvent::PreferencesChanged(calm));
    }

    #[test]
    fn a_desktop_without_portal_gets_the_defaults() {
        let Some(private) = PrivateBus::start() else {
            return;
        };
        let (reporter, _events) = Reporter::new(|| {});
        let watcher = PreferencesWatcher::on(private.bus.clone(), "en".into(), reporter);
        assert!(!watcher.preferences().dark);
    }

    #[test]
    fn a_value_wrapped_twice_is_understood() {
        let mut settings = Settings::default();
        let wrapped = Value::Value(Box::new(Value::U32(1)));
        settings.learn(APPEARANCE, "reduced-motion", &wrapped);
        assert!(settings.wants_less_motion);
    }
}
