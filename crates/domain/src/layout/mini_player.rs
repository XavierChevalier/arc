//! The floating video and the corner it rests in.

use super::metrics::{GAP, MINI_PLAYER_MAX, MINI_PLAYER_MIN};
use crate::geometry::{Point, Rect, Size};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

/// Seconds a thrown player would keep gliding: long enough to reach the far corner with a flick,
/// short enough for a slow drop to stay where it is.
const GLIDE: f32 = 0.18;
const MARGIN: f32 = 2.0 * GAP;

impl Corner {
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    /// Where a player showing `video` rests inside `area`.
    pub fn place(self, area: Rect, video: Size) -> Rect {
        let room = area.inset(MARGIN);
        let Size { width, height } = player_size(video);
        let (width, height) = (width.min(room.width), height.min(room.height));
        let (left, top) = (room.x, room.y);
        let (right, bottom) = (room.right() - width, room.bottom() - height);
        let (x, y) = match self {
            Self::TopLeft => (left, top),
            Self::TopRight => (right, top),
            Self::BottomLeft => (left, bottom),
            Self::BottomRight => (right, bottom),
        };
        Rect::new(x, y, width, height)
    }

    /// The corner a player goes to when it is let go over `area`. `velocity` is in pixels per
    /// second: a player can be thrown.
    pub fn after_drop(area: Rect, player: Rect, velocity: Point) -> Self {
        let landing = player
            .center()
            .offset(Point::new(velocity.x * GLIDE, velocity.y * GLIDE));
        let middle = area.center();
        match (landing.x < middle.x, landing.y < middle.y) {
            (true, true) => Self::TopLeft,
            (false, true) => Self::TopRight,
            (true, false) => Self::BottomLeft,
            (false, false) => Self::BottomRight,
        }
    }
}

/// The size asked for, or less when it is not allowed, in the proportions of the video. Very tall
/// or very wide videos get black bars, so that the controls always fit.
fn player_size(video: Size) -> Size {
    let known = video.width.is_finite()
        && video.height.is_finite()
        && video.width > 0.0
        && video.height > 0.0;
    let usual = Size::new(MINI_PLAYER_MAX.width, MINI_PLAYER_MAX.width * 9.0 / 16.0);
    let video = if known { video } else { usual };
    let scale = (MINI_PLAYER_MAX.width / video.width)
        .min(MINI_PLAYER_MAX.height / video.height)
        .min(1.0);
    Size::new(
        (video.width * scale).max(MINI_PLAYER_MIN.width),
        (video.height * scale).max(MINI_PLAYER_MIN.height),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const AREA: Rect = Rect::new(256.0, 8.0, 936.0, 784.0);
    const VIDEO: Size = Size::new(1920.0, 1080.0);
    const STILL: Point = Point::new(0.0, 0.0);

    #[test]
    fn the_player_keeps_the_proportions_of_the_video() {
        let player = Corner::BottomRight.place(AREA, VIDEO);
        assert!((player.width / player.height - 16.0 / 9.0).abs() < 0.01);
        assert!((AREA.right() - player.right() - 16.0).abs() < 0.01);
    }

    #[test]
    fn the_player_is_as_small_as_asked_within_limits() {
        let width = |width: f32| {
            let video = Size::new(width, width * 9.0 / 16.0);
            Corner::BottomRight.place(AREA, video).width
        };
        assert!((width(300.0) - 300.0).abs() < 0.01);
        assert!((width(20.0) - MINI_PLAYER_MIN.width).abs() < 0.01);
        assert!((width(900.0) - MINI_PLAYER_MAX.width).abs() < 0.01);
    }

    #[test]
    fn a_video_of_unknown_size_gets_usual_proportions() {
        let unknown = Corner::TopLeft.place(AREA, Size::new(0.0, 0.0));
        assert_eq!(unknown, Corner::TopLeft.place(AREA, VIDEO));
    }

    #[test]
    fn a_flick_sends_the_player_across_the_window() {
        let player = Corner::BottomRight.place(AREA, VIDEO);
        let flick = Point::new(-3_000.0, 0.0);
        assert_eq!(Corner::after_drop(AREA, player, flick), Corner::BottomLeft);
    }

    proptest! {
        #[test]
        fn a_player_let_go_in_its_corner_stays_there(
            corner in prop::sample::select(Corner::ALL.to_vec()),
            width in 1.0_f32..4000.0,
            height in 1.0_f32..4000.0,
        ) {
            let player = corner.place(AREA, Size::new(width, height));
            prop_assert_eq!(Corner::after_drop(AREA, player, STILL), corner);
        }

        #[test]
        fn a_player_never_leaves_its_area(
            corner in prop::sample::select(Corner::ALL.to_vec()),
            area in (0.0_f32..2000.0, 0.0_f32..2000.0),
            video in (0.0_f32..4000.0, 0.0_f32..4000.0),
        ) {
            let area = Rect::new(10.0, 10.0, area.0, area.1);
            let player = corner.place(area, Size::new(video.0, video.1));
            prop_assert!(player.x >= area.x && player.y >= area.y);
            prop_assert!(player.right() <= area.right() + 0.01);
            prop_assert!(player.bottom() <= area.bottom() + 0.01);
        }
    }
}
