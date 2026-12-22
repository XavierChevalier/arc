//! When a hidden sidebar comes out by itself.

use crate::geometry::{Point, Rect, Size};
use crate::settings::SidebarSide;

/// Decides from the pointer whether a hidden sidebar is shown over the card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarPeek {
    pub window: Size,
    pub side: SidebarSide,
    /// Where the sidebar rests once shown.
    pub resting: Rect,
}

/// Thickness of the strip that calls the sidebar.
const REVEAL: f32 = 6.0;
/// How far the pointer may stray before the sidebar goes away.
const SLACK: f32 = 24.0;

impl SidebarPeek {
    /// The strip along the edge of the window that reveals the sidebar.
    pub fn reveal_zone(&self) -> Rect {
        let width = REVEAL.min(self.window.width);
        let x = match self.side {
            SidebarSide::Left => 0.0,
            SidebarSide::Right => self.window.width - width,
        };
        Rect::new(x, 0.0, width, self.window.height)
    }

    /// The area in which a sidebar already shown stays. Larger than what reveals it: a sidebar
    /// that vanishes at the first slip is tiring.
    pub fn stay_zone(&self) -> Rect {
        self.resting.inset(-SLACK).union(&self.reveal_zone())
    }

    /// `pointer` is `None` when it is outside of the window.
    pub fn shown(&self, already_shown: bool, pointer: Option<Point>) -> bool {
        let zone = if already_shown {
            self.stay_zone()
        } else {
            self.reveal_zone()
        };
        pointer.is_some_and(|pointer| zone.contains(pointer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peek(side: SidebarSide) -> SidebarPeek {
        let x = match side {
            SidebarSide::Left => 8.0,
            SidebarSide::Right => 752.0,
        };
        SidebarPeek {
            window: Size::new(1000.0, 600.0),
            side,
            resting: Rect::new(x, 8.0, 240.0, 584.0),
        }
    }

    #[test]
    fn touching_the_edge_of_its_side_calls_the_sidebar() {
        let (left, right) = (Point::new(1.0, 300.0), Point::new(999.0, 300.0));
        assert!(peek(SidebarSide::Left).shown(false, Some(left)));
        assert!(!peek(SidebarSide::Left).shown(false, Some(right)));
        assert!(peek(SidebarSide::Right).shown(false, Some(right)));
    }

    #[test]
    fn the_sidebar_stays_while_the_pointer_is_over_it_or_just_beside() {
        let peek = peek(SidebarSide::Left);
        let beside = Some(Point::new(260.0, 300.0));
        assert!(!peek.shown(false, beside));
        assert!(peek.shown(true, beside));
        assert!(peek.shown(true, Some(Point::new(0.0, 0.0))));
    }

    #[test]
    fn the_sidebar_leaves_with_the_pointer() {
        let peek = peek(SidebarSide::Left);
        assert!(!peek.shown(true, Some(Point::new(500.0, 300.0))));
        assert!(!peek.shown(true, None));
    }
}
