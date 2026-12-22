//! Styles on their way from one value to another, entrances and exits.

use super::interaction::Interaction;
use super::mood::Light;
use crate::element::{Choreography, Content, ElementId, Presence, fade_along};
use crate::memory::Memory;
use crate::motion::{Motion, Track};
use crate::style::{
    BoxStyle, Direction, Edges, Length, NUMBERS, Numbers, Properties, Property, StateSet, Style,
    Type,
};
use crate::time::Time;
use crate::tree::{self, Collapse, Node, Shown, Tree};

/// How the clock of the interface runs.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pace {
    pub now: Time,
    /// The person asked for less motion.
    pub reduced: bool,
}

impl Pace {
    pub(super) fn of(self, motion: Motion) -> Motion {
        if self.reduced {
            motion.reduced(false)
        } else {
            motion
        }
    }

    pub(super) fn of_opacity(self, motion: Motion) -> Motion {
        if self.reduced {
            motion.reduced(true)
        } else {
            motion
        }
    }
}

pub(super) struct Dresser<'a, M> {
    pub interaction: &'a Interaction,
    pub memory: &'a mut Memory,
    pub previous: &'a Tree<M>,
    pub pace: Pace,
    /// Something will look different at the next frame.
    pub moving: bool,
    pub light: Light,
}

/// The properties of an element that have not reached their goal.
#[derive(Debug, Default)]
struct StyleTracks(Vec<(Property, Numbers, Track<NUMBERS>)>);

/// The entrance or the exit of an element.
#[derive(Debug)]
pub(super) struct Appearance {
    leaving: bool,
    opacity: Track<1>,
    /// Scale, offset and height. Shares are counted in percents, to be as precise as pixels.
    pose: Track<4>,
}

/// The value of a [`Content::Gauge`].
#[derive(Debug)]
struct GaugeTrack(Track<1>);

impl<M> tree::Dresser<M> for Dresser<'_, M> {
    fn state_of(&self, id: ElementId) -> StateSet {
        self.interaction.state_of(id)
    }

    fn keyboard_within(&self, id: ElementId) -> bool {
        self.interaction.keyboard_path.contains(&id)
    }

    fn dress(&mut self, node: &mut Node<M>, parent: Option<&Node<M>>) {
        let motion = node.motion.take();
        let light = motion.as_ref();
        let light = light.and_then(|motion| Light::of(node.id, motion, self.memory, self.pace));
        self.light = light.unwrap_or(self.light);
        self.change_style(node, parent, motion.as_deref());
        node.shown = Shown::from(&node.style.look);
        if let Some(motion) = &motion {
            self.appear(node, parent, motion);
        }
        node.motion = motion;
        if let Content::Gauge(gauge) = &mut node.content {
            let track = self.memory.take::<GaugeTrack>(node.id).map(|gauge| gauge.0);
            let mut track = track.unwrap_or_else(|| Track::at_rest([gauge.goal], 0.001));
            if track.goal()[0].to_bits() != gauge.goal.to_bits() {
                track.aim([gauge.goal], self.pace.of(gauge.motion), self.pace.now);
            }
            [gauge.shown] = track.values(self.pace.now);
            self.moving |= !track.is_settled(self.pace.now);
            self.memory.insert(node.id, GaugeTrack(track));
        }
    }
}

