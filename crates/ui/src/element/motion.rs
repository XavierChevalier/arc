//! How an element moves when it changes, comes, goes or makes room.

use super::{Element, ElementKey};
use crate::motion::{FADE, Motion};
use crate::style::{Properties, Property};

/// How an element looks when it is not there: where it comes from, or where it goes.
///
/// ```
/// use solstice_ui::Presence;
///
/// let menu = Presence::fade().scale(0.96);
/// let row = Presence::fade().collapse();
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
#[must_use = "a presence has an effect only on the element it is given to"]
pub struct Presence {
    pub(crate) opacity: f32,
    pub(crate) scale: f32,
    pub(crate) offset: [f32; 2],
    /// Share of the height.
    pub(crate) height: f32,
    pub(crate) with_parent: bool,
}

impl Presence {
    /// Exactly as when it is there.
    pub(crate) const HERE: Self = Self {
        opacity: 1.0,
        scale: 1.0,
        offset: [0.0; 2],
        height: 1.0,
        with_parent: false,
    };

    /// Transparent.
    pub const fn fade() -> Self {
        Self {
            opacity: 0.0,
            ..Self::HERE
        }
    }

    pub const fn opacity(self, opacity: f32) -> Self {
        Self { opacity, ..self }
    }

    pub const fn scale(self, scale: f32) -> Self {
        Self { scale, ..self }
    }

    /// Displaced by this many pixels.
    pub const fn slide(self, x: f32, y: f32) -> Self {
        Self {
            offset: [x, y],
            ..self
        }
    }

    /// Without height: the siblings below make room, or close the gap, along with the movement.
    pub const fn collapse(self) -> Self {
        Self {
            height: 0.0,
            ..self
        }
    }

    /// Also plays when the parent comes or goes at the same time. Otherwise the rows of a list
    /// that opens are simply there.
    pub const fn with_parent(self) -> Self {
        Self {
            with_parent: true,
            ..self
        }
    }
}

/// What an element that glides does when it has just come.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Arrival {
    /// It is there at once.
    #[default]
    Settled,
    /// It opens as the others make room.
    Unfolding,
    /// It opens too, unless it has the place of another element to start from.
    Succeeding(ElementKey),
}

/// Every movement of an element.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Choreography {
    /// The last one that holds a property wins.
    pub transitions: Vec<(Properties, Motion)>,
    pub glide: Option<Motion>,
    pub arrival: Arrival,
    pub enter: Option<(Presence, Motion)>,
    pub exit: Option<(Presence, Motion)>,
    /// Tells one light from another, for the colours of everything inside.
    pub mood: Option<(u64, Motion)>,
}

impl Choreography {
    /// The properties that have a movement of their own.
    pub(crate) fn animated(&self) -> Properties {
        let each = self.transitions.iter().map(|(properties, _)| *properties);
        each.fold(Properties::default(), Properties::and)
    }

    pub(crate) fn motion_of(&self, property: Property) -> Option<Motion> {
        let mut latest = self.transitions.iter().rev();
        let found = latest.find(|(properties, _)| properties.contains(property));
        found.map(|(_, motion)| *motion)
    }
}

/// Opacity has no mass: it fades in a fixed time while the rest springs.
pub(crate) fn fade_along(motion: Motion) -> Motion {
    match motion {
        Motion::Spring(_) => FADE,
        other => other,
    }
}

impl<M> Element<M> {
    fn choreography(&mut self) -> &mut Choreography {
        self.motion.get_or_insert_default()
    }

    /// Goes smoothly from the old style to the new one, whatever the cause: another value in the
    /// view, the pointer coming over, a press. Applies to every property made of numbers or
    /// colours. The first look of an element is not animated: see [`Self::enter`].
    pub fn transition(mut self, motion: impl Into<Motion>) -> Self {
        let every = (Properties::EVERY, motion.into());
        self.choreography().transitions.push(every);
        self
    }

    /// Like [`Self::transition`], for some properties only. The latest call wins.
    pub fn transition_of(
        mut self,
        properties: impl IntoIterator<Item = Property>,
        motion: impl Into<Motion>,
    ) -> Self {
        let some = (properties.into_iter().collect(), motion.into());
        self.choreography().transitions.push(some);
        self
    }

    /// The colours of everything inside go together to their new values, with this motion, each
    /// time `mood` is another number: the light of a window that changes. The rest of the time,
    /// each element does what it wants.
    pub fn mood(mut self, mood: u64, motion: impl Into<Motion>) -> Self {
        self.choreography().mood = Some((mood, motion.into()));
        self
    }

    /// Slides to its new place when siblings come, go or change order. Needs a key.
    pub fn glide(mut self, motion: impl Into<Motion>) -> Self {
        self.choreography().glide = Some(motion.into());
        self
    }

    /// With [`Self::glide`]: when the element joins siblings that stay, it opens from the side away
    /// from them while they make room. Alone, it is there at once.
    pub fn unfold(mut self) -> Self {
        self.choreography().arrival = Arrival::Unfolding;
        self
    }

    /// Like [`Self::unfold`]. But when the element comes as the one with this key goes, wherever
    /// that was, it takes its place at once and goes on from there: they look like one thing.
    pub fn succeed(mut self, key: impl Into<ElementKey>) -> Self {
        self.choreography().arrival = Arrival::Succeeding(key.into());
        self
    }

    /// Plays when the element appears in a parent that was already there.
    pub fn enter(mut self, from: Presence, motion: impl Into<Motion>) -> Self {
        self.choreography().enter = Some((from, motion.into()));
        self
    }

    /// Plays when the view no longer returns the element, which stays visible until the end but
    /// answers nothing. Needs a key.
    pub fn exit(mut self, to: Presence, motion: impl Into<Motion>) -> Self {
        self.choreography().exit = Some((to, motion.into()));
        self
    }

    /// The same way in and out.
    pub fn presence(self, away: Presence, motion: impl Into<Motion>) -> Self {
        let motion = motion.into();
        self.enter(away, motion).exit(away, motion)
    }
}
