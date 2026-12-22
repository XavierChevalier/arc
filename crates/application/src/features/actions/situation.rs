//! What the user is looking at when an action is triggered.

use crate::internal_page::InternalPage;
use crate::state::{State, Window, WindowKind};
use solstice_domain::ids::TabId;
use solstice_domain::page::Page;
use solstice_domain::workspace::Workspace;

#[derive(Clone, Copy)]
pub(super) struct Situation<'a> {
    pub(super) state: &'a State,
    pub(super) window: &'a Window,
    pub(super) workspace: &'a Workspace,
    /// The tab on screen; in a mini window, its page.
    pub(super) tab: Option<TabId>,
    /// The page with the attention of the user: a preview floats above the tab.
    pub(super) seen: Option<TabId>,
}

impl<'a> Situation<'a> {
    pub(super) fn new(state: &'a State, window: &'a Window) -> Self {
        let tab = state.active_tab(window);
        Self {
            state,
            window,
            workspace: state.workspace_of(window),
            tab,
            seen: window.preview.map(|preview| preview.tab).or(tab),
        }
    }

    /// A mini window has neither rows, nor spaces, nor pages of the browser.
    pub(super) fn has_sidebar(&self) -> bool {
        self.window.kind != WindowKind::Mini
    }

    /// Private windows have a space of their own, which is not to be changed.
    pub(super) fn has_spaces(&self) -> bool {
        self.window.kind == WindowKind::Main
    }

    /// The live page looked at; `None` on a page of the browser itself.
    pub(super) fn page(&self) -> Option<&'a Page> {
        Some(&self.state.page(self.seen?)?.page)
    }

    /// The same, when it shows a document: neither blank, nor replaced by an explanation.
    pub(super) fn document(&self) -> Option<&'a Page> {
        self.page()
            .filter(|page| !page.is_blank() && !page.is_broken())
    }

    /// The address looked at, which works outside this browser. Loaded or not.
    pub(super) fn address(&self) -> Option<&'a str> {
        self.state
            .address(self.seen?)
            .filter(|url| InternalPage::parse(url).is_none())
    }
}
