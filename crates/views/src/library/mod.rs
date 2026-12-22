//! Archive, history, downloads, boards, notes and tweaks.
//!
//! The sections are listed at the side. Each one fills the rest with [`parts::page`].

mod archive;
mod boards;
pub(crate) mod cards;
mod days;
mod downloads;
mod entry;
mod history;
mod kind;
mod notes;
pub(crate) mod parts;
mod sections;
pub(crate) mod side;
mod tweaks;

use crate::Element;
use crate::view::View;
use solstice_application::internal_page::{InternalPage, LibrarySection};

/// Under this width, the names of the sections leave their place to the lists.
const ROOM_FOR_NAMES: f32 = 640.0;

pub(crate) fn view(view: &View<'_>, section: LibrarySection) -> Element {
    let content = match section {
        LibrarySection::Archive => archive::view(view),
        LibrarySection::History => history::view(view),
        LibrarySection::Downloads => downloads::view(view),
        LibrarySection::Boards => boards::view(view),
        LibrarySection::Notes => notes::view(view),
        LibrarySection::Tweaks => tweaks::view(view),
    };
    let width = parts::pane_width(view, InternalPage::Library(section));
    let side = sections::side(view, section, width < ROOM_FOR_NAMES);
    side::page(view, side, content)
}
