//! How fast a download goes, and how long it still needs.

use super::{Download, DownloadStatus};
use crate::time::{SECOND, Timestamp};
use std::collections::VecDeque;

/// Long enough to absorb bursts, short enough to notice a change of network.
const WINDOW: i64 = 8 * SECOND;
/// Before that, a speed would be a guess.
const SHORTEST_SPAN: i64 = SECOND / 2;
/// Reports come in many times per second; keeping them all brings nothing.
const SAMPLE_SPACING: i64 = SECOND / 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sample {
    at: Timestamp,
    received: u64,
}

/// Estimates the speed of a transfer from what was received over the last seconds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TransferMeter {
    samples: VecDeque<Sample>,
}

impl TransferMeter {
    /// Adds a report of the engine: `received` bytes in total at time `at`.
    pub fn record(&mut self, at: Timestamp, received: u64) {
        if let Some(last) = self.samples.back()
            && (received < last.received || at < last.at)
        {
            // The transfer started over, or the clock was changed: the past says nothing now.
            self.samples.clear();
        }
        let crowded = self.samples.len() >= 2
            && self
                .samples
                .iter()
                .rev()
                .nth(1)
                .is_some_and(|before_last| at.since(before_last.at) < SAMPLE_SPACING);
        if crowded {
            self.samples.pop_back();
        }
        self.samples.push_back(Sample { at, received });
        while self
            .samples
            .front()
            .is_some_and(|first| at.since(first.at) > WINDOW)
        {
            self.samples.pop_front();
        }
    }

    /// Forgets the past, when a transfer is paused or resumed.
    pub fn reset(&mut self) {
        self.samples.clear();
    }

    /// Bytes per second. `None` until there is enough to measure. Falls to zero by itself when
    /// nothing arrives any more.
    pub fn speed(&self, now: Timestamp) -> Option<f64> {
        let first = self.samples.front()?;
        let last = self.samples.back()?;
        let span = now.max(last.at).since(first.at);
        if span < SHORTEST_SPAN {
            return None;
        }
        if now.since(last.at) > WINDOW {
            return Some(0.0);
        }
        let received = last.received.saturating_sub(first.received);
        Some(received as f64 * SECOND as f64 / span as f64)
    }

    /// Milliseconds until `total` bytes are there. `None` when it cannot be told: unknown size,
    /// or a stalled transfer.
    pub fn time_left(&self, now: Timestamp, total: Option<u64>) -> Option<i64> {
        let received = self.samples.back()?.received;
        let remaining = total?.saturating_sub(received);
        if remaining == 0 {
            return Some(0);
        }
        let speed = self.speed(now).filter(|speed| *speed >= 1.0)?;
        Some((remaining as f64 * SECOND as f64 / speed).ceil() as i64)
    }
}

impl Download {
    /// From 0 to 1; `None` when the size is unknown.
    pub fn progress(&self) -> Option<f32> {
        if self.status == DownloadStatus::Completed {
            return Some(1.0);
        }
        let total = self.total_bytes.filter(|total| *total > 0)?;
        Some((self.received_bytes as f64 / total as f64).min(1.0) as f32)
    }

    /// Whether bytes are expected, now or once resumed.
    pub fn is_unfinished(&self) -> bool {
        matches!(
            self.status,
            DownloadStatus::InProgress | DownloadStatus::Paused
        )
    }
}

