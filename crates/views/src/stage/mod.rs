//! The card: toolbar, panes, pages of the web and of the browser.

mod absent;
pub(crate) mod connection;
mod divider;
mod drop;
mod find_bar;
pub(crate) mod frames;
mod hints;
pub(crate) mod lettering;
mod loading;
pub(crate) mod names;
mod page_menu;
mod pane;
mod pane_controls;
mod preview;
mod toolbar;
mod trouble;
mod vacant;
pub(crate) mod zoom;

use crate::view::View;
use crate::{Element, tweaks};
use solstice_domain::workspace::SplitAxis;
use solstice_ui::motion;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>) -> Element {
    let window = view.window;
    let toolbar = view.layout.toolbar.map(|area| toolbar::view(view, area));
    let preview = window.preview.as_ref();
    let page_menu = window.page_menu.as_ref();
    column()
        .key("stage")
        .role(Role::Main)
        .absolute()
        .inset(0.0)
        .child(surroundings(view))
        .children(toolbar)
        .child(card(view))
        .when_some(view.state.tweak_editor(window), |stage, editor| {
            stage.child(tweaks::view(view, editor))
        })
        .children(
            preview
                .into_iter()
                .flat_map(|open| preview::view(view, open)),
        )
        .children(page_menu.and_then(|menu| page_menu::view(view, menu)))
}

/// Every pane, side by side. Steps back when a page floats above.
fn card(view: &View<'_>) -> Element {
    let tabs = view.state.active_panes(view.window);
    if tabs.is_empty() {
        return vacant::view(view);
    }
    let panes = view.layout.panes.iter().filter_map(|pane| {
        let tab = *tabs.get(pane.index)?;
        Some(pane::view(view, pane, tab))
    });
    let split = view.state.active_split(view.window);
    let covered = view.window.covering_tab.is_some();
    let split = split.filter(|_| !covered);
    let dividers = split.into_iter().flat_map(|split| {
        let dividers = view.layout.dividers.iter();
        dividers.map(|divider| divider::view(view, split, divider))
    });
    let card = column()
        .key("card")
        .glide(motion::SIDEBAR)
        .transition_of([Property::Scale], motion::PANELS)
        .when(view.window.preview.is_some(), |card| card.scale(0.965))
        .child(surroundings(view))
        .children(panes)
        .children(dividers)
        .children(split.and_then(|split| pane_controls::mark(view, split)));
    frames::placed(drop::accepts_rows(view, card), view.layout.card)
}

/// Nothing to see. Things glide when their siblings change: this one changes when the sidebar or
/// the toolbar comes or goes, or when panes are laid out the other way, so that the card and what it
/// holds move along. A place is relative to the parent: each level needs one.
fn surroundings(view: &View<'_>) -> Element {
    let docked = u64::from(view.window.sidebar.docked);
    let toolbar = u64::from(view.layout.toolbar.is_some());
    let split = view.state.active_split(view.window);
    let stacked = u64::from(split.is_some_and(|split| split.axis == SplitAxis::Column));
    let around = 4 * stacked + 2 * docked + toolbar;
    row().key(("surroundings", around)).absolute()
}
