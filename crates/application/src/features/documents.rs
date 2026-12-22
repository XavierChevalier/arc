//! What boards and notes have in common: the tabs that show them.

use crate::core::Context;
use crate::features::tabs::{self, TabCommand};
use crate::internal_page::InternalPage;
use solstice_domain::ids::TabId;
use solstice_domain::workspace::Workspace;

/// Shows a document in the tab that already has it, or in a new one.
pub(crate) fn show(ctx: &mut Context<'_>, page: InternalPage, title: &str) {
    tabs::show_internal(ctx, page);
    retitle(ctx, page, title);
}

/// Names the tabs of a document after it.
pub(crate) fn retitle(ctx: &mut Context<'_>, page: InternalPage, title: &str) {
    if has_other_title(&ctx.state.workspace, page, title) {
        name_tabs(&mut ctx.state.workspace, page, title);
    }
    if let Some(private) = &mut ctx.state.private {
        name_tabs(private, page, title);
    }
}

/// Closes the tabs of a document that no longer exists. They do not go to the archive: there
/// would be nothing to show when they come back.
pub(crate) fn close(ctx: &mut Context<'_>, page: InternalPage) {
    for tab in tabs_of(ctx.workspace(), page) {
        // Decides what the window shows next.
        ctx.run(TabCommand::Remove(tab.into()));
    }
    forget(&mut ctx.state.workspace, page);
    if let Some(private) = &mut ctx.state.private {
        forget(private, page);
    }
}

fn tabs_of(workspace: &Workspace, page: InternalPage) -> Vec<TabId> {
    workspace
        .tabs()
        .filter(|tab| InternalPage::parse(&tab.url) == Some(page))
        .map(|tab| tab.id)
        .collect()
}

/// Asked before touching the workspace: any access to change it makes it save.
fn has_other_title(workspace: &Workspace, page: InternalPage, title: &str) -> bool {
    tabs_of(workspace, page)
        .into_iter()
        .filter_map(|tab| workspace.tab(tab))
        .any(|tab| tab.title != title)
}

fn name_tabs(workspace: &mut Workspace, page: InternalPage, title: &str) {
    for tab in tabs_of(workspace, page) {
        // The tab was just found.
        let _ = workspace.set_title(tab, title);
    }
}

fn forget(workspace: &mut Workspace, page: InternalPage) {
    for tab in tabs_of(workspace, page) {
        // The tab was just found.
        let _ = workspace.remove(tab);
    }
    let archived: Vec<TabId> = workspace
        .archive()
        .iter()
        .filter(|entry| InternalPage::parse(&entry.tab.url) == Some(page))
        .map(|entry| entry.tab.id)
        .collect();
    for tab in archived {
        let _ = workspace.remove_from_archive(tab);
    }
}
