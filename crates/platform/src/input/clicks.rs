//! Counting clicks: double, triple.

use solstice_ui::geometry::Point;
use solstice_ui::input::PointerButton;
use std::time::{Duration, Instant};

const LONGEST_WAIT: Duration = Duration::from_millis(500);
/// A hand moves a little between two clicks. In logical pixels.
const LARGEST_MOVE: f32 = 5.0;
/// Selects a paragraph; more clicks start again from one.
const MOST_CLICKS: u8 = 3;

/// Tells how many times the same button was pressed at the same place in quick succession, as
/// pages expect it.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClickCounter {
    last: Option<Click>,
}

#[derive(Clone, Copy, Debug)]
struct Click {
    button: PointerButton,
    position: Point,
    at: Instant,
    count: u8,
}

impl ClickCounter {
    /// The rank of this press, 1 for a single click. The release has the rank of its press, given
    /// by [`Self::count`].
    pub fn press(&mut self, button: PointerButton, position: Point, at: Instant) -> u8 {
        let previous = self.last.filter(|last| {
            last.button == button
                && last.position.distance(position) <= LARGEST_MOVE
                && at.saturating_duration_since(last.at) <= LONGEST_WAIT
        });
        let count = previous.map_or(1, |last| last.count % MOST_CLICKS + 1);
        self.last = Some(Click {
            button,
            position,
            at,
            count,
        });
        count
    }

    /// The rank of the last press.
    pub fn count(&self) -> u8 {
        self.last.map_or(1, |last| last.count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: Point = Point::new(10.0, 10.0);

    fn ranks(presses: &[(PointerButton, Point, u64)]) -> Vec<u8> {
        let start = Instant::now();
        let mut clicks = ClickCounter::default();
        presses
            .iter()
            .map(|(button, position, millis)| {
                clicks.press(*button, *position, start + Duration::from_millis(*millis))
            })
            .collect()
    }

    #[test]
    fn quick_clicks_add_up_to_three_then_start_again() {
        let presses = [0, 100, 200, 300].map(|at| (PointerButton::Primary, PLACE, at));
        assert_eq!(ranks(&presses), [1, 2, 3, 1]);
    }

    #[test]
    fn a_pause_a_move_or_another_button_starts_again() {
        let primary = PointerButton::Primary;
        assert_eq!(ranks(&[(primary, PLACE, 0), (primary, PLACE, 501)]), [1, 1]);
        let far = Point::new(30.0, 10.0);
        assert_eq!(ranks(&[(primary, PLACE, 0), (primary, far, 10)]), [1, 1]);
        let other = PointerButton::Secondary;
        assert_eq!(ranks(&[(primary, PLACE, 0), (other, PLACE, 10)]), [1, 1]);
    }
}
