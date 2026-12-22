//! Thin bars over the content, visible while it moves or when the pointer comes near.

use super::{JUMP, Scroll};
use crate::element::ElementId;
use crate::geometry::Point;
use crate::motion::{FADE, Motion, Track};
use crate::scene::Rect;
use crate::time::{Time, Wake};
use crate::tree::ScrollThumb;
use crate::ui::Ui;
use crate::ui::dresser::Pace;
use crate::ui::response::Outcome;

/// How long a bar stays after the last movement, in milliseconds.
const PATIENCE: f64 = 900.0;
const THICKNESS: f32 = 6.0;
const MARGIN: f32 = 2.0;
const SHORTEST: f32 = 28.0;
/// The pointer this close to the edge brings the bar out.
const REACH: f32 = 14.0;
/// Closer than this it can take the bar. Further, the button at the end of a row is still free.
const GRASP: f32 = THICKNESS + 2.0 * MARGIN;

#[derive(Debug)]
pub(super) struct Bars {
    opacity: Track<1>,
    stirred: Option<Time>,
    /// The direction of the bar under the pointer.
    near: Option<Direction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Down,
    Across,
}

/// A bar held by the pointer.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) struct BarDrag {
    id: ElementId,
    direction: Direction,
    /// Where the bar is held, from its start.
    grip: f32,
}

impl Default for Bars {
    fn default() -> Self {
        Self {
            opacity: Track::at_rest([0.0], 0.004),
            stirred: None,
            near: None,
        }
    }
}

impl Bars {
    pub(super) fn stir(&mut self, now: Time) {
        self.stirred = Some(now);
    }

    fn is_wanted(&self, now: Time) -> bool {
        self.near.is_some() || self.stirred.is_some_and(|at| now.since(at) < PATIENCE)
    }

    fn update(&mut self, pace: Pace) -> Wake {
        let goal = if self.is_wanted(pace.now) { 1.0 } else { 0.0 };
        if (self.opacity.goal()[0] - goal).abs() > f32::EPSILON {
            self.opacity.aim([goal], FADE, pace.now);
        }
        if !self.opacity.is_settled(pace.now) {
            return Wake::Now;
        }
        match self.stirred {
            Some(at) if goal > 0.0 && self.near.is_none() => Wake::At(at + PATIENCE),
            _ => Wake::Idle,
        }
    }
}

impl Scroll {
    fn position_along(&self, direction: Direction, now: Time) -> f32 {
        let position = self.position(now);
        match direction {
            Direction::Down => position.y,
            Direction::Across => position.x,
        }
    }

    fn limit_along(&self, direction: Direction) -> f32 {
        match direction {
            Direction::Down => self.limit.y,
            Direction::Across => self.limit.x,
        }
    }

    /// The bar inside `area`, if there is something to scroll.
    fn thumb(&self, direction: Direction, area: Rect, now: Time) -> Option<Rect> {
        let limit = self.limit_along(direction);
        let length = groove(direction, area);
        if limit < 1.0 || length <= SHORTEST {
            return None;
        }
        let long = self.thumb_length(direction, area);
        let start = (length - long) * self.position_along(direction, now) / limit;
        Some(match direction {
            Direction::Down => Rect::new(
                area.right() - THICKNESS - MARGIN,
                area.y + MARGIN + start,
                THICKNESS,
                long,
            ),
            Direction::Across => Rect::new(
                area.x + MARGIN + start,
                area.bottom() - THICKNESS - MARGIN,
                long,
                THICKNESS,
            ),
        })
    }

    fn thumb_length(&self, direction: Direction, area: Rect) -> f32 {
        let length = groove(direction, area);
        let share = length / (length + self.limit_along(direction));
        (length * share).max(SHORTEST)
    }
}

/// The room a bar has to move.
fn groove(direction: Direction, area: Rect) -> f32 {
    let length = match direction {
        Direction::Down => area.height,
        Direction::Across => area.width,
    };
    length - 2.0 * MARGIN
}