impl<M> Dresser<'_, M> {
    fn change_style(
        &mut self,
        node: &mut Node<M>,
        parent: Option<&Node<M>>,
        motion: Option<&Choreography>,
    ) {
        let own = motion.map_or_else(Properties::default, Choreography::animated);
        let animated = own.and(self.light.properties());
        if animated.is_empty() {
            // What the light began is over.
            self.memory.remove::<StyleTracks>(node.id);
            return;
        }
        // An element that has just appeared has no other style to come from.
        let Some(old) = self.previous.find(node.id) else {
            return;
        };
        let tracks = self.memory.take::<StyleTracks>(node.id);
        if tracks.is_none() && old.style == node.style {
            return;
        }
        let tracks = tracks.unwrap_or_default();
        let old_parent = old.parent.map(|parent| &self.previous.nodes[parent]);
        let families = [parent, old_parent].map(|parent| parent.map(|p| p.style.text));

        let mut moving = StyleTracks::default();
        for property in animated.iter() {
            let own = motion.and_then(|motion| motion.motion_of(property));
            let motion = self.light.motion(property, own);
            let known = tracks.0.iter().find(|(known, ..)| *known == property);
            if known.is_none() && inherits(property, [&node.style, &old.style], families) {
                continue;
            }
            let motion = if property == Property::Opacity {
                self.pace.of_opacity(motion)
            } else {
                self.pace.of(motion)
            };
            let known = known.map(|(_, numbers, track)| (numbers, track));
            let step = self.step(property, known, &old.style, &node.style, motion);
            moving.0.extend(step);
        }
        for (property, numbers, track) in &moving.0 {
            let values = track.values(self.pace.now);
            Numbers { values, ..*numbers }.write(*property, &mut node.style);
        }
        if !moving.0.is_empty() {
            let now = self.pace.now;
            self.moving |= moving.0.iter().any(|(.., track)| !track.is_settled(now));
            self.memory.insert(node.id, moving);
        }
    }

    /// Goes on with a movement, or starts it if the goal is new. `None` once it is over.
    fn step(
        &self,
        property: Property,
        known: Option<(&Numbers, &Track<NUMBERS>)>,
        old: &Style,
        goal: &Style,
        motion: Motion,
    ) -> Option<(Property, Numbers, Track<NUMBERS>)> {
        let now = self.pace.now;
        let target = Numbers::read(property, goal, old);
        let mut track = match known {
            Some((numbers, track)) if numbers.shape == target.shape => *track,
            _ => {
                let from = Numbers::read(property, old, goal);
                if from.shape != target.shape {
                    return None;
                }
                Track::at_rest(from.values, precision(property))
            }
        };
        let target = target.by_the_shortest_turn(property, &track.goal());
        if !track.is_aimed_at(target.values) {
            track.aim(target.values, motion, now);
        }
        let matters = !track.is_settled(now) || track.is_held(now);
        matters.then_some((property, target, track))
    }

    fn appear(&mut self, node: &mut Node<M>, parent: Option<&Node<M>>, motion: &Choreography) {
        let Pace { now, .. } = self.pace;
        let known = self.memory.take::<Appearance>(node.id);
        // The rows of a list that goes away go with it, unless they were asked to do more.
        let follows = !motion.exit.is_some_and(|(to, _)| to.with_parent)
            && parent.is_some_and(|parent| parent.flags.leaving);
        let has_begun = known.as_ref().is_some_and(|known| known.leaving);
        let leaving = node.flags.leaving && (has_begun || !follows);
        let mut appearance = match known {
            Some(appearance) => appearance,
            None if leaving => Appearance::at(Presence::HERE),
            None => match motion.enter {
                Some((from, _)) if self.makes_an_entrance(node, parent, from) => Appearance {
                    // It has a goal to be given.
                    leaving: true,
                    ..Appearance::at(from)
                },
                _ => return,
            },
        };
        if appearance.leaving != leaving {
            let (goal, motion) = if leaving {
                motion.exit.unwrap_or((Presence::HERE, Motion::Instant))
            } else {
                let way = motion.enter.or(motion.exit).map(|(_, motion)| motion);
                (Presence::HERE, way.unwrap_or(Motion::Instant))
            };
            appearance.aim(goal, motion, self.pace);
            appearance.leaving = leaving;
        }
        appearance.show(node, parent, now);
        if appearance.is_moving(now) {
            self.moving = true;
        }
        if leaving || appearance.is_moving(now) {
            self.memory.insert(node.id, appearance);
        }
    }

    fn makes_an_entrance(&self, node: &Node<M>, parent: Option<&Node<M>>, from: Presence) -> bool {
        let is_new = self.previous.find(node.id).is_none();
        let old_parent = parent.and_then(|parent| self.previous.find(parent.id));
        let beside_old = old_parent.is_some() || from.with_parent;
        let window_is_new = self.previous.nodes.is_empty();
        let is_row = parent.is_some_and(|parent| parent.list.is_some());
        is_new && beside_old && !window_is_new && !is_row
    }
}

impl Appearance {
    /// That of an element with nothing left to show.
    pub(super) fn over() -> Self {
        Self {
            leaving: true,
            ..Self::at(Presence::fade())
        }
    }

