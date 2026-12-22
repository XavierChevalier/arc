//! The loading bar.
//!
//! Chromium reports progress in jumps and may stay silent for seconds. The bar glides from one
//! report to the next, creeps while nothing is heard, and never goes backwards during a load.

/// Time to cover 63 % of the distance to the target.
const GLIDE_MS: f32 = 120.0;
/// Same, for the slow creep past the last report.
const CREEP_MS: f32 = 4_000.0;
/// How far past the last report the bar may creep.
const CREEP_SPAN: f32 = 0.12;
/// A bar that looks full while the page still loads would be a lie.
const LOADING_CEILING: f32 = 0.95;
/// Shown as soon as a load starts, so that a click has a visible answer.
const HEAD_START: f32 = 0.06;
const SETTLED: f32 = 0.002;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LoadingBar {
    shown: f32,
    active: bool,
}

impl LoadingBar {
    /// What to draw, 0 to 1; `None` when there is nothing to draw.
    pub fn shown(self) -> Option<f32> {
        self.active.then_some(self.shown)
    }

    /// Starts over, for a new navigation.
    pub fn restart(&mut self) {
        *self = Self {
            shown: HEAD_START,
            active: true,
        };
    }

    /// Moves the bar by `elapsed_ms` towards what the engine last reported. Returns whether it
    /// still needs frames.
    pub fn advance(&mut self, reported: f32, loading: bool, elapsed_ms: f32) -> bool {
        if loading && !self.active {
            self.restart();
        }
        if !self.active {
            return false;
        }
        let elapsed = if elapsed_ms.is_finite() {
            elapsed_ms.max(0.0)
        } else {
            0.0
        };
        if loading {
            self.follow(reported, elapsed);
        } else {
            self.complete(elapsed);
        }
        self.active
    }

    fn follow(&mut self, reported: f32, elapsed: f32) {
        let reported = if reported.is_finite() { reported } else { 0.0 };
        let target = reported.clamp(HEAD_START, LOADING_CEILING);
        let creep_end = (target + CREEP_SPAN).min(LOADING_CEILING);
        let next = if self.shown < target {
            approach(self.shown, target, elapsed, GLIDE_MS)
        } else {
            approach(self.shown, creep_end, elapsed, CREEP_MS)
        };
        self.shown = self.shown.max(next);
    }

    fn complete(&mut self, elapsed: f32) {
        // The full bar is drawn once before it disappears: otherwise fast pages look cut short.
        if self.shown >= 1.0 {
            *self = Self::default();
            return;
        }
        self.shown = approach(self.shown, 1.0, elapsed, GLIDE_MS);
        if self.shown > 1.0 - SETTLED {
            self.shown = 1.0;
        }
    }
}

/// Exponential approach: the result does not depend on how the elapsed time is cut into frames.
fn approach(from: f32, to: f32, elapsed: f32, time_constant: f32) -> f32 {
    to + (from - to) * (-elapsed / time_constant).exp()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const FRAME: f32 = 16.0;

    fn run(bar: &mut LoadingBar, reported: f32, loading: bool, frames: usize) {
        for _ in 0..frames {
            bar.advance(reported, loading, FRAME);
        }
    }

    #[test]
    fn nothing_is_drawn_before_a_load() {
        let mut bar = LoadingBar::default();
        assert!(!bar.advance(0.0, false, FRAME));
        assert_eq!(bar.shown(), None);
    }

    #[test]
    fn a_load_shows_something_at_once() {
        let mut bar = LoadingBar::default();
        assert!(bar.advance(0.0, true, 0.0));
        assert!(bar.shown().unwrap() > 0.0);
    }

    #[test]
    fn a_jump_in_progress_is_spread_over_several_frames() {
        let mut bar = LoadingBar::default();
        bar.advance(0.0, true, 0.0);
        bar.advance(0.8, true, FRAME);
        assert!(bar.shown().unwrap() < 0.4);
        run(&mut bar, 0.8, true, 60);
        assert!(bar.shown().unwrap() >= 0.79);
    }

    #[test]
    fn the_bar_keeps_creeping_while_the_engine_is_silent() {
        let mut bar = LoadingBar::default();
        run(&mut bar, 0.3, true, 100);
        let before = bar.shown().unwrap();
        run(&mut bar, 0.3, true, 100);
        assert!(bar.shown().unwrap() > before);
    }

    #[test]
    fn the_bar_is_never_full_while_the_page_loads() {
        let mut bar = LoadingBar::default();
        run(&mut bar, 1.0, true, 10_000);
        assert!(bar.shown().unwrap() < 0.96);
    }

    #[test]
    fn a_finished_load_fills_the_bar_then_removes_it() {
        let mut bar = LoadingBar::default();
        run(&mut bar, 0.5, true, 20);
        let mut last = None;
        while bar.advance(1.0, false, FRAME) {
            last = bar.shown();
        }
        assert_eq!(last, Some(1.0));
        assert_eq!(bar.shown(), None);
    }

    #[test]
    fn a_new_navigation_starts_from_the_beginning() {
        let mut bar = LoadingBar::default();
        run(&mut bar, 0.9, true, 100);
        bar.restart();
        assert!(bar.shown().unwrap() < 0.1);
    }

    proptest! {
        #[test]
        fn the_bar_never_goes_backwards_nor_out_of_range(
            reports in proptest::collection::vec((any::<f32>(), 0.0_f32..200.0), 1..50),
        ) {
            let mut bar = LoadingBar::default();
            let mut previous = 0.0;
            for (reported, elapsed) in reports {
                bar.advance(reported, true, elapsed);
                let shown = bar.shown().unwrap();
                prop_assert!((0.0..=1.0).contains(&shown));
                prop_assert!(shown >= previous);
                previous = shown;
            }
        }
    }
}
