//! The canvas of a board and its tools.

use crate::Element;
use crate::view::View;
use solstice_domain::ids::BoardId;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>, board: BoardId) -> Element {
    let _ = (view, board);
    column()
}
