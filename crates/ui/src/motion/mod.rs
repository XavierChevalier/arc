//! How things move: springs that can be interrupted, and short fades.
//!
//! A motion is a plain value given to [`Element::transition`](crate::Element::transition) and its
//! siblings. Positions are computed from the time elapsed since the last change of goal, never
//! accumulated from frame to frame: the movement is the same at 30 and at 144 frames a second.

mod spring;
mod track;

pub use spring::Spring;
pub(crate) use track::Track;

/// The way a value goes to its goal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// At once.
    Instant,
    Spring(Spring),
    /// In a fixed time, slowing down at the end. For opacity.
    Tween {
        millis: f32,
    },
    /// In the hand of the user: follows the goal exactly. What was left of an earlier movement
    /// still melts away, and the movement that comes next goes on at the speed of the hand.
    Held,
}

/// Hover, press and colours.
pub const TOUCH: Motion = Motion::spring(700.0, 50.0);
/// Rows that make room, are reordered or unfold.
pub const ROWS: Motion = Motion::spring(420.0, 36.0);
/// Panels, menus and dialogs.
pub const PANELS: Motion = Motion::spring(320.0, 28.0);
/// Large surfaces that slide.
pub const SIDEBAR: Motion = Motion::spring(260.0, 30.0);
/// Things that only appear and disappear.
pub const FADE: Motion = Motion::Tween { millis: 120.0 };

impl Motion {
    pub const fn spring(stiffness: f32, damping: f32) -> Self {
        Self::Spring(Spring::new(stiffness, damping))
    }

    /// What is left of the motion for people who asked for less of it.
    pub(crate) fn reduced(self, is_opacity: bool) -> Self {
        match self {
            Self::Instant | Self::Held => Self::Instant,
            _ if is_opacity => FADE,
            _ => Self::Instant,
        }
    }
}

impl From<Spring> for Motion {
    fn from(spring: Spring) -> Self {
        Self::Spring(spring)
    }
}
