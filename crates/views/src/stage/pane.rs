//! One page on the card, with what belongs to it: loading, search, questions.

use super::{absent, find_bar, frames, hints, loading, names, pane_controls, preview};
use crate::prompts::page_text;
use crate::view::View;
use crate::{Element, boards, library, notes, prompts, settings, welcome};
use solstice_application::internal_page::InternalPage;
use solstice_domain::ids::TabId;
use solstice_domain::layout::Pane;
use solstice_ui::motion;
use solstice_ui::prelude::*;

/// Letters of the tooltip of a page, which may write a novel in there.
const EXPLANATION: usize = 300;

/// A tab where the layout wants it.
pub(super) fn view(view: &View<'_>, pane: &Pane, tab: TabId) -> Element {
    let covers = view.window.covering_tab == Some(tab);
    let split = view.state.active_split(view.window).filter(|_| !covers);
    let focused = view.state.active_tab(view.window) == Some(tab);
    let find = view.window.preview.is_none() && focused;
    let element = sheet(view, tab, pane.rect.width, find)
        .key((crate::PANE_KEY, tab.0))
        .glide(motion::SIDEBAR)
        // The preview that is kept grows into the pane.
        .succeed(("preview", tab.0))
        .when(!covers, |pane| pane.shadow(shadow(view)))
        .when_some(split, |pane, split| {
            let title = names::title_of(view, tab);
            pane.role(Role::Group)
                .label(view.words.pane_named(&title))
                .child(pane_controls::view(view, split, tab))
        })
        .when(split.is_some(), Element::hover_group)
        .when(view.window.preview.is_some(), |pane| {
            pane.child(preview::veil(view))
        })
        .when(split.is_some() && !focused, |pane| {
            // A live page tells by itself that it was pressed.
            pane.on_press(pane_controls::focus(tab))
        });
    frames::placed_in(view.layout.card, element, pane.rect)
}

/// The rounded sheet that holds a page and what floats over it. Shared with the preview.
pub(super) fn sheet(view: &View<'_>, tab: TabId, width: f32, find: bool) -> Element {
    column()
        .radius(view.layout.card_radius)
        .clip()
        .fill(view.tokens().colors.panel)
        .child(content(view, tab))
        .children(loading::bar(view, tab, width))
        .children(hints::link(view, tab))
        .children(find.then(|| find_bar::view(view, tab)).flatten())
        .when_some(view.state.prompt_for(tab), |sheet, prompt| {
            sheet.child(prompts::view(view, prompt).key(("prompt", prompt.id.0)))
        })
}

fn shadow(view: &View<'_>) -> Shadow {
    Shadow {
        color: view.tokens().colors.shadow,
        blur: 16.0,
        spread: -1.0,
        offset: [0.0, 3.0],
    }
}

fn content(view: &View<'_>, tab: TabId) -> Element {
    if let Some(page) = view.state.internal_page(tab) {
        return internal(view, page).key(("internal", tab.0));
    }
    let content = absent::instead_of(view, tab).unwrap_or_else(|| live(view, tab));
    content.full()
}

fn live(view: &View<'_>, tab: TabId) -> Element {
    let explained = view.state.page(tab).and_then(|page| page.tooltip.clone());
    page_surface(tab.0)
        .key((crate::SURFACE_KEY, tab.0))
        .label(names::title_of(view, tab))
        .when_some(explained, |page, words| {
            page.tooltip(page_text::plain(&words, EXPLANATION))
        })
}

fn internal(view: &View<'_>, page: InternalPage) -> Element {
    match page {
        InternalPage::Welcome => welcome::view(view),
        InternalPage::Settings(section) => settings::view(view, section),
        InternalPage::Library(section) => library::view(view, section),
        InternalPage::Board(board) => boards::view(view, board),
        InternalPage::Note(note) => notes::view(view, note),
    }
}
