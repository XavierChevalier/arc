//! The names rows give to pages.

use super::workspace_of;
use crate::core::Context;
use crate::features::{boards, notes};
use crate::internal_page::InternalPage;
use crate::ports::vocabulary::Text;
use crate::state::State;
use solstice_domain::ids::TabId;
use solstice_domain::settings::Settings;
use solstice_domain::titles::tidy_title;
use solstice_domain::workspace::Workspace;

/// The title of a page as a row shows it. Empty as long as the page has none.
pub(crate) fn row_title(settings: &Settings, title: &str, url: &str) -> String {
    if title.trim().is_empty() {
        String::new()
    } else if settings.tidy_tab_titles {
        tidy_title(title, url)
    } else {
        title.to_owned()
    }
}

/// Gives a tab the title of its live page.
pub(crate) fn tell(state: &mut State, tab: TabId) {
    let Some(live) = state.pages.get(&tab) else {
        return;
    };
    let title = row_title(&state.settings, &live.title, &live.page.url);
    set(state, tab, title);
}

/// The user changed their mind about long titles.
pub(crate) fn tell_all(state: &mut State) {
    // The others keep the title they had until their page tells one.
    let titled = state
        .pages
        .iter()
        .filter(|(_, live)| !live.title.is_empty());
    let tabs: Vec<_> = titled.map(|(tab, _)| *tab).collect();
    for tab in tabs {
        tell(state, tab);
    }
}

/// Tabs that show a page of the browser follow the name of what they show, and the language.
pub(crate) fn name_internal_pages(ctx: &mut Context<'_>) {
    let workspaces = [Some(&*ctx.state.workspace), ctx.state.private.as_ref()];
    let shown: Vec<_> = workspaces
        .into_iter()
        .flatten()
        .flat_map(Workspace::tabs)
        .filter_map(|tab| Some((tab.id, InternalPage::parse(&tab.url)?)))
        .collect();
    for (tab, page) in shown {
        let title = match page {
            InternalPage::Welcome => Some(ctx.text(&Text::WelcomePage)),
            InternalPage::Settings(_) => Some(ctx.text(&Text::SettingsPage)),
            InternalPage::Library(_) => Some(ctx.text(&Text::LibraryPage)),
            InternalPage::Board(board) => {
                let exists = ctx.state.boards.get(board).is_some();
                exists.then(|| boards::shown_name(ctx, board))
            }
            InternalPage::Note(note) => {
                let note = ctx.state.notes.get(note);
                note.map(|note| notes::shown_title(ctx, note))
            }
        };
        if let Some(title) = title {
            set(ctx.state, tab, title);
        }
    }
}

fn set(state: &mut State, tab: TabId, title: String) {
    let is_new = state
        .workspace_with(tab)
        .and_then(|workspace| workspace.tab(tab))
        .is_some_and(|known| known.title != title);
    if is_new && let Some(workspace) = workspace_of(state, tab) {
        // The tab was just found.
        let _ = workspace.set_title(tab, title);
    }
}
