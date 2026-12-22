//! Favourites, pinned items, tabs of the day, and the horizon of spaces.

use crate::Element;
use crate::view::View;
use solstice_domain::ids::ItemId;
use solstice_ui::prelude::*;

/// What the pointer carries when rows are picked up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraggedItems(pub Vec<ItemId>);

pub(crate) fn view(view: &View<'_>) -> Element {
    let _ = view;
    column()
}
