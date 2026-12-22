//! Where the window is among its spaces: on one of them, or between two while fingers swipe.

use solstice_application::State;
use solstice_application::state::Window;
use solstice_domain::layout::{SpaceSwipe, WindowLayout};
use solstice_domain::theme::Palette;
use solstice_ui::motion::{self, Motion};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Strip {
    /// 1.5 is half-way between the second space and the third.
    pub position: f32,
    /// Fingers hold the strip: it follows them exactly instead of having a movement of its own.
    pub held: bool,
}

impl Strip {
    pub(crate) fn of(state: &State, window: &Window, layout: &WindowLayout) -> Self {
        let spaces = state.workspace_of(window).spaces();
        let current = spaces.iter().position(|space| space.id == window.space);
        let current = current.unwrap_or_default();
        let swipe = SpaceSwipe {
            width: layout.sidebar.unwrap_or(layout.floating_sidebar).width,
            current,
            count: spaces.len(),
        };
        let travelled = window.sidebar.swipe;
        Self {
            position: travelled.map_or(current as f32, |travelled| swipe.position(travelled)),
            held: travelled.is_some(),
        }
    }

    /// How everything that depends on the position goes to its place.
    pub(crate) const fn motion(self) -> Motion {
        if self.held {
            Motion::Held
        } else {
            motion::SIDEBAR
        }
    }

    /// How far a space is, counted in spaces: negative for those already passed.
    pub(crate) fn distance(self, index: usize) -> f32 {
        index as f32 - self.position
    }

    /// One on the space itself, zero from the next one on.
    pub(crate) fn nearness(self, index: usize) -> f32 {
        (1.0 - self.distance(index).abs()).max(0.0)
    }

    /// The colours of the space, or something between those of two neighbours.
    pub(crate) fn palette(self, state: &State, window: &Window) -> Palette {
        if !self.held {
            return state.palette(window);
        }
        let spaces = state.workspace_of(window).spaces();
        let of = |index: usize| {
            let space = spaces.get(index)?;
            Some(Palette::new(&space.theme, state.scheme()))
        };
        let position = self.position.max(0.0);
        let left = position.floor() as usize;
        match (of(left), of(left + 1)) {
            (Some(left), Some(right)) => left.blend(&right, position.fract()),
            (Some(only), None) => only,
            _ => state.palette(window),
        }
    }
}
