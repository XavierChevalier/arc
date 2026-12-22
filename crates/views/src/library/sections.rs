//! What the library holds, as listed beside the section on screen.

use super::side::{Section, Side};
use crate::view::View;
use solstice_application::features::library::LibraryCommand;
use solstice_application::internal_page::LibrarySection;
use solstice_domain::library::DownloadStatus;
use std::borrow::Cow;

const fn picto(section: LibrarySection) -> &'static str {
    match section {
        LibrarySection::Archive => "archive",
        LibrarySection::History => "history",
        LibrarySection::Downloads => "download",
        LibrarySection::Boards => "board",
        LibrarySection::Notes => "note",
        LibrarySection::Tweaks => "brush",
    }
}

fn name(view: &View<'_>, section: LibrarySection) -> Cow<'static, str> {
    let words = view.words;
    match section {
        LibrarySection::Archive => words.library_archive(),
        LibrarySection::History => words.library_history(),
        LibrarySection::Downloads => words.library_downloads(),
        LibrarySection::Boards => words.library_boards(),
        LibrarySection::Notes => words.library_notes(),
        LibrarySection::Tweaks => words.library_tweaks(),
    }
}

/// The downloads under way are counted: they go on while the user is elsewhere.
fn count(view: &View<'_>, section: LibrarySection) -> Option<(usize, Cow<'static, str>)> {
    if section != LibrarySection::Downloads {
        return None;
    }
    let downloads = view.state.downloads.iter();
    let running = downloads
        .filter(|download| download.status == DownloadStatus::InProgress)
        .count();
    (running > 0).then(|| (running, view.words.downloads_running(running)))
}

pub(super) fn side(view: &View<'_>, current: LibrarySection, is_narrow: bool) -> Side {
    let sections = LibrarySection::ALL.map(|section| Section {
        name: name(view, section),
        picto: picto(section),
        open: LibraryCommand::Open(section).into(),
        count: count(view, section),
    });
    Side {
        title: view.words.library_page(),
        label: view.words.library_sections(),
        sections: sections.into(),
        current: current as usize,
        is_narrow,
    }
}
