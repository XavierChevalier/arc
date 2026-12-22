//! The rows of a space, from its first pinned item to its last tab of the day.

use crate::sidebar::drag::Landing;
use crate::sidebar::face::Face;
use crate::view::View;
use solstice_application::features::folders::FeedStatus;
use solstice_application::features::sidebar::Renaming;
use solstice_domain::geometry::Rect as Area;
use solstice_domain::ids::{FolderId, ItemId, SplitId, TabId};
use solstice_domain::layout::{FOLDER_INDENT, ROW_HEIGHT, RowKind, SidebarRow};
use solstice_domain::workspace::{
    Container, Destination, Folder, Row, Section, Space, SplitAxis, Workspace,
};
use std::collections::BTreeMap;

/// A row and the air around it.
pub(super) const SLOT: f32 = ROW_HEIGHT + 2.0;
/// The line between the pinned items and the day.
const DAY: f32 = 30.0;

pub(super) struct Line {
    pub kind: LineKind,
    pub depth: usize,
    pub section: Section,
    /// The name is being typed.
    pub renaming: bool,
    pub top: f32,
    pub height: f32,
}

pub(super) enum LineKind {
    Tab(Face),
    Split(SplitLine),
    Folder(FolderLine),
    /// The separator, and whether the day holds something to clear or to sort.
    Day {
        busy: bool,
    },
    NewTab,
}

pub(super) struct SplitLine {
    pub id: SplitId,
    pub axis: SplitAxis,
    /// Chosen by the user.
    pub name: Option<String>,
    pub panes: Vec<Face>,
    /// The pane with the attention of the user.
    pub focused: Option<TabId>,
}

pub(super) struct FolderLine {
    pub id: FolderId,
    pub name: String,
    pub icon: Option<String>,
    pub open: bool,
    /// Items directly inside.
    pub len: usize,
    pub live: Option<FeedStatus>,
}

pub(super) struct Plan {
    pub lines: Vec<Line>,
    pub total: f32,
    /// Where dragged rows can land.
    pub landing: Landing,
}

impl Line {
    /// Stays the same while the row moves, for the toolkit to follow it.
    pub(super) fn key(&self) -> (&'static str, u64) {
        match &self.kind {
            LineKind::Tab(face) => ("tab", face.tab.0),
            LineKind::Split(split) => ("split", split.id.0),
            LineKind::Folder(folder) => ("folder", folder.id.0),
            LineKind::Day { .. } => ("line", 0),
            LineKind::NewTab => ("line", 1),
        }
    }

    pub(super) fn is_on_screen(&self) -> bool {
        match &self.kind {
            LineKind::Tab(face) => face.shown,
            LineKind::Split(split) => split.panes.iter().any(|pane| pane.shown),
            _ => false,
        }
    }
}

impl Plan {
    pub(super) fn of(view: &View<'_>, space: &Space, width: f32) -> Self {
        let workspace = view.state.workspace_of(view.window);
        let here = space.id == view.window.space;
        let active = view.window.active.get(&space.id).copied();
        let shown = if here {
            view.state.active_panes(view.window)
        } else {
            Vec::new()
        };
        let rows = workspace.visible_rows(space.id, active);
        let mut lines = Vec::with_capacity(rows.len() + 2);
        let mut top = 0.0;
        let mut add = |kind, depth, section, renaming, height| {
            lines.push(Line {
                kind,
                depth,
                section,
                renaming,
                top,
                height,
            });
            top += height;
        };
        let mut day = false;
        let renaming = view.window.sidebar.renaming;
        let busy = !space.today.is_empty();
        for Row {
            item,
            depth,
            section,
        } in rows
        {
            if section == Section::Today && !day {
                day = true;
                add(LineKind::Day { busy }, 0, Section::Today, false, DAY);
                add(LineKind::NewTab, 0, Section::Today, false, SLOT);
            }
            if let Some(kind) = kind(view, workspace, &shown, item) {
                let renaming = renaming == Some(Renaming::Item(item));
                add(kind, depth, section, renaming, SLOT);
            }
        }
        if !day {
            add(LineKind::Day { busy }, 0, Section::Today, false, DAY);
            add(LineKind::NewTab, 0, Section::Today, false, SLOT);
        }
        let landing = landing(workspace, space, &lines, width);
        Self {
            lines,
            total: top,
            landing,
        }
    }
}

fn kind(view: &View<'_>, workspace: &Workspace, shown: &[TabId], item: ItemId) -> Option<LineKind> {
    Some(match item {
        ItemId::Tab(tab) => LineKind::Tab(Face::of(view, shown, tab)?),
        ItemId::Split(id) => {
            let split = workspace.split(id)?;
            let panes = split.panes.iter();
            LineKind::Split(SplitLine {
                id,
                axis: split.axis,
                name: split.custom_title.clone(),
                panes: panes
                    .filter_map(|tab| Face::of(view, shown, *tab))
                    .collect(),
                focused: view.state.active_tab(view.window),
            })
        }
        ItemId::Folder(id) => {
            let folder = workspace.folder(id)?;
            LineKind::Folder(FolderLine {
                id,
                name: folder.name.clone(),
                icon: folder.icon.clone(),
                open: !folder.collapsed,
                len: folder.children.len(),
                live: live(view, folder),
            })
        }
    })
}

fn live(view: &View<'_>, folder: &Folder) -> Option<FeedStatus> {
    folder.feed.as_ref()?;
    let status = view.state.feeds.get(&folder.id);
    Some(status.copied().unwrap_or_default())
}

fn landing(workspace: &Workspace, space: &Space, lines: &[Line], width: f32) -> Landing {
    let places = places(workspace, space);
    let place = |item: ItemId| places.get(&item).copied();
    let rows = lines.iter().filter_map(|line| {
        let kind = match &line.kind {
            LineKind::Tab(face) => RowKind::Item {
                place: place(face.item())?,
            },
            LineKind::Split(split) => RowKind::Item {
                place: place(split.id.into())?,
            },
            LineKind::Folder(folder) => RowKind::Folder {
                folder: folder.id,
                place: place(folder.id.into())?,
                open: folder.open,
                len: folder.len,
            },
            LineKind::Day { .. } => RowKind::Label(Container::Today(space.id)),
            LineKind::NewTab => return None,
        };
        let left = line.depth as f32 * FOLDER_INDENT;
        let height = match &line.kind {
            // Up to the end of the "new tab" row: what is dropped there comes after it.
            LineKind::Day { .. } => DAY + SLOT,
            _ => ROW_HEIGHT,
        };
        let top = line.top + (SLOT - ROW_HEIGHT) / 2.0;
        Some(SidebarRow {
            rect: Area::new(left, top, width - left, height),
            kind,
        })
    });
    rows.collect()
}

/// Where each item of the space lives.
fn places(workspace: &Workspace, space: &Space) -> BTreeMap<ItemId, Destination> {
    let mut places = BTreeMap::new();
    let mut lists = vec![
        (Container::Pinned(space.id), space.pinned.as_slice()),
        (Container::Today(space.id), space.today.as_slice()),
    ];
    while let Some((container, items)) = lists.pop() {
        for (index, item) in items.iter().enumerate() {
            places.extend(container.at(index).map(|place| (*item, place)));
            if let ItemId::Folder(id) = item
                && let Some(folder) = workspace.folder(*id)
            {
                lists.push((Container::Folder(*id), folder.children.as_slice()));
            }
        }
    }
    places
}
