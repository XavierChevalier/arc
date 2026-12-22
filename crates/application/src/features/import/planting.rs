//! Adding what was read to what the user already has, within the limits of the workspace.

use crate::core::Context;
use crate::effect::{Effect, HistoryRequest};
use crate::features::spaces::{unused_icon, unused_name, unused_theme};
use crate::features::toasts::Message;
use crate::ports::vocabulary::Text;
use crate::state::WindowKind;
use solstice_domain::ids::{IdSequence, ProfileId, SpaceId, TabId};
use solstice_domain::importing::{ImportedData, ImportedNode, ImportedSpace};
use solstice_domain::time::Timestamp;
use solstice_domain::workspace::{Destination, NewSpace, Tab, Workspace};

const END: usize = usize::MAX;

/// Everything goes in the profile of the current space.
pub(super) fn plant(ctx: &mut Context<'_>, data: ImportedData) {
    let Some((space, profile)) = target(ctx) else {
        return;
    };
    let (new_space, new_folder) = (ctx.text(&Text::NewSpace), ctx.text(&Text::NewFolder));
    let folder_name = ctx.text(&Text::ImportedFolder);
    let state = &mut *ctx.state;
    let mut planter = Planter {
        workspace: &mut state.workspace,
        ids: &mut state.ids,
        now: ctx.now,
        new_space,
        new_folder,
        tabs: 0,
    };
    let mut bookmarks = data.bookmarks;
    if !data.spaces.is_empty() {
        // Next to spaces, the other links are the tiles they shared.
        bookmarks = planter.favorites(bookmarks, profile);
    }
    for imported in &data.spaces {
        planter.space(imported, profile);
    }
    if !bookmarks.is_empty() {
        let folder = ImportedNode::Folder {
            name: folder_name,
            children: bookmarks,
        };
        let top = Destination::Pinned { space, index: 0 };
        planter.node(&folder, top);
    }
    let tabs = planter.tabs;
    let pages = data.history.len();
    if pages > 0 {
        let mut visits = data.history;
        for visit in &mut visits {
            // A clock that was wrong would keep these pages above all others for years.
            visit.visited_at = visit.visited_at.min(ctx.now);
        }
        let import = HistoryRequest::Import { profile, visits };
        ctx.effect(Effect::History(import));
    }
    if tabs > 0 {
        ctx.say(Message::BookmarksImported { tabs });
    } else if pages > 0 {
        ctx.say(Message::HistoryImported { pages });
    }
}

/// The space on screen. A private window keeps nothing: from there, the first space of the user.
fn target(ctx: &Context<'_>) -> Option<(SpaceId, ProfileId)> {
    let window = ctx.window()?;
    let shown = (window.kind != WindowKind::Private).then_some(window.space);
    let workspace = &ctx.state.workspace;
    let space = shown
        .and_then(|space| workspace.space(space))
        .or_else(|| workspace.spaces().first())?;
    Some((space.id, space.profile))
}

struct Planter<'a> {
    workspace: &'a mut Workspace,
    ids: &'a mut IdSequence,
    now: Timestamp,
    new_space: String,
    new_folder: String,
    tabs: usize,
}

impl Planter<'_> {
    /// Returns what did not fit.
    fn favorites(&mut self, nodes: Vec<ImportedNode>, profile: ProfileId) -> Vec<ImportedNode> {
        let end = Destination::Favorites {
            profile,
            index: END,
        };
        let mut fits = |node: &ImportedNode| match node {
            ImportedNode::Link { title, url } => self.link(title, url, end),
            ImportedNode::Folder { .. } => false,
        };
        nodes.into_iter().filter(|node| !fits(node)).collect()
    }

    fn space(&mut self, imported: &ImportedSpace, profile: ProfileId) {
        let given = Some(imported.name.trim()).filter(|name| !name.is_empty());
        let name = given.unwrap_or(&self.new_space);
        let taken = self.workspace.spaces().iter();
        let new = NewSpace {
            name: unused_name(name, taken.map(|space| space.name.as_str())),
            icon: imported
                .icon
                .clone()
                .unwrap_or_else(|| unused_icon(self.workspace)),
            theme: unused_theme(self.workspace),
            profile,
        };
        // The name is not blank and the profile exists.
        if let Ok(space) = self.workspace.create_space(self.ids, new) {
            let end = Destination::Pinned { space, index: END };
            self.nodes(&imported.pinned, end);
        }
    }

    fn nodes(&mut self, nodes: &[ImportedNode], place: Destination) {
        for node in nodes {
            self.node(node, place);
        }
    }

    /// Folders deeper than the workspace accepts leave their links in the last one it took.
    fn node(&mut self, node: &ImportedNode, place: Destination) {
        let (name, children) = match node {
            ImportedNode::Link { title, url } => {
                self.link(title, url, place);
                return;
            }
            ImportedNode::Folder { name, children } => (name, children),
        };
        let name = Some(name.as_str()).filter(|name| !name.trim().is_empty());
        let name = name.unwrap_or(&self.new_folder);
        let Ok(folder) = self.workspace.create_folder(self.ids, name, place) else {
            return self.nodes(children, place);
        };
        // The folder was just created.
        let _ = self.workspace.set_collapsed(folder, true);
        let inside = Destination::Folder { folder, index: END };
        self.nodes(children, inside);
    }

    fn link(&mut self, title: &str, url: &str, place: Destination) -> bool {
        let id: TabId = self.ids.allocate();
        let mut tab = Tab::new(id, url, self.now);
        title.clone_into(&mut tab.title);
        let planted = self.workspace.insert_tab(tab, place).is_ok();
        self.tabs += usize::from(planted);
        planted
    }
}
