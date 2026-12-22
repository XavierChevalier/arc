//! Colours that change together: when the light of a window is another one, everything inside goes
//! there at the same pace, whatever each element does by itself.

use super::dresser::Pace;
use crate::element::{Choreography, ElementId};
use crate::memory::Memory;
use crate::motion::{Motion, Track};
use crate::style::{Properties, Property};

/// What the colours of an element are doing in this frame, because of an ancestor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Light {
    #[default]
    Steady,
    /// It has just become another one.
    Turns(Motion),
    /// It is on its way: what follows it is not there yet.
    Turning,
}

/// The mood of an element, and how far its latest change is.
#[derive(Debug)]
struct Mood {
    value: u64,
    change: Track<1>,
}

impl Light {
    /// Reads the mood of an element, and remembers it for the next frame.
    pub(super) fn of(
        id: ElementId,
        motion: &Choreography,
        memory: &mut Memory,
        pace: Pace,
    ) -> Option<Self> {
        let (value, motion) = motion.mood?;
        let now = pace.now;
        let steady = |value| Mood {
            value,
            change: Track::at_rest([0.0], 0.002),
        };
        let mut mood = memory.take::<Mood>(id).unwrap_or_else(|| steady(value));
        let light = if mood.value == value {
            if mood.change.is_settled(now) {
                Self::Steady
            } else {
                Self::Turning
            }
        } else {
            mood = steady(value);
            mood.change.push([1.0], pace.of(motion), now);
            Self::Turns(motion)
        };
        memory.insert(id, mood);
        Some(light)
    }

    /// The properties that move because of the light.
    pub(super) fn properties(self) -> Properties {
        if self == Self::Steady {
            Properties::default()
        } else {
            Property::COLORS.into_iter().collect()
        }
    }

    /// How a property goes to its goal, given how it would by itself.
    pub(super) fn motion(self, property: Property, own: Option<Motion>) -> Motion {
        match self {
            Self::Turns(motion) if Property::COLORS.contains(&property) => motion,
            // Something else happens meanwhile, like the pointer coming over.
            _ => own.unwrap_or(Motion::Instant),
        }
    }
}
