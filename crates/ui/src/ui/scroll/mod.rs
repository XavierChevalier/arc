//! Elements larger than what they show.

mod bar;
mod list;
mod reveal;
mod swipe;
mod wheel;

pub(super) use bar::BarDrag;
pub(super) use list::{is_short, rows_to_build};
pub(super) use reveal::Reveal;
pub(super) use swipe::Swiping;
pub(super) use wheel::WheelLatch;

use super::Ui;
use super::dresser::Pace;
use crate::element::ElementId;
use crate::geometry::{Point, Size};
use crate::motion::{Motion, Track};
use crate::scene::Rect;
use crate::time::Time;
use crate::tree::{Index, Tree};
use bar::Bars;

/// Where the notches of a wheel and the keyboard go: fast, and without overshoot.
const JUMP: Motion = Motion::spring(420.0, 42.0);

/// The scroll of an element, kept as long as it exists.
#[derive(Debug)]
pub(super) struct Scroll {
    position: Track<2>,
    /// The largest position.
    limit: Point,
    /// The size of what can be seen at once.
    pub port: Size,
    /// Laid out at least once.
    known: bool,
    bars: Bars,
    /// The row a list was last asked to show.
    revealed_row: Option<usize>,
}

impl Default for Scroll {
    fn default() -> Self {
        Self {
            position: Track::at_rest([0.0; 2], 0.1),
            limit: Point::default(),
            port: Size::default(),
            known: false,
            bars: Bars::default(),
            revealed_row: None,
        }
    }
}

impl Scroll {
    pub(super) fn position(&self, now: Time) -> Point {
        self.clamp(self.position.values(now))
    }

    fn goal(&self) -> Point {
        self.clamp(self.position.goal())
    }

    fn clamp(&self, [x, y]: [f32; 2]) -> Point {
        Point::new(x.clamp(0.0, self.limit.x), y.clamp(0.0, self.limit.y))
    }

    /// Whether there is anything to see that way.
    fn can_move(&self, by: Point) -> bool {
        let goal = self.goal();
        let after = self.clamp([goal.x + by.x, goal.y + by.y]);
        after.distance(goal) > 0.01
    }

    fn move_to(&mut self, goal: Point, motion: Motion, now: Time) {
        let Point { x, y } = self.clamp([goal.x, goal.y]);
        if !self.position.is_aimed_at([x, y]) {
            self.position.aim([x, y], motion, now);
            self.bars.stir(now);
        }
    }

    /// Moves by a small step, if there is anything that way. Returns whether there is.
    pub(super) fn drift(&mut self, direction: Point, by: Point, now: Time) -> bool {
        let possible = self.can_move(direction);
        if possible {
            self.move_to(self.position(now) + by, Motion::Instant, now);
        }
        possible
    }

    /// Goes back to the start at once.
    pub(super) fn rewind(&mut self, now: Time) {
        self.position.aim([0.0; 2], Motion::Instant, now);
    }

    /// Learns the sizes found by the layout.
    fn measure(&mut self, port: Size, content: Size, now: Time) {
        self.port = port;
        self.limit = Point::new(
            (content.width - port.width).max(0.0),
            (content.height - port.height).max(0.0),
        );
        self.known = true;
        let goal = self.goal();
        if !self.position.is_aimed_at([goal.x, goal.y]) {
            // The end came closer: there is nothing beyond to show.
            self.position.aim([goal.x, goal.y], Motion::Instant, now);
        }
    }
}

/// The size of the content, from the top left corner of the element.
fn extent<M>(tree: &Tree<M>, index: Index) -> Size {
    let node = &tree.nodes[index];
    let layout = &node.style.layout;
    let mut extent = Size::default();
    for child in node.children.clone() {
        let child_node = &tree.nodes[child];
        if child_node.flags.leaving && child_node.style.layout.absolute || child_node.floats() {
            continue;
        }
        let at = tree.laid_out(child);
        let margin = child_node.measure.layout.margin;
        extent.width = extent.width.max(at.right() + margin.right);
        extent.height = extent.height.max(at.bottom() + margin.bottom);
    }
    Size::new(
        if layout.scrolls_x() {
            extent.width + layout.padding.right
        } else {
            0.0
        },
        if layout.scrolls_y() {
            extent.height + layout.padding.bottom
        } else {
            0.0
        },
    )
}

impl<M: Clone + 'static> Ui<M> {
    /// Moves the content of every element that scrolls, once sizes are known and before positions
    /// are.
    pub(super) fn scroll_contents(
        &mut self,
        previous: &Tree<M>,
        caret: Option<(Index, Rect)>,
        pace: Pace,
    ) {
        let scrollers = (0..self.tree.nodes.len())
            .filter(|index| self.tree.nodes[*index].style.layout.scroll.is_some());
        let scrollers: Vec<Index> = scrollers.collect();
        for index in &scrollers {
            let content = extent(&self.tree, *index);
            let place = self.tree.laid_out(*index);
            let port = Size::new(place.width, place.height);
            let node = &self.tree.nodes[*index];
            let id = node.id;
            let mut scroll = self.memory.take::<Scroll>(id).unwrap_or_default();
            let first_time = !scroll.known;
            scroll.measure(port, content, pace.now);
            if let Some(list) = &node.list {
                let motion = if first_time {
                    Motion::Instant
                } else {
                    pace.of(JUMP)
                };
                list::reveal_row(&mut scroll, &list.rows, motion, pace.now);
            }
            let reachable = scroll.limit != Point::default() && !self.has_focusable(*index);
            self.tree.nodes[*index].flags.focusable |= reachable;
            self.memory.insert(id, scroll);
        }
        self.apply_reveals(previous, pace);
        if let Some((leaf, caret)) = caret {
            self.reveal_caret(leaf, caret, pace);
        }
        for index in scrollers {
            let node = &mut self.tree.nodes[index];
            let Some(scroll) = self.memory.get::<Scroll>(node.id) else {
                continue;
            };
            node.scroll = scroll.position(pace.now);
            self.moving |= !scroll.position.is_settled(pace.now) || is_short(node, scroll);
        }
    }

    /// Whether Tab stops inside: the keyboard can then scroll by moving the focus.
    fn has_focusable(&self, index: Index) -> bool {
        let mut inside = Vec::new();
        self.tree.walk(index, |_| true, &mut inside);
        let mut inside = inside
            .into_iter()
            .skip(1)
            .map(|index| &self.tree.nodes[index]);
        inside.any(super::focus::can_tab)
    }

    /// The scroll containers around an element, from the inside out.
    pub(super) fn scrollers_around(&self, id: ElementId) -> Vec<ElementId> {
        let path = self.tree.path_of(id);
        let scrollers = path.filter(|node| node.style.layout.scroll.is_some());
        scrollers.map(|node| node.id).collect()
    }
}
