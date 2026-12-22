//! The spaces that the line has room for, when there are too many. They slide along with the strip,
//! to stay around the one on screen.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sight {
    /// The rank of the space in the first slot. 1.5 is half-way between two.
    pub first: f32,
    pub slots: usize,
    count: usize,
}

impl Sight {
    /// `room` is the number of slots on the line.
    pub(super) fn new(count: usize, position: f32, room: usize) -> Self {
        let room = room.max(2);
        if count <= room {
            return Self {
                first: 0.0,
                slots: count,
                count,
            };
        }
        // One place is taken by the button that shows them all.
        let slots = room - 1;
        let first = position - (slots / 2) as f32;
        Self {
            first: first.clamp(0.0, (count - slots) as f32),
            slots,
            count,
        }
    }

    /// In which slot a space is, as a number that goes on beyond both ends.
    pub(super) fn slot_of(self, index: usize) -> f32 {
        index as f32 - self.first
    }

    /// From nothing beyond the ends to one in a whole slot.
    pub(super) fn share(self, index: usize) -> f32 {
        let slot = self.slot_of(index);
        (1.0 + slot).min(self.slots as f32 - slot).clamp(0.0, 1.0)
    }

    /// The spaces in sight, and one more on each side: it comes from there, or goes there.
    pub(super) fn around(self) -> Range<usize> {
        let start = (self.first.floor() as usize).saturating_sub(1);
        let end = (self.first + self.slots as f32).ceil() as usize + 1;
        start..end.min(self.count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(sight: Sight) -> Vec<usize> {
        let around = sight.around();
        around.filter(|index| sight.share(*index) >= 1.0).collect()
    }

    #[test]
    fn everything_is_in_sight_when_there_is_room() {
        assert_eq!(whole(Sight::new(4, 2.0, 8)), [0, 1, 2, 3]);
    }

    #[test]
    fn the_space_on_screen_is_in_the_middle_except_near_the_ends() {
        assert_eq!(whole(Sight::new(12, 0.0, 6)), [0, 1, 2, 3, 4]);
        assert_eq!(whole(Sight::new(12, 6.0, 6)), [4, 5, 6, 7, 8]);
        assert_eq!(whole(Sight::new(12, 11.0, 6)), [7, 8, 9, 10, 11]);
    }

    #[test]
    fn between_two_spaces_one_comes_as_much_as_another_leaves() {
        let sight = Sight::new(12, 5.25, 6);
        assert!((sight.share(3) - 0.75).abs() < 1e-6);
        assert!((sight.share(8) - 0.25).abs() < 1e-6);
        assert_eq!(whole(sight), [4, 5, 6, 7]);
    }
}
