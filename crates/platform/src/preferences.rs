//! The preferences last heard from the system.

use crate::reporter::Reporter;
use solstice_application::ports::system::{SystemEvent, SystemPreferences};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Shared between whoever asks and whoever listens to the system.
#[derive(Clone, Debug)]
pub(crate) struct CurrentPreferences {
    value: Arc<Mutex<SystemPreferences>>,
    reporter: Reporter,
}

impl CurrentPreferences {
    pub(crate) fn new(initial: SystemPreferences, reporter: Reporter) -> Self {
        Self {
            value: Arc::new(Mutex::new(initial)),
            reporter,
        }
    }

    pub(crate) fn get(&self) -> SystemPreferences {
        self.lock().clone()
    }

    /// Reports the change, if there is one.
    pub(crate) fn update(&self, change: impl FnOnce(&mut SystemPreferences)) {
        let mut value = self.lock();
        let before = value.clone();
        change(&mut value);
        if *value == before {
            return;
        }
        let after = value.clone();
        drop(value);
        self.reporter.report(SystemEvent::PreferencesChanged(after));
    }

    fn lock(&self) -> MutexGuard<'_, SystemPreferences> {
        self.value.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_changes_are_reported() {
        let (reporter, events) = Reporter::new(|| {});
        let current = CurrentPreferences::new(SystemPreferences::default(), reporter);
        current.update(|preferences| preferences.dark = false);
        assert!(events.try_recv().is_err());
        current.update(|preferences| preferences.dark = true);
        assert_eq!(
            events.try_recv(),
            Ok(SystemEvent::PreferencesChanged(current.get()))
        );
        assert!(current.get().dark);
    }
}
