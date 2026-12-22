//! Writing what the user keeps in the file every browser can read.

use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::{Effect, FileRequest, SystemRequest};
use crate::internal_page::InternalPage;
use crate::ports::system::{FileDialog, FileDialogKind};
use crate::ports::vocabulary::Text;
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::importing::{
    ImportedData, ImportedNode, ImportedSpace, export_bookmarks_html,
};
use solstice_domain::workspace::Workspace;
use std::path::PathBuf;

pub(super) fn ask_place(ctx: &mut Context<'_>) {
    let title = ctx.text(&Text::ExportFileName);
    let ask = ctx.ask(Purpose::ExportPlace);
    let dialog = FileDialog {
        kind: FileDialogKind::Save {
            file_name: format!("{title}.html"),
        },
        title,
        directory: None,
        filters: Vec::new(),
    };
    ctx.system(SystemRequest::ShowDialog { ask, dialog });
}

pub(super) fn write(ctx: &mut Context<'_>, path: PathBuf) {
    let html = export_bookmarks_html(&kept(&ctx.state.workspace));
    let ask = ctx.ask(Purpose::ExportPlace);
    let bytes = html.into_bytes().into();
    ctx.effect(Effect::File(FileRequest::Write { ask, path, bytes }));
}

/// Pinned tabs by space, then the favourites.
fn kept(workspace: &Workspace) -> ImportedData {
    let spaces = workspace.spaces().iter();
    let profiles = workspace.profiles().iter();
    ImportedData {
        spaces: spaces
            .map(|space| ImportedSpace {
                name: space.name.clone(),
                icon: None,
                pinned: nodes(workspace, &space.pinned),
            })
            .collect(),
        bookmarks: profiles
            .flat_map(|profile| &profile.favorites)
            .filter_map(|tab| link(workspace, *tab))
            .collect(),
        history: Vec::new(),
    }
}

fn nodes(workspace: &Workspace, items: &[ItemId]) -> Vec<ImportedNode> {
    items
        .iter()
        .flat_map(|item| match item {
            ItemId::Folder(id) => {
                let folder = workspace.folder(*id).map(|folder| ImportedNode::Folder {
                    name: folder.name.clone(),
                    children: nodes(workspace, &folder.children),
                });
                folder.into_iter().collect()
            }
            ItemId::Tab(_) | ItemId::Split(_) => {
                let tabs = workspace.tabs_in(*item).into_iter();
                tabs.filter_map(|tab| link(workspace, tab))
                    .collect::<Vec<_>>()
            }
        })
        .collect()
}

/// `None` for a page of this browser, which means nothing elsewhere.
fn link(workspace: &Workspace, tab: TabId) -> Option<ImportedNode> {
    let tab = workspace.tab(tab)?;
    let url = tab.home_url.as_ref().unwrap_or(&tab.url);
    // Without a title, a tab is called by the address it shows, which may not be this one.
    let title = Some(tab.display_title()).filter(|title| *title != tab.url);
    InternalPage::parse(url)
        .is_none()
        .then(|| ImportedNode::Link {
            title: title.unwrap_or(url).to_owned(),
            url: url.clone(),
        })
}
