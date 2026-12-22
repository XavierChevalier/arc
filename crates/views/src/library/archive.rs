//! The tabs that were closed.

use super::days::{by_day, list, time_of_day};
use super::entry::{self, Entry, row_of};
use super::parts::{self, SiteIcon};
use crate::Element;
use crate::view::View;
use solstice_application::features::library::LibraryCommand;
use solstice_application::internal_page::InternalPage;
use solstice_domain::ids::TabId;
use solstice_domain::time::Timestamp;
use solstice_domain::workspace::{ArchiveReason, ArchivedTab};
use solstice_ui::controls::{ButtonLook, button, icon_button};
use solstice_ui::prelude::*;

/// What a row needs once the view is gone.
struct Row {
    tab: TabId,
    page: Entry,
    space: String,
    /// The browser put the tab away by itself.
    expired: bool,
}

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let workspace = view.state.workspace_of(view.window);
    let query = &view.state.library.archive_query;
    let is_empty = workspace.archive().is_empty();
    if is_empty {
        let nothing = parts::empty_page(
            view,
            "archive",
            words.archive_is_empty(),
            words.archive_explained(),
        );
        return parts::page(view, words.library_archive(), Vec::new(), nothing);
    }
    let found: Vec<_> = workspace
        .search_archive(query)
        .map(|entry| (entry.archived_at, describe(view, entry)))
        .collect();
    let content = if found.is_empty() {
        let (title, advice) = (
            words.library_nothing_found(),
            words.library_try_fewer_words(),
        );
        parts::empty_page(view, "search", title, advice)
    } else {
        rows(view, found)
    };
    let search = |query| LibraryCommand::SearchArchive(query).into();
    let tools = vec![
        parts::search_field(view, words.search_archive(), query, search),
        button(view.tokens(), ButtonLook::Quiet, words.clear_archive())
            .key("clear-archive")
            .on_click(LibraryCommand::ClearArchive.into()),
    ];
    parts::page(view, words.library_archive(), tools, content)
}

fn describe(view: &View<'_>, entry: &ArchivedTab) -> Row {
    let space = view.state.workspace_of(view.window).space(entry.space);
    let tab = &entry.tab;
    Row {
        tab: tab.id,
        page: Entry {
            time: time_of_day(view, entry.archived_at),
            icon: SiteIcon::new(view, tab.favicon.as_deref(), &tab.url),
            title: tab.display_title().to_owned(),
            site: match InternalPage::parse(&tab.url) {
                Some(InternalPage::Board(_)) => view.words.library_boards().into(),
                Some(InternalPage::Note(_)) => view.words.library_notes().into(),
                _ => parts::site_name(&tab.url),
            },
            action: view.words.bring_tab_back(),
        },
        space: space.map_or_else(
            || view.words.space_gone().into_owned(),
            |space| space.name.clone(),
        ),
        expired: entry.reason == ArchiveReason::Expired,
    }
}

fn rows(view: &View<'_>, found: Vec<(Timestamp, Row)>) -> Element {
    let (tokens, words) = (*view.tokens(), view.words);
    let item = move |entry: &Row| {
        let restore = LibraryCommand::Restore(entry.tab);
        let bring_back = icon_button(&tokens, "restore", words.bring_tab_back())
            .key("restore")
            // The row does the same.
            .skip_tab(true)
            .on_click(restore.clone().into());
        let forget = icon_button(&tokens, "trash", words.forget_tab())
            .key("forget")
            .on_click(LibraryCommand::RemoveArchived(entry.tab).into());
        let expired = entry.expired.then(|| {
            icon("moon")
                .key("expired")
                .square(14.0)
                .color(tokens.colors.text_muted)
                .label(words.put_away_unused())
        });
        let space = parts::detail(&tokens, entry.space.clone())
            .key("space")
            .truncate()
            .max_width(140.0)
            .shrink(0.0);
        row_of(
            &tokens,
            &entry.page,
            |page| page.on_click(restore.into()),
            expired.into_iter().chain([space]).collect(),
            vec![bring_back, forget],
        )
        .key(("archived", entry.tab.0))
        .glide(motion::ROWS)
    };
    list(view, by_day(view, found), |_| entry::HEIGHT, item, row)
}