impl<M: Clone + 'static> Ui<M> {
    /// Prepares the bars once every position is known. Returns when they change next.
    pub(in crate::ui) fn place_scrollbars(&mut self, pace: Pace) -> Wake {
        let mut wake = Wake::Idle;
        let held = self.bar_drag.map(|drag| drag.id);
        for node in &mut self.tree.nodes {
            // The caret is enough to find one's way on a single line.
            let is_line = node.field.as_ref().is_some_and(|field| !field.multiline);
            if node.style.layout.scroll.is_none() || node.flags.leaving || is_line {
                continue;
            }
            let Some(scroll) = self.memory.get_mut::<Scroll>(node.id) else {
                continue;
            };
            if held == Some(node.id) {
                scroll.bars.stir(pace.now);
            }
            wake = wake.or_sooner(scroll.bars.update(pace));
            let opacity = scroll.bars.opacity.values(pace.now)[0];
            let near = scroll.bars.near;
            node.scrollbars = [Direction::Down, Direction::Across].map(|direction| {
                let thumb = scroll.thumb(direction, node.place.rect, pace.now)?;
                let strong = near == Some(direction) || held == Some(node.id);
                let opacity = opacity * if strong { 0.55 } else { 0.35 };
                (opacity > 0.0).then_some(ScrollThumb {
                    area: thumb,
                    opacity,
                })
            });
        }
        wake
    }

    /// The bar the pointer is close to.
    fn bar_near(&self, position: Point, reach: f32) -> Option<(ElementId, Direction, Rect, Point)> {
        let target = crate::ui::hover::hit(&self.tree, position)?;
        let mut path = self.tree.reach(target);
        path.find_map(|node| {
            if node.field.as_ref().is_some_and(|field| !field.multiline) {
                return None;
            }
            let scroll = self.memory.get::<Scroll>(node.id)?;
            let local = node.place.transform.invert(position)?;
            let area = node.place.rect;
            let near = [
                (Direction::Down, area.right() - local.x),
                (Direction::Across, area.bottom() - local.y),
            ];
            let mut near = near.into_iter().filter(|(direction, distance)| {
                (0.0..reach).contains(distance)
                    && scroll.thumb(*direction, area, self.now).is_some()
            });
            near.next()
                .map(|(direction, _)| (node.id, direction, area, local))
        })
    }

    /// Follows the pointer: brings a bar out, or drags it. Returns whether it holds one.
    pub(in crate::ui) fn move_scrollbars(&mut self, out: &mut Outcome<M>) -> bool {
        if let Some(drag) = self.bar_drag {
            self.drag_bar(drag);
            out.consumed = true;
            out.redraw = true;
            return true;
        }
        let pointer = self.interaction.pointer;
        let near = pointer.and_then(|position| self.bar_near(position, REACH));
        let near = near.map(|(id, direction, ..)| (id, direction));
        if near != self.near_bar() {
            for id in [self.near_bar().map(|(id, _)| id), near.map(|(id, _)| id)] {
                if let Some(scroll) = id.and_then(|id| self.memory.get_mut::<Scroll>(id)) {
                    let mine = near.filter(|(near, _)| Some(*near) == id);
                    scroll.bars.near = mine.map(|(_, direction)| direction);
                    scroll.bars.stir(self.now);
                }
            }
            self.bar_hover = near.map(|(id, _)| id);
            out.redraw = true;
        }
        false
    }

    fn near_bar(&self) -> Option<(ElementId, Direction)> {
        let id = self.bar_hover?;
        Some((id, self.memory.get::<Scroll>(id)?.bars.near?))
    }

    /// Returns whether the press is for a bar.
    pub(in crate::ui) fn press_scrollbar(&mut self, position: Point, out: &mut Outcome<M>) -> bool {
        let Some((id, direction, area, local)) = self.bar_near(position, GRASP) else {
            return false;
        };
        let Some(scroll) = self.memory.get::<Scroll>(id) else {
            return false;
        };
        let Some(thumb) = scroll.thumb(direction, area, self.now) else {
            return false;
        };
        let (at, start, long) = match direction {
            Direction::Down => (local.y, thumb.y, thumb.height),
            Direction::Across => (local.x, thumb.x, thumb.width),
        };
        let on_thumb = (start..start + long).contains(&at);
        // Pressed beside the bar: its middle comes under the pointer.
        let grip = if on_thumb { at - start } else { long / 2.0 };
        let drag = BarDrag {
            id,
            direction,
            grip,
        };
        self.bar_drag = Some(drag);
        if !on_thumb {
            self.drag_bar(drag);
        }
        out.consumed = true;
        out.redraw = true;
        true
    }

    fn drag_bar(&mut self, drag: BarDrag) {
        let BarDrag {
            id,
            direction,
            grip,
        } = drag;
        let (Some(node), Some(position)) = (self.tree.find(id), self.interaction.pointer) else {
            return;
        };
        let Some(local) = node.place.transform.invert(position) else {
            return;
        };
        let area = node.place.rect;
        let Some(scroll) = self.memory.get_mut::<Scroll>(id) else {
            return;
        };
        let room = groove(direction, area) - scroll.thumb_length(direction, area);
        let along = match direction {
            Direction::Down => local.y - area.y,
            Direction::Across => local.x - area.x,
        };
        let share = ((along - MARGIN - grip) / room.max(1.0)).clamp(0.0, 1.0);
        let mut goal = scroll.goal();
        match direction {
            Direction::Down => goal.y = share * scroll.limit.y,
            Direction::Across => goal.x = share * scroll.limit.x,
        }
        scroll.move_to(goal, Motion::Instant, self.now);
    }

    /// For assistive technologies: one page in a direction, or as far as needed.
    pub(in crate::ui) fn scroll_page(&mut self, id: ElementId, pages: Point) -> bool {
        let pace = self.pace();
        let Some(scroll) = self.memory.get_mut::<Scroll>(id) else {
            return false;
        };
        let by = Point::new(pages.x * scroll.port.width, pages.y * scroll.port.height);
        scroll.move_to(scroll.goal() + by, pace.of(JUMP), pace.now);
        true
    }

    /// Where an element is scrolled, and how far it can be.
    pub(in crate::ui) fn scroll_of(&self, id: ElementId) -> Option<(Point, Point)> {
        let scroll = self.memory.get::<Scroll>(id)?;
        Some((scroll.goal(), scroll.limit))
    }
}
