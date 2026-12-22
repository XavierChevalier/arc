//! Dropping an item in the sidebar: between two rows, into a folder, among the favourites.

use super::FavoritesGrid;
use super::metrics::{FOLDER_INDENT, INSERTION_LINE};
use crate::geometry::{Point, Rect};
use crate::ids::{FolderId, ItemId, ProfileId};
use crate::workspace::{Container, Destination, MAX_FAVORITES};

/// A row as it is shown, its rectangle starting at its own indentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarRow {
    pub rect: Rect,
    pub kind: RowKind,
}

/// `place` is where the item lives now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// The heading of a list, or the blank area that stands for an empty one.
    Label(Container),
    /// A tab or a split.
    Item { place: Destination },
    Folder {
        folder: FolderId,
        place: Destination,
        open: bool,
        /// Number of items directly inside.
        len: usize,
    },
}

/// The area of the favourites. While an item is dragged it should not be empty, even without any
/// favourite, or there is nowhere to drop the first one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FavoritesZone<'a> {
    pub profile: ProfileId,
    pub area: Rect,
    pub grid: FavoritesGrid,
    /// The items shown, in order.
    pub items: &'a [ItemId],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SidebarZones<'a> {
    pub favorites: Option<FavoritesZone<'a>>,
    /// Every row of the space from top to bottom, labels included.
    pub rows: &'a [SidebarRow],
}

/// How to show where the item will land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Indicator {
    /// Between two neighbours: a thin line.
    Line(Rect),
    /// Into something: its outline.
    Into(Rect),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarDrop {
    pub destination: Destination,
    pub indicator: Indicator,
}

/// Share of a folder, at its top and at its bottom, that means "next to it" and not "into it".
const FOLDER_EDGE: f32 = 0.25;
/// Rows may be far apart around a label: the line stays close to the row it belongs to.
const LINE_REACH: f32 = 4.0;

/// What dropping `dragged` at `pointer` would do, or `None` if it cannot go there.
///
/// Below the last item of a folder, the pointer chooses the level: under the item it stays in the
/// folder, further towards the edge it leaves it.
pub fn sidebar_drop(
    zones: &SidebarZones<'_>,
    dragged: ItemId,
    pointer: Point,
) -> Option<SidebarDrop> {
    if let Some(zone) = zones.favorites
        && zone.area.contains(pointer)
    {
        return drop_on_favorites(&zone, dragged, pointer);
    }
    let rows = Rows(zones.rows);
    let drop = rows.drop_at(pointer)?;
    rows.accepts(dragged, drop.destination).then_some(drop)
}

fn drop_on_favorites(
    zone: &FavoritesZone<'_>,
    dragged: ItemId,
    pointer: Point,
) -> Option<SidebarDrop> {
    let is_tab = matches!(dragged, ItemId::Tab(_));
    let has_room = zone.items.len() < MAX_FAVORITES || zone.items.contains(&dragged);
    if !is_tab || !has_room {
        return None;
    }
    let (index, line) = zone.grid.insertion(pointer);
    Some(SidebarDrop {
        destination: Destination::Favorites {
            profile: zone.profile,
            index,
        },
        indicator: if zone.items.is_empty() {
            Indicator::Into(zone.area)
        } else {
            Indicator::Line(line)
        },
    })
}

#[derive(Clone, Copy)]
struct Rows<'a>(&'a [SidebarRow]);

