//! Archive, history, downloads, boards, notes and tweaks.

mod archive;
mod boards;
mod downloads;
mod history;
mod notes;
mod tweaks;

use crate::Element;
use crate::view::View;
use solstice_application::internal_page::LibrarySection;

pub(crate) fn view(view: &View<'_>, section: LibrarySection) -> Element {
    match section {
        LibrarySection::Archive => archive::view(view),
        LibrarySection::History => history::view(view),
        LibrarySection::Downloads => downloads::view(view),
        LibrarySection::Boards => boards::view(view),
        LibrarySection::Notes => notes::view(view),
        LibrarySection::Tweaks => tweaks::view(view),
    }
}
