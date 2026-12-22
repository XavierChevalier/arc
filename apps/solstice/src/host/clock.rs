use solstice_domain::time::Timestamp;
use solstice_ui::Time;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The clocks of this computer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SystemClock {
    start: Instant,
}

impl SystemClock {
    pub(crate) fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }

    pub(crate) fn now() -> Timestamp {
        // Before 1970, the clock is not set at all.
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        Timestamp(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
    }

    /// Never goes back.
    pub(crate) fn time(&self) -> Time {
        self.at(Instant::now())
    }

    pub(crate) fn at(&self, moment: Instant) -> Time {
        let elapsed = moment.saturating_duration_since(self.start);
        Time::from_millis(elapsed.as_secs_f64() * 1_000.0)
    }

    pub(crate) fn moment(&self, time: Time) -> Instant {
        let millis = time.as_millis().max(0.0);
        self.start + Duration::from_secs_f64(millis / 1_000.0)
    }
}
