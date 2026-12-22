//! Putting windows back where they were, if that place still exists.

use solstice_application::ports::system::WindowPlacement;
use solstice_domain::geometry::{Rect, Size};
use winit::monitor::MonitorHandle;
use winit::window::Window;

/// What must stay visible of the top of a window for the user to be able to move it.
const HANDLE: Size = Size::new(120.0, 32.0);
/// Share of the screen a new window may take.
const LARGEST_SHARE: f32 = 0.9;

/// The nearest frame to `wanted` that the user can see, reach and use on these monitors. The
/// first monitor is the main one.
pub(super) fn fit(wanted: Rect, min_size: Size, monitors: &[Rect]) -> Rect {
    let Some(main) = monitors.first() else {
        return wanted;
    };
    if !is_usable(&wanted) {
        return centered(wanted_size(&wanted, min_size), main);
    }
    let largest = |side: fn(&Rect) -> f32| monitors.iter().map(side).fold(0.0, f32::max);
    let frame = Rect {
        width: limited(wanted.width, min_size.width, largest(|m| m.width)),
        height: limited(wanted.height, min_size.height, largest(|m| m.height)),
        ..wanted
    };
    if monitors.iter().any(|monitor| can_grab(&frame, monitor)) {
        return frame;
    }
    let nearest = monitors
        .iter()
        .max_by(|a, b| overlap(&frame, a).total_cmp(&overlap(&frame, b)))
        .filter(|monitor| overlap(&frame, monitor) > 0.0)
        .unwrap_or(main);
    let width = frame.width.min(nearest.width);
    let height = frame.height.min(nearest.height);
    Rect::new(
        frame.x.min(nearest.right() - width).max(nearest.x),
        frame.y.min(nearest.bottom() - height).max(nearest.y),
        width,
        height,
    )
}

/// In the middle of the main monitor, for the first launch.
pub(super) fn centered(size: Size, monitor: &Rect) -> Rect {
    let width = size.width.min(monitor.width * LARGEST_SHARE);
    let height = size.height.min(monitor.height * LARGEST_SHARE);
    Rect::new(
        monitor.x + (monitor.width - width) / 2.0,
        monitor.y + (monitor.height - height) / 2.0,
        width,
        height,
    )
}

fn is_usable(frame: &Rect) -> bool {
    [frame.x, frame.y, frame.width, frame.height]
        .iter()
        .all(|value| value.is_finite())
        && frame.width > 0.0
        && frame.height > 0.0
}

fn wanted_size(frame: &Rect, min_size: Size) -> Size {
    let at_least = |value: f32, min: f32| {
        if value.is_finite() {
            value.max(min)
        } else {
            min
        }
    };
    Size::new(
        at_least(frame.width, min_size.width),
        at_least(frame.height, min_size.height),
    )
}

/// A monitor smaller than the minimum wins: a window must not hide its own buttons.
fn limited(value: f32, min: f32, max: f32) -> f32 {
    value.max(min).min(max)
}

/// Whether enough of the top of the window shows on this monitor.
fn can_grab(frame: &Rect, monitor: &Rect) -> bool {
    let shared = frame.right().min(monitor.right()) - frame.x.max(monitor.x);
    frame.y >= monitor.y
        && frame.y + HANDLE.height <= monitor.bottom()
        && shared >= HANDLE.width.min(frame.width)
}

fn overlap(a: &Rect, b: &Rect) -> f32 {
    let width = a.right().min(b.right()) - a.x.max(b.x);
    let height = a.bottom().min(b.bottom()) - a.y.max(b.y);
    width.max(0.0) * height.max(0.0)
}

pub(super) fn frame_of(monitor: &MonitorHandle) -> Rect {
    let scale = monitor.scale_factor();
    let position = monitor.position().to_logical(scale);
    let size = monitor.size().to_logical(scale);
    Rect::new(position.x, position.y, size.width, size.height)
}

/// Follows a window to know where it was before being maximized.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlacementTracker {
    normal: Option<Rect>,
}

impl PlacementTracker {
    /// Call it when the window moved or changed size. Returns what to remember.
    pub fn observe(&mut self, window: &Window) -> Option<WindowPlacement> {
        let maximized = window.is_maximized();
        let fullscreen = window.fullscreen().is_some();
        if !maximized && !fullscreen {
            let scale = window.scale_factor();
            let size = window.inner_size().to_logical(scale);
            // Wayland does not tell where windows are; the size is still worth keeping.
            let position = window
                .outer_position()
                .map_or((0.0, 0.0), |at| at.to_logical::<f32>(scale).into());
            self.normal = Some(Rect::new(position.0, position.1, size.width, size.height));
        }
        self.normal.map(|frame| WindowPlacement {
            frame,
            maximized,
            fullscreen,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const MIN: Size = Size::new(480.0, 320.0);
    const LAPTOP: Rect = Rect::new(0.0, 0.0, 1440.0, 900.0);
    const SECOND: Rect = Rect::new(1440.0, -200.0, 1920.0, 1080.0);

    #[test]
    fn a_window_that_is_still_visible_stays_where_it_was() {
        let frame = Rect::new(100.0, 50.0, 1000.0, 700.0);
        assert_eq!(fit(frame, MIN, &[LAPTOP]), frame);
        // Even across two monitors.
        let across = Rect::new(1000.0, 50.0, 1000.0, 700.0);
        assert_eq!(fit(across, MIN, &[LAPTOP, SECOND]), across);
    }

    #[test]
    fn a_window_of_an_unplugged_monitor_comes_back() {
        let frame = Rect::new(2000.0, 100.0, 1000.0, 700.0);
        assert_eq!(fit(frame, MIN, &[LAPTOP, SECOND]), frame);
        assert_eq!(
            fit(frame, MIN, &[LAPTOP]),
            Rect::new(440.0, 100.0, 1000.0, 700.0)
        );
    }

    #[test]
    fn a_window_without_usable_size_is_centered() {
        let broken = Rect::new(0.0, 0.0, f32::NAN, 0.0);
        assert_eq!(
            fit(broken, MIN, &[LAPTOP]),
            Rect::new(480.0, 290.0, 480.0, 320.0)
        );
    }

    #[test]
    fn a_new_window_leaves_room_around_it() {
        let frame = centered(Size::new(4000.0, 4000.0), &LAPTOP);
        assert!(frame.width < LAPTOP.width && frame.height < LAPTOP.height);
    }

    prop_compose! {
        fn frames()(x in -5000f32..5000.0, y in -5000f32..5000.0, w in 1f32..6000.0, h in 1f32..6000.0)
            -> Rect { Rect::new(x, y, w, h) }
    }

    proptest! {
        #[test]
        fn a_window_can_always_be_grabbed(frame in frames(), two: bool) {
            let monitors = if two { vec![LAPTOP, SECOND] } else { vec![LAPTOP] };
            let fitted = fit(frame, MIN, &monitors);
            prop_assert!(monitors.iter().any(|monitor| can_grab(&fitted, monitor)));
        }

        #[test]
        fn a_window_is_never_too_small_nor_larger_than_a_monitor(frame in frames()) {
            let fitted = fit(frame, MIN, &[LAPTOP]);
            prop_assert!(fitted.width >= MIN.width && fitted.width <= LAPTOP.width);
            prop_assert!(fitted.height >= MIN.height && fitted.height <= LAPTOP.height);
        }

        #[test]
        fn fitting_twice_changes_nothing_more(frame in frames()) {
            let once = fit(frame, MIN, &[LAPTOP, SECOND]);
            prop_assert_eq!(fit(once, MIN, &[LAPTOP, SECOND]), once);
        }
    }
}
