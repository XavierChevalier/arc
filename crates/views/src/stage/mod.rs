//! The card: toolbar, panes, pages of the web and of the browser.

use crate::view::View;
use crate::{Element, boards, library, notes, prompts, settings, tweaks, welcome};
use solstice_application::internal_page::InternalPage;
use solstice_domain::ids::TabId;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>) -> Element {
    let tabs = view.state.active_panes(view.window);
    let panes = view.layout.panes.iter().filter_map(|pane| {
        let tab = *tabs.get(pane.index)?;
        let rect = pane.rect;
        Some(
            pane_content(view, tab)
                .absolute()
                .left(rect.x)
                .top(rect.y)
                .size(rect.width, rect.height)
                .radius(view.layout.card_radius)
                .clip(),
        )
    });
    column()
        .key("stage")
        .absolute()
        .inset(0.0)
        .children(panes)
        .when_some(view.state.tweak_editor(view.window), |stage, editor| {
            stage.child(tweaks::view(view, editor))
        })
}

fn pane_content(view: &View<'_>, tab: TabId) -> Element {
    let content = match view.state.internal_page(tab) {
        Some(page) => internal_page(view, page),
        None => page_surface(tab.0).key((crate::SURFACE_KEY, tab.0)).full(),
    };
    column()
        .key(("pane", tab.0))
        .child(content)
        .when_some(view.state.prompt_for(tab), |pane, prompt| {
            pane.child(prompts::view(view, prompt))
        })
}

fn internal_page(view: &View<'_>, page: InternalPage) -> Element {
    match page {
        InternalPage::Welcome => welcome::view(view),
        InternalPage::Settings(section) => settings::view(view, section),
        InternalPage::Library(section) => library::view(view, section),
        InternalPage::Board(board) => boards::view(view, board),
        InternalPage::Note(note) => notes::view(view, note),
    }
}
