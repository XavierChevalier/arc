use super::turning::Turning;
use solstice_application::ports::engine::{Buttons, Cursor};
use solstice_domain::geometry::{Point, Rect, Size};
use std::time::{Duration, Instant};

/// A piece of a long capture that takes longer than this is not worth a frozen page.
const POSE: Duration = Duration::from_secs(5);

/// How a page is shown, whether its browser exists yet or not.
#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, not the states of one thing"
)]
pub(crate) struct View {
    pub(crate) size: Size,
    pub(crate) scale: f32,
    pub(crate) visible: bool,
    pub(crate) focused: bool,
    pub(crate) muted: bool,
    /// Whether the page is asked for its dark colours.
    pub(crate) dark: bool,
    pub(crate) cursor: Cursor,
    /// Area of the open drop-down.
    pub(crate) popup: Option<Rect>,
    pub(crate) composition: Option<Rect>,
    pub(crate) buttons: Buttons,
    pub(crate) pointer: Point,
    /// Part of the wheel movement too small to be sent.
    pub(crate) wheel_rest: Point,
    pub(crate) turning: Turning,
    /// The one the application knows, in the unit of Chromium: 0 is the natural size.
    pub(crate) zoom_level: f64,
    /// The wheel was turned with Control over this document: Chromium may change the level.
    pub(crate) wheel_zooms: bool,
    /// Something was painted while nobody was there to receive it.
    pub(crate) repaint: bool,
    /// Since when Chromium has been moving the page around to take a long picture of it.
    pub(crate) posing: Option<Instant>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            size: Size::new(1024.0, 768.0),
            scale: 1.0,
            visible: false,
            focused: false,
            muted: false,
            dark: false,
            cursor: Cursor::Default,
            popup: None,
            composition: None,
            buttons: Buttons::default(),
            pointer: Point::default(),
            wheel_rest: Point::default(),
            turning: Turning::default(),
            zoom_level: 0.0,
            wheel_zooms: false,
            repaint: false,
            posing: None,
        }
    }
}

impl View {
    /// Whether what is painted is for a picture, not for the user.
    pub(crate) fn is_posing(&self) -> bool {
        self.posing.is_some_and(|since| since.elapsed() < POSE)
    }

    /// Chromium needs at least one whole pixel to paint on.
    pub(crate) fn area(&self) -> cef::Rect {
        let side = |length: f32| {
            if length.is_finite() {
                length.round().clamp(1.0, 16_384.0) as i32
            } else {
                1
            }
        };
        cef::Rect {
            x: 0,
            y: 0,
            width: side(self.size.width),
            height: side(self.size.height),
        }
    }

    /// Changes the size or the scale; tells whether each of them really changed.
    pub(crate) fn resize(&mut self, size: Size, scale: f32) -> (bool, bool) {
        let scale = if scale.is_finite() {
            scale.clamp(0.5, 8.0)
        } else {
            1.0
        };
        let before = (self.area(), self.scale);
        self.size = size;
        self.scale = scale;
        let area = self.area();
        let resized = (before.0.width, before.0.height) != (area.width, area.height);
        (resized, (before.1 - scale).abs() > f32::EPSILON)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_size_that_does_not_change_is_not_a_resize() {
        let mut view = View::default();
        assert_eq!(view.resize(Size::new(800.0, 600.0), 2.0), (true, true));
        assert_eq!(view.resize(Size::new(800.2, 600.0), 2.0), (false, false));
    }

    proptest! {
        #[test]
        fn chromium_always_gets_an_area_it_can_paint(
            width in proptest::num::f32::ANY,
            height in proptest::num::f32::ANY,
            scale in proptest::num::f32::ANY,
        ) {
            let mut view = View::default();
            view.resize(Size::new(width, height), scale);
            let area = view.area();
            prop_assert!((1..=16_384).contains(&area.width) && (1..=16_384).contains(&area.height));
            prop_assert!((0.5..=8.0).contains(&view.scale));
        }
    }
}
