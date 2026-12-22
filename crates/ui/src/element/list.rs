//! Long lists: only the rows that can be seen are built.

use super::{Content, Element};
use crate::style::LayoutStyle;
use std::fmt;
use std::ops::Range;
use std::rc::Rc;

/// The heights of the rows of a [`virtual_list`], known without building them.
#[derive(Clone, Debug)]
pub struct Rows {
    heights: Heights,
    pub(crate) sticky: Rc<[usize]>,
    pub(crate) revealed: Option<usize>,
}

#[derive(Clone, Debug)]
enum Heights {
    Uniform {
        count: usize,
        height: f32,
    },
    /// Where each row starts, then where the last one ends.
    Known(Rc<[f32]>),
}

impl Rows {
    pub fn uniform(count: usize, height: f32) -> Self {
        Self::new(Heights::Uniform {
            count,
            height: height.max(1.0),
        })
    }

    /// Rows of different heights. Keep the result between two frames if there are many.
    pub fn known(heights: impl IntoIterator<Item = f32>) -> Self {
        let mut end = 0.0;
        let ends = heights.into_iter().map(|height| {
            end += height.max(0.0);
            end
        });
        let edges: Vec<f32> = std::iter::once(0.0)
            .chain(ends.collect::<Vec<_>>())
            .collect();
        Self::new(Heights::Known(edges.into()))
    }

    fn new(heights: Heights) -> Self {
        Self {
            heights,
            sticky: Rc::new([]),
            revealed: None,
        }
    }

    /// Rows that stay at the top while what follows them scrolls, until the next one. In order.
    #[must_use]
    pub fn sticky(self, rows: impl IntoIterator<Item = usize>) -> Self {
        Self {
            sticky: rows.into_iter().collect(),
            ..self
        }
    }

    /// Scrolls to this row each time it changes: the selected one, moved with the arrows.
    #[must_use]
    pub fn reveal(self, row: Option<usize>) -> Self {
        Self {
            revealed: row,
            ..self
        }
    }

    pub fn len(&self) -> usize {
        match &self.heights {
            Heights::Uniform { count, .. } => *count,
            Heights::Known(edges) => edges.len() - 1,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn total(&self) -> f32 {
        self.top(self.len())
    }

    /// Where a row starts, or where the last one ends.
    pub(crate) fn top(&self, row: usize) -> f32 {
        match &self.heights {
            Heights::Uniform { count, height } => row.min(*count) as f32 * height,
            Heights::Known(edges) => edges[row.min(edges.len() - 1)],
        }
    }

    /// The top and the bottom of a row.
    pub(crate) fn span(&self, row: usize) -> Range<f32> {
        self.top(row)..self.top(row + 1)
    }

    /// The row at this height, or the closest one.
    fn at(&self, y: f32) -> usize {
        let last = self.len().saturating_sub(1);
        let row = match &self.heights {
            Heights::Uniform { height, .. } => (y / height).max(0.0) as usize,
            Heights::Known(edges) => edges.partition_point(|edge| *edge <= y).saturating_sub(1),
        };
        row.min(last)
    }

    /// The rows to build to fill `seen`, and a few more so that Tab finds the next one.
    pub(crate) fn within(&self, seen: &Range<f32>) -> Range<usize> {
        const SPARE: usize = 2;
        if self.is_empty() {
            return 0..0;
        }
        let first = self.at(seen.start).saturating_sub(SPARE);
        let last = self.at(seen.end) + 1 + SPARE;
        first..last.min(self.len())
    }

    /// The sticky row in charge of what is at the top.
    pub(crate) fn header_above(&self, row: usize) -> Option<usize> {
        let mut above = self.sticky.iter().rev();
        above.find(|header| **header <= row).copied()
    }
}

pub(crate) struct List<M> {
    pub rows: Rows,
    pub build: Box<dyn Fn(usize) -> Element<M>>,
    /// The rows in the tree.
    pub built: Range<usize>,
}

impl<M> fmt::Debug for List<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("List")
            .field("rows", &self.rows)
            .finish_non_exhaustive()
    }
}

/// A list that scrolls and may hold thousands of rows: `row` is called for those on screen only.
///
/// Give a key to the rows if they can be inserted, removed or moved. Rows come and go as the list
/// scrolls, so their entrances and exits are not played; [`Element::glide`] works.
pub fn virtual_list<M>(rows: Rows, row: impl Fn(usize) -> Element<M> + 'static) -> Element<M> {
    let mut element = Element::new(Content::None).scroll_y();
    element.list = Some(Box::new(List {
        rows,
        build: Box::new(row),
        built: 0..0,
    }));
    element
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn the_rows_built_cover_what_is_seen(
            heights in prop::collection::vec(1.0_f32..80.0, 1..60),
            from in 0.0_f32..3000.0, length in 1.0_f32..500.0,
        ) {
            let rows = Rows::known(heights);
            let from = from.min(rows.total());
            let seen = from..(from + length).min(rows.total());
            let built = rows.within(&seen);
            prop_assert!(rows.top(built.start) <= seen.start);
            prop_assert!(rows.top(built.end) >= seen.end);
        }

        #[test]
        fn uniform_rows_are_known_rows_of_the_same_height(
            count in 1_usize..50, y in -20.0_f32..2000.0,
        ) {
            let uniform = Rows::uniform(count, 32.0);
            let known = Rows::known(vec![32.0; count]);
            prop_assert_eq!(uniform.at(y), known.at(y));
            prop_assert!((uniform.total() - known.total()).abs() < 0.01);
        }
    }

    #[test]
    fn the_header_in_charge_is_the_last_one_above() {
        let rows = Rows::uniform(100, 10.0).sticky([0, 20, 50]);
        assert_eq!(rows.header_above(19), Some(0));
        assert_eq!(rows.header_above(20), Some(20));
        assert_eq!(Rows::uniform(5, 10.0).header_above(3), None);
    }
}
