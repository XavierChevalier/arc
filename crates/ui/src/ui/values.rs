//! Animated numbers for the application itself.

use super::Ui;
use super::dresser::Pace;
use crate::element::ElementKey;
use crate::fingerprint::FastMap;
use crate::motion::{Motion, Track};
use crate::time::Time;

/// Numbers known by name.
#[derive(Debug, Default)]
pub(super) struct Values(FastMap<ElementKey, Value>);

#[derive(Debug)]
struct Value {
    track: Track<1>,
    /// Asked for since the last frame. The others are forgotten.
    used: bool,
}

impl Values {
    /// Forgets the numbers nobody asked for. Returns whether one of the others is moving.
    pub(super) fn end_of_frame(&mut self, now: Time) -> bool {
        self.0.retain(|_, value| std::mem::take(&mut value.used));
        self.0.values().any(|value| !value.track.is_settled(now))
    }
}

impl<M: Clone + 'static> Ui<M> {
    /// A number on its way to `goal`, for a view that needs the values in between: the share of a
    /// panel that has slid in, for instance. Ask for it before each frame; the frame then says when
    /// the next one is needed. The first time, it is already there.
    pub fn animate(
        &mut self,
        key: impl Into<ElementKey>,
        goal: f32,
        motion: impl Into<Motion>,
        now: Time,
    ) -> f32 {
        let pace = Pace {
            now,
            reduced: self.reduced_motion,
        };
        let value = self.values.0.entry(key.into()).or_insert_with(|| Value {
            track: Track::at_rest([goal], 0.001),
            used: true,
        });
        value.used = true;
        if value.track.goal()[0].to_bits() != goal.to_bits() {
            value.track.aim([goal], pace.of(motion.into()), now);
        }
        value.track.values(now)[0]
    }
}
