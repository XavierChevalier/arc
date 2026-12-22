//! Packing of small rectangles in rows, with eviction row by row.
//!
//! Glyphs of a line share a height, so rows waste little. Freeing whole rows keeps the free space
//! usable without ever moving a glyph.

/// Names a row for as long as its content lives. A recycled row gets a new name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ShelfId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub shelf: ShelfId,
    pub x: u32,
    pub y: u32,
}

#[derive(Debug)]
struct Shelf {
    id: ShelfId,
    y: u32,
    height: u32,
    /// Where the next rectangle goes.
    next_x: u32,
    last_used: u64,
}

/// Rows are this many pixels high, or a multiple, so that close heights share a row.
const HEIGHT_STEP: u32 = 4;

#[derive(Debug)]
pub(crate) struct Shelves {
    size: [u32; 2],
    /// Sorted by position, without gaps.
    rows: Vec<Shelf>,
    next_id: u32,
}

impl Shelves {
    pub(crate) fn new(size: [u32; 2]) -> Self {
        Self {
            size,
            rows: Vec::new(),
            next_id: 0,
        }
    }

    pub(crate) fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Existing rectangles keep their place.
    pub(crate) fn grow(&mut self, size: [u32; 2]) {
        self.size = [self.size[0].max(size[0]), self.size[1].max(size[1])];
    }

    /// Marks a row as used at time `now`.
    pub(crate) fn touch(&mut self, id: ShelfId, now: u64) {
        if let Some(row) = self.rows.iter_mut().find(|row| row.id == id) {
            row.last_used = now;
        }
    }

    pub(crate) fn allocate(&mut self, [width, height]: [u32; 2], now: u64) -> Option<Slot> {
        if width > self.size[0] {
            return None;
        }
        let height = height.max(1).next_multiple_of(HEIGHT_STEP);
        let index = self
            .best_open_row(width, height)
            .or_else(|| self.recycle_row(height))
            .or_else(|| self.append_row(height))?;
        let row = &mut self.rows[index];
        let slot = Slot {
            shelf: row.id,
            x: row.next_x,
            y: row.y,
        };
        row.next_x += width;
        row.last_used = now;
        Some(slot)
    }

    /// Frees the rows not used since `before` and returns their names.
    pub(crate) fn evict(&mut self, before: u64) -> Vec<ShelfId> {
        let mut freed = Vec::new();
        for row in &mut self.rows {
            if row.next_x > 0 && row.last_used < before {
                freed.push(row.id);
                row.next_x = 0;
                row.id = ShelfId(self.next_id);
                self.next_id += 1;
            }
        }
        if !freed.is_empty() {
            self.merge_empty_rows();
        }
        freed
    }

    fn best_open_row(&self, width: u32, height: u32) -> Option<usize> {
        // A row much higher than the rectangle would be wasted on it.
        let highest = height + height / 4 + HEIGHT_STEP;
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.next_x > 0 && row.next_x + width <= self.size[0])
            .filter(|(_, row)| (height..=highest).contains(&row.height))
            .min_by_key(|(_, row)| row.height)
            .map(|(index, _)| index)
    }

    /// Takes the tightest empty row and leaves what is not needed as another empty row.
    fn recycle_row(&mut self, height: u32) -> Option<usize> {
        let (index, _) = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.next_x == 0 && row.height >= height)
            .min_by_key(|(_, row)| row.height)?;
        let (y, spare) = (self.rows[index].y, self.rows[index].height - height);
        if spare > 0 {
            self.rows[index].height = height;
            let rest = self.row(y + height, spare);
            self.rows.insert(index + 1, rest);
        }
        Some(index)
    }

    fn append_row(&mut self, height: u32) -> Option<usize> {
        let y = self.rows.last().map_or(0, |row| row.y + row.height);
        if y + height > self.size[1] {
            return None;
        }
        let row = self.row(y, height);
        self.rows.push(row);
        Some(self.rows.len() - 1)
    }

    fn row(&mut self, y: u32, height: u32) -> Shelf {
        let id = ShelfId(self.next_id);
        self.next_id += 1;
        Shelf {
            id,
            y,
            height,
            next_x: 0,
            last_used: 0,
        }
    }

    fn merge_empty_rows(&mut self) {
        self.rows.dedup_by(|row, previous| {
            let both_empty = row.next_x == 0 && previous.next_x == 0;
            if both_empty {
                previous.height += row.height;
            }
            both_empty
        });
        if self.rows.last().is_some_and(|row| row.next_x == 0) {
            self.rows.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    type Placed = (Slot, [u32; 2]);

    fn overlap((a, a_size): &Placed, (b, b_size): &Placed) -> bool {
        a.x < b.x + b_size[0]
            && b.x < a.x + a_size[0]
            && a.y < b.y + b_size[1]
            && b.y < a.y + a_size[1]
    }

    #[test]
    fn rectangles_of_close_heights_share_a_row() {
        let mut shelves = Shelves::new([64, 64]);
        let first = shelves.allocate([10, 14], 0).unwrap();
        let second = shelves.allocate([10, 13], 0).unwrap();
        assert_eq!((second.shelf, second.x), (first.shelf, 10));
    }

    #[test]
    fn a_full_atlas_refuses_until_it_grows() {
        let mut shelves = Shelves::new([16, 16]);
        assert!(shelves.allocate([16, 16], 0).is_some());
        assert_eq!(shelves.allocate([16, 16], 0), None);
        shelves.grow([16, 32]);
        assert_eq!(shelves.allocate([16, 16], 0).map(|slot| slot.y), Some(16));
    }

    #[test]
    fn eviction_spares_the_rows_in_use() {
        let mut shelves = Shelves::new([16, 32]);
        let old = shelves.allocate([16, 16], 1).unwrap();
        let live = shelves.allocate([16, 16], 1).unwrap();
        shelves.touch(live.shelf, 5);
        assert_eq!(shelves.evict(5), [old.shelf]);
        assert_eq!(
            shelves.allocate([16, 16], 5).map(|slot| slot.y),
            Some(old.y)
        );
    }

    #[test]
    fn freed_neighbours_make_room_for_something_higher() {
        let mut shelves = Shelves::new([16, 32]);
        for _ in 0..4 {
            shelves.allocate([16, 8], 1).unwrap();
        }
        shelves.evict(2);
        assert!(shelves.allocate([16, 32], 2).is_some());
    }

    #[test]
    fn a_recycled_row_changes_name() {
        let mut shelves = Shelves::new([16, 16]);
        let before = shelves.allocate([16, 16], 1).unwrap();
        shelves.evict(2);
        let after = shelves.allocate([16, 16], 2).unwrap();
        assert_ne!(before.shelf, after.shelf);
    }

    proptest! {
        #[test]
        fn live_rectangles_never_overlap_and_stay_inside(
            requests in prop::collection::vec((1_u32..40, 1_u32..40, any::<bool>()), 1..120),
        ) {
            let mut shelves = Shelves::new([96, 96]);
            let mut live: Vec<Placed> = Vec::new();
            for (now, (width, height, evicts)) in (1_u64..).zip(requests) {
                if evicts {
                    let freed = shelves.evict(now.saturating_sub(5));
                    live.retain(|(slot, _)| !freed.contains(&slot.shelf));
                }
                if let Some(slot) = shelves.allocate([width, height], now) {
                    let placed = (slot, [width, height]);
                    prop_assert!(slot.x + width <= 96 && slot.y + height <= 96);
                    prop_assert!(!live.iter().any(|other| overlap(other, &placed)));
                    live.push(placed);
                }
            }
        }
    }
}