    fn at(presence: Presence) -> Self {
        Self {
            leaving: false,
            opacity: Track::at_rest([presence.opacity], 0.004),
            pose: Track::at_rest(pose(presence), 0.1),
        }
    }

    fn aim(&mut self, goal: Presence, motion: Motion, pace: Pace) {
        let fade = pace.of_opacity(fade_along(motion));
        self.opacity.aim([goal.opacity], fade, pace.now);
        self.pose.aim(pose(goal), pace.of(motion), pace.now);
    }

    fn is_moving(&self, now: Time) -> bool {
        !(self.opacity.is_settled(now) && self.pose.is_settled(now))
    }

    /// Whether an element on its way out has nothing left to show.
    pub(super) fn is_over(&self, now: Time) -> bool {
        let [.., height] = self.pose.goal();
        let invisible = self.opacity.values(now)[0] <= 0.0 && height > 0.0;
        self.leaving && (invisible || !self.is_moving(now))
    }

    fn show<M>(&self, node: &mut Node<M>, parent: Option<&Node<M>>, now: Time) {
        let [opacity] = self.opacity.values(now);
        let [scale, x, y, height] = self.pose.values(now);
        node.shown.opacity *= opacity.clamp(0.0, 1.0);
        node.shown.scale *= (scale / 100.0).max(0.0);
        node.shown.offset[0] += x;
        node.shown.offset[1] += y;
        let share = (height / 100.0).clamp(0.0, 1.0);
        node.collapse = (share < 1.0).then(|| {
            let parent = parent.map(|parent| (parent.style.layout, parent.children.len()));
            Box::new(Collapse {
                share,
                outside: folded(node.style.layout, parent, share),
            })
        });
    }
}

fn pose(presence: Presence) -> [f32; 4] {
    let [x, y] = presence.offset;
    [presence.scale * 100.0, x, y, presence.height * 100.0]
}

/// The style of a folded element for its parent: its height is what is left of it, and so is the
/// space around it.
fn folded(style: BoxStyle, parent: Option<(BoxStyle, usize)>, share: f32) -> BoxStyle {
    let in_column = |(parent, _): &(BoxStyle, usize)| parent.direction == Direction::Column;
    let below = parent.filter(in_column);
    // The gap next to the last child does not exist.
    let gap = below.map_or(
        0.0,
        |(parent, children)| {
            if children > 1 { parent.gap_y } else { 0.0 }
        },
    );
    let shrunk = |length: Length| match length {
        Length::Px(pixels) => Length::Px(pixels * share),
        other => other,
    };
    let bottom = match style.margin.bottom {
        Length::Px(pixels) => Length::Px(pixels * share - gap * (1.0 - share)),
        other => other,
    };
    BoxStyle {
        height: Length::Auto,
        min_height: Length::Px(0.0),
        max_height: Length::Auto,
        basis: if below.is_some() {
            Length::Auto
        } else {
            style.basis
        },
        grow: if below.is_some() { 0.0 } else { style.grow },
        shrink: if below.is_some() { 0.0 } else { style.shrink },
        padding: Edges {
            top: 0.0,
            bottom: 0.0,
            ..style.padding
        },
        margin: Edges {
            top: shrunk(style.margin.top),
            bottom,
            ..style.margin
        },
        ..style
    }
}

/// Texts follow the colour of their ancestors without a movement of their own: two in a row would
/// lag behind.
fn inherits(property: Property, styles: [&Style; 2], families: [Option<Type>; 2]) -> bool {
    let same = |own: &Type, parent: &Type| match property {
        Property::TextColor => own.color == parent.color,
        Property::TextSize => own.same_size(parent),
        Property::Weight => own.weight == parent.weight,
        _ => false,
    };
    let mut pairs = styles.into_iter().zip(families);
    pairs.all(|(style, parent)| parent.is_some_and(|parent| same(&style.text, &parent)))
}

/// The distance under which nobody sees a difference.
fn precision(property: Property) -> f32 {
    match property {
        Property::Fill
        | Property::Border
        | Property::Shadow
        | Property::Grain
        | Property::Opacity
        | Property::Scale
        | Property::Grow
        | Property::TextColor => 0.002,
        Property::Weight => 5.0,
        _ => 0.05,
    }
}
