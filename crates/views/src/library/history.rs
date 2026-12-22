//! The pages that were visited.

use super::days::{by_day, list, time_of_day};
use super::entry::{self, Entry, row_of};
use super::parts::{self, SiteIcon, disposition};
use crate::Element;
use crate::view::View;
use crate::words::Words;
use solstice_application::features::library::{Clearing, HistoryCommand};
use solstice_application::features::tabs::TabCommand;
use solstice_domain::library::{HistoryEntry, TimeRange};
use solstice_domain::page::Disposition;
use solstice_ui::controls::{
    ButtonLook, MenuItem, Tokens, button, icon_button, menu, progress_ring, with_icon,
};
use solstice_ui::prelude::*;

/// What a row needs once the view is gone.
struct Row {
    id: i64,
    url: String,
    /// `None` for an address without a site, such as a file.
    host: Option<String>,
    page: Entry,
}

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let history = &view.state.library.history;
    let searches = !history.query.is_empty();
    let content = if !history.entries.is_empty() {
        rows(view)
    } else if history.loading {
        waiting(view.tokens(), words).fill_space()
    } else if searches {
        let (title, advice) = (
            words.library_nothing_found(),
            words.library_try_fewer_words(),
        );
        parts::empty_page(view, "search", title, advice)
    } else {
        parts::empty_page(
            view,
            "history",
            words.history_is_empty(),
            words.history_explained(),
        )
    };
    let mut tools = Vec::new();
    if searches || history.loading || !history.entries.is_empty() {
        let search = |query| HistoryCommand::Search(query).into();
        let field = parts::search_field(view, words.search_history(), &history.query, search);
        tools = vec![field, clearing(view)];
    }
    parts::page(view, words.library_history(), tools, content)
}

/// What to forget: a menu, then the core asks for confirmation.
fn clearing(view: &View<'_>) -> Element {
    let (tokens, words) = (*view.tokens(), view.words);
    let history = |range| {
        let clearing = Clearing {
            range,
            history: true,
            site_data: false,
            cache: false,
        };
        HistoryCommand::Clear(clearing).into()
    };
    let everything = Clearing {
        range: TimeRange::All,
        history: true,
        site_data: true,
        cache: true,
    };
    let look = button(&tokens, ButtonLook::Quiet, words.clear_history_button());
    with_icon(&tokens, look, "trash")
        .key("clear-history")
        .popup(move || {
            let items = [
                MenuItem::heading(words.clear_history_of()),
                MenuItem::new(words.last_hour(), history(TimeRange::LastHour)),
                MenuItem::new(words.last_day(), history(TimeRange::LastDay)),
                MenuItem::new(words.last_week(), history(TimeRange::LastWeek)),
                MenuItem::new(words.last_month(), history(TimeRange::LastMonth)),
                MenuItem::new(words.all_time(), history(TimeRange::All)),
                MenuItem::separator(),
                MenuItem::new(
                    words.clear_everything(),
                    HistoryCommand::Clear(everything).into(),
                )
                .danger(),
            ];
            menu(&tokens, items)
        })
}

fn describe(view: &View<'_>, entry: &HistoryEntry) -> Row {
    let site = parts::site_name(&entry.url);
    let title = entry.title.trim();
    Row {
        id: entry.id,
        url: entry.url.clone(),
        host: solstice_domain::web_address::host_of(&entry.url),
        page: Entry {
            time: time_of_day(view, entry.visited_at),
            icon: SiteIcon::new(view, entry.favicon.as_deref(), &entry.url),
            title: if title.is_empty() {
                solstice_domain::web_address::brief_address(&entry.url).into_owned()
            } else {
                title.to_owned()
            },
            site,
            action: entry.url.clone().into(),
        },
    }
}

fn rows(view: &View<'_>) -> Element {
    let (tokens, words) = (*view.tokens(), view.words);
    let platform = view.state.environment.platform;
    let history = &view.state.library.history;
    let described = history
        .entries
        .iter()
        .map(|entry| (entry.visited_at, describe(view, entry)));
    let item = move |entry: &Row| {
        let url = entry.url.clone();
        let open = move |click: Click| {
            let open = TabCommand::Open {
                url: url.clone(),
                disposition: disposition(platform, click.modifiers),
            };
            open.into()
        };
        let forget = icon_button(&tokens, "close", words.forget_page())
            .key("forget")
            .on_click(HistoryCommand::Delete(entry.id).into());
        let more = more_about(&tokens, words, entry);
        let open = |page: Element| page.on_click_with(open);
        row_of(&tokens, &entry.page, open, Vec::new(), vec![more, forget])
            .key(("visit", entry.id.unsigned_abs()))
            .glide(motion::ROWS)
    };
    let (has_more, count) = (history.has_more(), history.entries.len());
    let end = move || {
        if !has_more {
            return row();
        }
        // The end of a list is built when it is about to be seen: time to ask for the rest. Each
        // part of the history has its own end.
        waiting(&tokens, words)
            .key(("more", count as u64))
            .expires_after(0.0, HistoryCommand::LoadMore.into())
    };
    list(view, by_day(view, described), |_| entry::HEIGHT, item, end)
}

fn more_about(tokens: &Tokens, words: Words, entry: &Row) -> Element {
    let tokens = *tokens;
    let (url, host) = (entry.url.clone(), entry.host.clone());
    icon_button(&tokens, "dots", words.more_about(&entry.page.title))
        .key("more")
        .popup(move || {
            let behind = TabCommand::Open {
                url: url.clone(),
                disposition: Disposition::BackgroundTab,
            };
            let mut items =
                vec![MenuItem::new(words.open_entry_behind(), behind.into()).icon("external")];
            if let Some(host) = &host {
                let site = solstice_domain::web_address::display_host(host);
                let search = HistoryCommand::Search(host.clone());
                let forget = HistoryCommand::DeleteHost(host.clone());
                items.extend([
                    MenuItem::new(words.all_from(&site), search.into()).icon("search"),
                    MenuItem::separator(),
                    MenuItem::new(words.forget_site(&site), forget.into())
                        .icon("trash")
                        .danger(),
                ]);
            }
            menu(&tokens, items)
        })
}

fn waiting(tokens: &Tokens, words: Words) -> Element {
    column()
        .centered()
        .child(progress_ring(tokens, words.loading_history(), None))
}