impl Rows<'_> {
    fn drop_at(self, pointer: Point) -> Option<SidebarDrop> {
        let index = self.nearest(pointer.y)?;
        let SidebarRow { rect, kind } = *self.0.get(index)?;
        let height = ((pointer.y - rect.y) / rect.height).clamp(0.0, 1.0);
        match kind {
            // The top of a label still belongs to the list above.
            RowKind::Label(_) if height < 0.5 && index > 0 => self.after(index - 1, pointer.x),
            RowKind::Item { place } if height < 0.5 => Some(self.before(index, place, rect.x)),
            RowKind::Label(_) | RowKind::Item { .. } => self.after(index, pointer.x),
            RowKind::Folder { place, .. } if height < FOLDER_EDGE => {
                Some(self.before(index, place, rect.x))
            }
            RowKind::Folder { .. } if height >= 1.0 - FOLDER_EDGE => self.after(index, pointer.x),
            RowKind::Folder { folder, len, .. } => Some(SidebarDrop {
                destination: Destination::Folder { folder, index: len },
                indicator: Indicator::Into(rect),
            }),
        }
    }

    /// The row at this height, or the closest one: gaps between rows are not dead.
    fn nearest(self, y: f32) -> Option<usize> {
        let distance = |rect: Rect| (rect.y - y).max(y - rect.bottom()).max(0.0);
        self.0
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| distance(a.rect).total_cmp(&distance(b.rect)))
            .map(|(index, _)| index)
    }

    fn before(self, index: usize, place: Destination, left: f32) -> SidebarDrop {
        SidebarDrop {
            destination: place,
            indicator: self.line(index.checked_sub(1), Some(index), left),
        }
    }

    fn after(self, index: usize, x: f32) -> Option<SidebarDrop> {
        let row = self.0.get(index)?;
        let (destination, left) = match row.kind {
            RowKind::Label(container) => (container.at(0)?, row.rect.x),
            RowKind::Folder {
                folder,
                open: true,
                len: 1..,
                ..
            } => (
                Destination::Folder { folder, index: 0 },
                row.rect.x + FOLDER_INDENT,
            ),
            RowKind::Item { place } | RowKind::Folder { place, .. } => {
                self.leaving_folders(place, row.rect.x, x)?
            }
        };
        Some(SidebarDrop {
            destination,
            indicator: self.line(Some(index), Some(index + 1), left),
        })
    }

    /// The position after `place`, or after the folders it closes when the pointer is to the left
    /// of their content. Returns it with the left end of its line.
    fn leaving_folders(
        self,
        mut place: Destination,
        mut left: f32,
        x: f32,
    ) -> Option<(Destination, f32)> {
        while x < left
            && let Destination::Folder { folder, index } = place
            && let Some((row, outer, len)) = self.folder(folder)
            && index + 1 == len
        {
            place = outer;
            left = row.x;
        }
        let after = place.container().at(place.index() + 1)?;
        Some((after, left))
    }

    fn folder(self, id: FolderId) -> Option<(Rect, Destination, usize)> {
        self.0.iter().find_map(|row| match row.kind {
            RowKind::Folder {
                folder, place, len, ..
            } if folder == id => Some((row.rect, place, len)),
            _ => None,
        })
    }

    /// A line half-way between two neighbours, so that "after this one" and "before the next one"
    /// look the same.
    fn line(self, above: Option<usize>, below: Option<usize>, left: f32) -> Indicator {
        let rect = |index: Option<usize>| index.and_then(|index| self.0.get(index)).map(|r| r.rect);
        let (above, below) = (rect(above), rect(below));
        let y = match (above, below) {
            (Some(above), Some(below)) => {
                above.bottom() + ((below.y - above.bottom()) / 2.0).clamp(0.0, LINE_REACH)
            }
            (Some(above), None) => above.bottom(),
            (None, Some(below)) => below.y,
            (None, None) => 0.0,
        };
        let right = above.or(below).map_or(left, |rect| rect.right());
        Indicator::Line(Rect::new(
            left,
            y - INSERTION_LINE / 2.0,
            (right - left).max(0.0),
            INSERTION_LINE,
        ))
    }

    /// Mirrors the rules of the workspace, except for the depth of folders, which cannot be seen
    /// from here.
    fn accepts(self, dragged: ItemId, destination: Destination) -> bool {
        let ItemId::Folder(dragged) = dragged else {
            return true;
        };
        let mut container = destination.container();
        // Bounded by the number of rows, in case they describe folders that hold each other.
        for _ in 0..=self.0.len() {
            match container {
                Container::Folder(folder) if folder == dragged => return false,
                Container::Folder(folder) => match self.folder(folder) {
                    Some((_, place, _)) => container = place.container(),
                    None => return true,
                },
                Container::Today(_) => return false,
                _ => return true,
            }
        }
        false
    }
}

#[cfg(test)]
mod tests;
