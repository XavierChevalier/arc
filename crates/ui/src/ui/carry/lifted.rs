use crate::element::Throw;
use crate::geometry::Point;
use crate::motion::{Motion, Track};
use crate::paint::{Canvas, paint_alone};
use crate::scene::{Color, Command, Corners, Fill, Layer, Quad, Rect, Scene, Shadow};
use crate::time::Time;
use crate::tree::Index;
use crate::ui::Ui;
use crate::ui::dresser::Pace;

/// How closely the copy follows the pointer: a little behind, as if it had a weight.
const FOLLOW: Motion = Motion::spring(900.0, 52.0);
const LAND: Motion = Motion::spring(420.0, 36.0);

/// What a picked up element looks like, compared with how it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lift {
    /// Painted behind it: most rows have no surface of their own.
    pub fill: Option<Color>,
    pub shadow: Option<Shadow>,
    pub scale: f32,
    pub opacity: f32,
    /// How far it hangs from the pointer, for a copy that would hide where it is aimed.
    pub hang: Point,
}

impl Default for Lift {
    fn default() -> Self {
        Self {
            fill: None,
            shadow: None,
            scale: 1.03,
            opacity: 0.92,
            hang: Point::default(),
        }
    }
}

impl Lift {
    /// Lifted on a surface of this colour, with a shadow below.
    pub fn new(fill: Color, shadow: Shadow) -> Self {
        Self {
            fill: Some(fill),
            shadow: Some(shadow),
            ..Self::default()
        }
    }
}

/// A picture of an element, taken when it was picked up.
#[derive(Clone, Debug)]
pub(in crate::ui) struct Lifted {
    commands: Vec<Command>,
    pub bounds: Rect,
    corners: Corners,
    lift: Lift,
    /// The point of the element that the pointer holds.
    grip: Point,
    offset: Track<2>,
    /// From zero, in its place, to one, in the air.
    height: Track<1>,
    opacity: Track<1>,
}

impl Lifted {
    pub(super) fn follow(&mut self, offset: Point, pace: Pace) {
        self.offset
            .aim([offset.x, offset.y], pace.of(FOLLOW), pace.now);
        self.height.aim([1.0], pace.of(LAND), pace.now);
    }

    /// Goes to where the element is now.
    pub(super) fn land(&mut self, place: Rect, pace: Pace) {
        let goal = [place.x - self.bounds.x, place.y - self.bounds.y];
        let [x, y] = self.offset.goal();
        let new_goal = (goal[0] - x).abs() > 0.01 || (goal[1] - y).abs() > 0.01;
        if new_goal || self.height.goal()[0] > 0.0 {
            self.offset.aim(goal, pace.of(LAND), pace.now);
            self.height.aim([0.0], pace.of(LAND), pace.now);
        }
    }

    pub(super) fn vanish(&mut self, motion: Motion, pace: Pace) {
        if self.opacity.goal()[0] > 0.0 {
            self.opacity.aim([0.0], pace.of_opacity(motion), pace.now);
            // Stays where it was dropped.
            let place = self.offset.values(pace.now);
            self.offset.aim(place, Motion::Instant, pace.now);
        }
    }

    /// `moved` is how far the pointer took it; the copy itself is a little behind.
    pub(super) fn throw(&self, moved: Point, now: Time) -> Throw {
        let [x, y] = self.offset.velocities(now);
        Throw {
            bounds: Rect {
                x: self.bounds.x + moved.x,
                y: self.bounds.y + moved.y,
                ..self.bounds
            },
            velocity: Point::new(x, y),
        }
    }

    pub(super) fn is_still(&self, now: Time) -> bool {
        self.offset.is_settled(now) && self.height.is_settled(now) && self.opacity.is_settled(now)
    }

    pub(in crate::ui) fn paint(&self, now: Time, scene: &mut Scene) {
        let [height] = self.height.values(now);
        let [opacity] = self.opacity.values(now);
        let [x, y] = self.offset.values(now);
        let hang = self.lift.hang;
        let between = |low: f32, high: f32| low + (high - low) * height;
        scene.push(Command::Push(Layer {
            clip: None,
            opacity: opacity * between(1.0, self.lift.opacity).clamp(0.0, 1.0),
            scale: between(1.0, self.lift.scale),
            origin: [self.grip.x, self.grip.y],
            offset: [x + hang.x * height, y + hang.y * height],
        }));
        let share = height.clamp(0.0, 1.0);
        let shadow = self.lift.shadow.map(|shadow| Shadow {
            color: shadow.color.alpha(share),
            ..shadow
        });
        if self.lift.fill.is_some() || shadow.is_some() {
            let fill = self.lift.fill.unwrap_or(Color::TRANSPARENT);
            scene.push(Command::Quad(Quad {
                rect: self.bounds,
                corners: self.corners,
                fill: Fill::Solid(fill.alpha(share)),
                border: None,
                shadow,
            }));
        }
        scene.commands.extend(self.commands.iter().cloned());
        scene.push(Command::Pop);
    }
}

impl<M: Clone + 'static> Ui<M> {
    /// Takes a picture of an element as it is on screen.
    pub(super) fn lift_up(&mut self, index: Index, grip: Point) -> Lifted {
        let mut scene = Scene::default();
        let fonts = self.fonts.clone();
        let canvas = Canvas {
            engine: &mut fonts.lock(),
            viewport: self.viewport,
            clock: self.now.as_millis(),
            scene: &mut scene,
        };
        paint_alone(&mut self.tree, index, canvas);
        let node = &self.tree.nodes[index];
        let own = super::transfer(node).and_then(|transfer| transfer.lift);
        Lifted {
            commands: scene.commands,
            bounds: node.place.window_rect(),
            corners: node.style.look.corners,
            lift: own.unwrap_or(self.lift),
            grip,
            offset: Track::at_rest([0.0; 2], 0.1),
            height: Track::at_rest([0.0], 0.005),
            opacity: Track::at_rest([1.0], 0.005),
        }
    }
}