/// Progress of several downloads as one, weighted by size. `None` when nothing is in progress or
/// when no size is known.
pub fn overall_progress<'a>(downloads: impl IntoIterator<Item = &'a Download>) -> Option<f32> {
    let (received, total) = downloads
        .into_iter()
        .filter(|download| download.is_unfinished())
        .filter_map(|download| Some((download.received_bytes, download.total_bytes?)))
        .fold((0.0, 0.0), |(received, total), (bytes, size)| {
            (received + bytes.min(size) as f64, total + size as f64)
        });
    (total > 0.0).then(|| (received / total) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::DownloadId;
    use proptest::prelude::*;

    fn at(millis: i64) -> Timestamp {
        Timestamp(millis)
    }

    fn steady(bytes_per_second: u64, seconds: i64) -> TransferMeter {
        let mut meter = TransferMeter::default();
        for tick in 0..=seconds * 4 {
            meter.record(at(tick * 250), bytes_per_second * tick as u64 / 4);
        }
        meter
    }

    fn download(status: DownloadStatus, received: u64, total: Option<u64>) -> Download {
        Download {
            id: DownloadId(1),
            url: "https://example.com/a.zip".into(),
            file_name: "a.zip".into(),
            path: "/tmp/a.zip".into(),
            mime_type: "application/zip".into(),
            received_bytes: received,
            total_bytes: total,
            status,
            started_at: at(0),
            ended_at: None,
            dangerous: false,
        }
    }

    #[test]
    fn a_steady_transfer_has_a_steady_speed() {
        let speed = steady(1_000_000, 20).speed(at(20_000)).unwrap();
        assert!((speed - 1_000_000.0).abs() < 1.0, "{speed}");
    }

    #[test]
    fn a_talkative_engine_neither_changes_the_speed_nor_fills_the_memory() {
        let mut meter = TransferMeter::default();
        for tick in 0..=10_000 {
            meter.record(at(tick), tick as u64 * 1_000);
        }
        let speed = meter.speed(at(10_000)).unwrap();
        assert!((speed - 1_000_000.0).abs() < 1.0, "{speed}");
        let most = usize::try_from(WINDOW / SAMPLE_SPACING).unwrap() + 2;
        assert!(meter.samples.len() <= most);
    }

    #[test]
    fn nothing_is_announced_before_there_is_something_to_measure() {
        let mut meter = TransferMeter::default();
        assert_eq!(meter.speed(at(0)), None);
        meter.record(at(0), 0);
        meter.record(at(100), 50_000);
        assert_eq!(meter.speed(at(100)), None);
        assert_eq!(meter.time_left(at(100), Some(100_000)), None);
    }

    #[test]
    fn the_speed_follows_a_change_of_network() {
        let mut meter = steady(1_000_000, 10);
        for second in 1..=10 {
            meter.record(
                at(10_000 + second * 1_000),
                10_000_000 + second as u64 * 100,
            );
        }
        assert!(meter.speed(at(20_000)).unwrap() < 200.0);
    }

    #[test]
    fn a_stalled_transfer_slows_down_to_zero_and_has_no_end() {
        let meter = steady(1_000_000, 10);
        let soon = meter.speed(at(14_000)).unwrap();
        assert!(soon > 0.0 && soon < 1_000_000.0);
        assert_eq!(meter.speed(at(60_000)), Some(0.0));
        assert_eq!(meter.time_left(at(60_000), Some(20_000_000)), None);
    }

    #[test]
    fn the_time_left_comes_from_the_speed() {
        let meter = steady(1_000_000, 10);
        let left = meter.time_left(at(10_000), Some(40_000_000)).unwrap();
        assert!((29_900..=30_100).contains(&left), "{left}");
    }

    #[test]
    fn the_time_left_is_unknown_without_a_size_and_zero_at_the_end() {
        let meter = steady(1_000, 10);
        assert_eq!(meter.time_left(at(10_000), None), None);
        assert_eq!(meter.time_left(at(10_000), Some(10_000)), Some(0));
        assert_eq!(meter.time_left(at(10_000), Some(5)), Some(0));
    }

    #[test]
    fn a_transfer_that_starts_over_is_measured_afresh() {
        let mut meter = steady(1_000_000, 10);
        meter.record(at(10_100), 0);
        assert_eq!(meter.speed(at(10_100)), None);
    }

    #[test]
    fn a_time_without_transfer_does_not_count_once_the_meter_is_reset() {
        let mut meter = steady(1_000_000, 5);
        meter.reset();
        meter.record(at(9_000), 5_000_000);
        meter.record(at(10_000), 6_000_000);
        assert!((meter.speed(at(10_000)).unwrap() - 1_000_000.0).abs() < 1.0);
    }

    #[test]
    fn progress_needs_a_size_unless_the_download_is_over() {
        use DownloadStatus::{Completed, InProgress};
        assert_eq!(download(InProgress, 25, Some(100)).progress(), Some(0.25));
        assert_eq!(download(InProgress, 200, Some(100)).progress(), Some(1.0));
        assert_eq!(download(InProgress, 25, None).progress(), None);
        assert_eq!(download(InProgress, 0, Some(0)).progress(), None);
        assert_eq!(download(Completed, 25, None).progress(), Some(1.0));
    }

    #[test]
    fn overall_progress_weighs_downloads_by_size() {
        use DownloadStatus::{Cancelled, InProgress, Paused};
        let downloads = [
            download(InProgress, 0, Some(300)),
            download(Paused, 100, Some(100)),
            download(InProgress, 70, None),
            download(Cancelled, 1, Some(9_000)),
        ];
        assert_eq!(overall_progress(&downloads), Some(0.25));
        assert_eq!(overall_progress(&downloads[2..]), None);
    }

    proptest! {
        #[test]
        fn estimates_are_never_negative_nor_unbounded_in_memory(
            reports in proptest::collection::vec((0_i64..100_000, any::<u64>()), 0..300),
            now in any::<i64>(),
            total in any::<u64>(),
        ) {
            let mut meter = TransferMeter::default();
            for (time, received) in reports {
                meter.record(at(time), received);
            }
            prop_assert!(meter.speed(at(now)).is_none_or(|speed| speed >= 0.0));
            prop_assert!(meter.time_left(at(now), Some(total)).is_none_or(|left| left >= 0));
            let most = 2 * WINDOW / SAMPLE_SPACING + 2;
            prop_assert!(meter.samples.len() <= most as usize);
        }
    }
}
