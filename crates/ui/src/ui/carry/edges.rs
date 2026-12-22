use crate::geometry::Point;
use crate::ui::Ui;
use crate::ui::dresser::Pace;
use crate::ui::hover::hit;
use crate::ui::scroll::Scroll;

/// The pointer this close to an edge scrolls the content, in logical pixels.
const NEAR: f32 = 32.0;
/// Right at the edge, in pixels per millisecond.
const SPEED: f32 = 0.7;
/// After a pause between two frames, the content must not jump.
const LONGEST_STEP: f64 = 50.0;

impl<M: Clone + 'static> Ui<M> {
    /// Scrolls the list under the pointer when something is held near one of its ends.
    pub(super) fn scroll_near_edges(&mut self, pace: Pace) {
        let Some(carrying) = &mut self.carrying else {
            return;
        };
        let before = carrying.scrolled.replace(pace.now);
        let elapsed = before.map_or(0.0, |before| pace.now.since(before).min(LONGEST_STEP));
        let Some(position) = self.interaction.pointer else {
            return;
        };
        let Some(below) = hit(&self.tree, position) else {
            return;
        };
        let scrollers = self.scrollers_around(self.tree.nodes[below].id);
        for id in scrollers {
            let Some(node) = self.tree.find(id) else {
                continue;
            };
            let layout = &node.style.layout;
            let bounds = node.place.window_rect();
            let pull = Point::new(
                if layout.scrolls_x() {
                    pull(position.x, bounds.x, bounds.right())
                } else {
                    0.0
                },
                if layout.scrolls_y() {
                    pull(position.y, bounds.y, bounds.bottom())
                } else {
                    0.0
                },
            );
            let step = SPEED * elapsed as f32;
            let by = Point::new(pull.x * step, pull.y * step);
            let scroll = self.memory.get_mut::<Scroll>(id);
            if scroll.is_some_and(|scroll| scroll.drift(pull, by, pace.now)) {
                self.moving = true;
                return;
            }
        }
    }
}

/// How strongly a position pulls the content: from minus one at the start to one at the end.
fn pull(at: f32, start: f32, end: f32) -> f32 {
    // Short lists keep a calm middle.
    let near = NEAR.min((end - start) / 4.0).max(1.0);
    let before = ((start + near - at) / near).clamp(0.0, 1.0);
    let after = ((at - end + near) / near).clamp(0.0, 1.0);
    after - before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_edges_pull() {
        let at = |at| pull(at, 0.0, 200.0);
        assert!((at(0.0) + 1.0).abs() < f32::EPSILON);
        assert!((at(16.0) + 0.5).abs() < f32::EPSILON);
        assert!(at(100.0).abs() < f32::EPSILON);
        assert!((at(200.0) - 1.0).abs() < f32::EPSILON);
    }
}
