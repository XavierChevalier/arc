//! What interactions tell the mapping functions of an element.

use crate::geometry::Point;
use crate::input::Modifiers;
use crate::scene::Rect;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    /// In window coordinates; the middle of the element when the keyboard was used.
    pub position: Point,
    /// The element, in window coordinates: where to hang a menu.
    pub bounds: Rect,
    pub modifiers: Modifiers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPhase {
    /// The pointer moved far enough for the gesture to be a drag.
    Start,
    Move,
    End,
    /// Interrupted: put things back.
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    pub phase: DragPhase,
    /// Where the button went down, in window coordinates.
    pub origin: Point,
    /// Where the pointer is, in window coordinates.
    pub position: Point,
    /// Movement since the previous message of the same drag.
    pub delta: Point,
    /// The element, in window coordinates.
    pub bounds: Rect,
    pub modifiers: Modifiers,
}

impl Drag {
    /// Movement since the button went down.
    pub fn total(&self) -> Point {
        self.position - self.origin
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    /// In window coordinates.
    pub position: Point,
    /// In logical pixels. Positive values reveal what is above or on the left.
    pub delta: Point,
    /// Comes from a touchpad: no smoothing needed.
    pub precise: bool,
    pub modifiers: Modifiers,
}

/// Two fingers going sideways on a touchpad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Swipe {
    /// The distance in logical pixels since the previous message. Positive when the fingers go to
    /// the left: towards what comes next.
    Moved(f32),
    /// The gesture is over. The speed the fingers had, in pixels per second.
    Ended(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FileDrop {
    pub paths: Vec<PathBuf>,
    /// In window coordinates.
    pub position: Point,
}
