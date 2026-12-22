//! Tabs side by side. The pane with the attention of the user is the active tab.

use crate::core::Context;
use crate::features::{tabs, windows};
use crate::state::WindowKind;
use solstice_domain::ids::{ItemId, SplitId, TabId};
use solstice_domain::workspace::{
    Destination, MAX_PANES, Section, SplitSide, Workspace, WorkspaceError,
};

#[derive(Clone, Debug, PartialEq)]
pub enum SplitCommand {
    /// Shows `tab` next to `target`, which may already be a split. A favourite is duplicated in
    /// the current space first.
    With {
        target: ItemId,
        tab: TabId,
        side: SplitSide,
    },
    /// The pane becomes a tab of its own, just after the split.
    Detach(TabId),
    Separate(SplitId),
    /// `position` goes from 0 to 1 along the axis.
    ResizeDivider {
        split: SplitId,
        divider: usize,
        position: f32,
    },
    ToggleAxis(SplitId),
    FocusPane(TabId),
    /// `index` is counted before the pane leaves its place.
    MovePane {
        tab: TabId,
        index: usize,
    },
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: SplitCommand) {
    match command {
        SplitCommand::With { target, tab, side } => {
            join(ctx, target, tab, side);
        }
        SplitCommand::Detach(tab) => change(ctx, tab, |all| all.remove_pane(tab)),
        SplitCommand::Separate(split) => {
            change(ctx, split, |all| all.separate(split).map(|_| ()));
        }
        SplitCommand::ResizeDivider {
            split,
            divider,
            position,
        } => change(ctx, split, |all| {
            all.resize_divider(split, divider, position)
        }),
        SplitCommand::ToggleAxis(split) => {
            change(ctx, split, |all| all.toggle_axis(split).map(|_| ()));
        }
        SplitCommand::FocusPane(tab) => focus(ctx, tab),
        SplitCommand::MovePane { tab, index } => {
            change(ctx, tab, |all| all.move_pane(tab, index));
        }
    }
}

/// Changes a split that still exists: it may have left since the user pointed at it.
fn change(
    ctx: &mut Context<'_>,
    item: impl Into<ItemId>,
    action: impl FnOnce(&mut Workspace) -> Result<(), WorkspaceError>,
) {
    if ctx.workspace().locate(item).is_none() {
        return;
    }
    if let Err(error) = action(ctx.workspace_mut()) {
        ctx.explain(&error);
    }
}

/// The keyboard went to a pane, or the user chose it.
pub(crate) fn focus(ctx: &mut Context<'_>, tab: TabId) {
    let is_pane = ctx.window().is_some_and(|window| {
        // The page of a mini window belongs to no space.
        window.kind != WindowKind::Mini && ctx.state.active_panes(window).contains(&tab)
    });
    if is_pane && let Some(window) = ctx.window_mut() {
        window.active.insert(window.space, tab);
    }
}

/// Whether one more page fits next to a tab, without moving it.
pub(crate) fn has_room(ctx: &Context<'_>, tab: TabId) -> bool {
    let workspace = ctx.workspace();
    let is_favorite = is_favorite(workspace, tab);
    let panes = workspace.tabs_in(workspace.row_of(tab)).len();
    (1..MAX_PANES).contains(&panes) && !is_favorite
}

fn is_favorite(workspace: &Workspace, tab: TabId) -> bool {
    workspace
        .locate(tab)
        .is_some_and(|location| location.section == Section::Favorites)
}

/// Puts a tab next to another one, or next to a split, and shows them. Tells whether it could.
pub(crate) fn join(ctx: &mut Context<'_>, target: ItemId, tab: TabId, side: SplitSide) -> bool {
    let workspace = ctx.workspace();
    if workspace.locate(target).is_none() || workspace.locate(tab).is_none() {
        return false;
    }
    let row = workspace.row_of(target);
    let is_inside = workspace.row_of(tab) == row;
    if !is_inside && workspace.tabs_in(row).len() >= MAX_PANES {
        // Said before a favourite is copied for nothing.
        ctx.explain(&WorkspaceError::SplitFull);
        return false;
    }
    if target == ItemId::Tab(tab) {
        return false;
    }
    let target = match target {
        ItemId::Tab(target) => copy_of_favorite(ctx, target).into(),
        ItemId::Split(_) | ItemId::Folder(_) => target,
    };
    let tab = copy_of_favorite(ctx, tab);
    let (workspace, ids) = ctx.workspace_and_ids();
    match workspace.split_with(ids, target, tab, side) {
        Ok(_) => {
            tabs::activate_tab(ctx, tab);
            true
        }
        Err(error) => {
            ctx.explain(&error);
            false
        }
    }
}

/// Favourites are shared by the spaces of a profile: they cannot be part of a split. Their copy, at
/// the top of the day, can. Any other tab is returned as it is.
fn copy_of_favorite(ctx: &mut Context<'_>, tab: TabId) -> TabId {
    let Some(space) = tabs::space_for(ctx, Some(tab)) else {
        return tab;
    };
    if !is_favorite(ctx.workspace(), tab) {
        return tab;
    }
    let url = ctx.state.address(tab).unwrap_or_default().to_owned();
    let known = ctx.workspace().tab(tab).cloned();
    let copy: TabId = ctx.state.ids.allocate();
    let now = ctx.now;
    let Some(known) = known else {
        return tab;
    };
    let copied = solstice_domain::workspace::Tab {
        id: copy,
        url,
        home_url: None,
        created_at: now,
        last_active_at: now,
        ..known
    };
    let top = Destination::Today { space, index: 0 };
    match ctx.workspace_mut().insert_tab(copied, top) {
        Ok(()) => copy,
        Err(_) => tab,
    }
}

/// Opens an address in a pane next to its opener, or next to the active tab.
pub(crate) fn open_beside(
    ctx: &mut Context<'_>,
    url: &str,
    opener: Option<TabId>,
) -> Option<TabId> {
    windows::enter(ctx);
    let beside = opener
        .filter(|tab| ctx.workspace().locate(*tab).is_some())
        .or_else(|| ctx.state.active_tab(ctx.window()?));
    let Some(beside) = beside else {
        return tabs::open_tab(ctx, url, None);
    };
    if !has_room(ctx, beside) && !is_favorite(ctx.workspace(), beside) {
        ctx.explain(&WorkspaceError::SplitFull);
        return None;
    }
    let space = tabs::space_for(ctx, Some(beside))?;
    let tab = tabs::insert(ctx, url, space, 0)?;
    join(ctx, beside.into(), tab, SplitSide::Right);
    Some(tab)
}
