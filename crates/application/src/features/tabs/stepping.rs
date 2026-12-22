//! Moving a row one place at a time, for those who do not carry it.

use solstice_domain::ids::ItemId;
use solstice_domain::workspace::{Container, Destination, Folder, Workspace};
use std::borrow::Cow;

/// The next place of a row as the sidebar shows it: rows go into an open folder, and out of one at
/// its ends. `None` at the end of a section.
pub(crate) fn next_place(workspace: &Workspace, item: ItemId, down: bool) -> Option<Destination> {
    let location = workspace.locate(item)?;
    let (container, index) = (location.container, location.index);
    let rows = rows(workspace, container)?;
    let next = if down {
        rows.get(index + 1)
    } else {
        index.checked_sub(1).and_then(|before| rows.get(before))
    };
    if let Some(next) = next {
        return match open_folder(workspace, *next) {
            Some(folder) => {
                let nearest = if down { 0 } else { folder.children.len() };
                Container::Folder(folder.id).at(nearest)
            }
            // Destinations are counted before the row leaves its place.
            None if down => container.at(index + 2),
            None => container.at(index - 1),
        };
    }
    let Container::Folder(folder) = container else {
        return None;
    };
    let around = workspace.locate(ItemId::Folder(folder))?;
    around.container.at(around.index + usize::from(down))
}

/// Rows do not enter a live folder: its feed fills it.
fn open_folder(workspace: &Workspace, item: ItemId) -> Option<&Folder> {
    let ItemId::Folder(folder) = item else {
        return None;
    };
    let folder = workspace.folder(folder)?;
    (!folder.collapsed && folder.feed.is_none()).then_some(folder)
}

fn rows(workspace: &Workspace, container: Container) -> Option<Cow<'_, [ItemId]>> {
    Some(match container {
        Container::Favorites(profile) => {
            let favorites = workspace.profile(profile)?.favorites.iter();
            favorites.copied().map(ItemId::from).collect()
        }
        Container::Pinned(space) => workspace.space(space)?.pinned.as_slice().into(),
        Container::Today(space) => workspace.space(space)?.today.as_slice().into(),
        Container::Folder(folder) => workspace.folder(folder)?.children.as_slice().into(),
        Container::Split(_) => return None,
    })
}
