//! Tabs changing place or name.

use super::{TabCommand, next_place};
use crate::core::Context;
use crate::features::toasts::{self, Message, Offer};
use crate::state::{State, Window};
use solstice_domain::ids::{ItemId, ProfileId, SpaceId, TabId};
use solstice_domain::titles::{TidyTab, group_by_site};
use solstice_domain::workspace::{Container, Destination, Section, Tab, Workspace, WorkspaceError};

/// Whether a space can show an item: it is one of its own, or a favourite of its profile.
pub(crate) fn belongs_to(workspace: &Workspace, item: impl Into<ItemId>, space: SpaceId) -> bool {
    let profile = workspace.space(space).map(|space| space.profile);
    workspace.locate(item).is_some_and(|location| {
        location
            .space
            .map_or(Some(location.profile) == profile, |own| own == space)
    })
}

/// The tab a window showed before those on screen, in the same space.
pub(crate) fn used_before(state: &State, window: &Window) -> Option<TabId> {
    let (workspace, panes) = (state.workspace_of(window), state.active_panes(window));
    let mut recent = window.recent.iter().copied();
    recent.find(|tab| !panes.contains(tab) && belongs_to(workspace, *tab, window.space))
}

/// A space that shares the storage of a profile, preferably the current one.
pub(crate) fn space_with_profile(
    workspace: &Workspace,
    profile: ProfileId,
    preferred: Option<SpaceId>,
) -> Option<SpaceId> {
    let of_profile = || {
        workspace
            .spaces()
            .iter()
            .filter(|space| space.profile == profile)
            .map(|space| space.id)
    };
    of_profile()
        .find(|space| Some(*space) == preferred)
        .or_else(|| of_profile().next())
}

/// Gives a live page a row at the top of the day. The page does not load again.
pub(crate) fn add(ctx: &mut Context<'_>, tab: TabId, space: SpaceId) -> Result<(), WorkspaceError> {
    let Some(live) = ctx.state.pages.get(&tab) else {
        return Ok(());
    };
    let mut row = Tab::new(tab, live.page.url.clone(), ctx.now);
    row.title = super::row_title(&ctx.state.settings, &live.title, &live.page.url);
    row.favicon.clone_from(&live.favicon);
    let destination = Destination::Today { space, index: 0 };
    ctx.workspace_mut().insert_tab(row, destination)
}

pub(super) fn duplicate(ctx: &mut Context<'_>, item: ItemId) {
    let is_known = ctx.workspace().locate(item).is_some();
    if !is_known {
        return;
    }
    let now = ctx.now;
    let (workspace, ids) = ctx.workspace_and_ids();
    match workspace.duplicate(item, ids, now) {
        Ok(copy) => super::activate(ctx, copy),
        Err(error) => ctx.explain(&error),
    }
}

pub(super) fn toggle_pin(ctx: &mut Context<'_>, item: ItemId) {
    change(ctx, item, |workspace, space| {
        workspace.toggle_pin(item, space)
    });
}

pub(super) fn toggle_favorite(ctx: &mut Context<'_>, tab: TabId) {
    change(ctx, tab.into(), |workspace, space| {
        workspace.toggle_favorite(tab, space)
    });
}

pub(super) fn rename(ctx: &mut Context<'_>, item: ItemId, name: &str) {
    change(ctx, item, |workspace, _| workspace.rename(item, name));
}

/// Changes a row that still exists: it may have left since the user pointed at it.
fn change(
    ctx: &mut Context<'_>,
    item: ItemId,
    action: impl FnOnce(&mut Workspace, SpaceId) -> Result<(), WorkspaceError>,
) {
    let Some(space) = ctx.window().map(|window| window.space) else {
        return;
    };
    if ctx.workspace().locate(item).is_none() {
        return;
    }
    if let Err(error) = action(ctx.workspace_mut(), space) {
        ctx.explain(&error);
    }
}

/// Moves rows together: they end up next to each other, in the order given.
pub(super) fn move_all(ctx: &mut Context<'_>, items: &[ItemId], to: Destination) {
    let items = outermost(ctx.workspace(), items);
    let mut place = to;
    for item in items {
        if let Err(error) = ctx.workspace_mut().move_item(item, place) {
            // The ones already moved stay: undoing would surprise more than a partial move.
            ctx.explain(&error);
            return;
        }
        let after = ctx.workspace().locate(item);
        place = after
            .and_then(|location| location.container.at(location.index + 1))
            .unwrap_or(place);
    }
}

pub(super) fn step(ctx: &mut Context<'_>, item: ItemId, down: bool) {
    if let Some(to) = next_place(ctx.workspace(), item, down) {
        move_all(ctx, &[item], to);
    }
}

/// Without the items that move along with a folder or a split of the list.
fn outermost(workspace: &Workspace, items: &[ItemId]) -> Vec<ItemId> {
    let is_carried = |item: &ItemId| {
        let mut around = holder_of(workspace, *item);
        while let Some(holder) = around {
            if items.contains(&holder) {
                return true;
            }
            around = holder_of(workspace, holder);
        }
        false
    };
    items
        .iter()
        .filter(|item| workspace.locate(**item).is_some() && !is_carried(item))
        .copied()
        .collect()
}

fn holder_of(workspace: &Workspace, item: ItemId) -> Option<ItemId> {
    match workspace.locate(item)?.container {
        Container::Folder(folder) => Some(folder.into()),
        Container::Split(split) => Some(split.into()),
        Container::Favorites(_) | Container::Pinned(_) | Container::Today(_) => None,
    }
}

/// Tabs of the day go to the top of the day, kept ones after the others. The window stays where
/// it is.
pub(super) fn move_to_space(ctx: &mut Context<'_>, items: &[ItemId], space: SpaceId) {
    if ctx.workspace().space(space).is_none() {
        return;
    }
    let on_screen = ctx.window().and_then(|window| ctx.state.active_tab(window));
    let is_kept = |item: &ItemId| {
        let location = ctx.workspace().locate(*item);
        location.is_some_and(|location| location.section != Section::Today)
    };
    let (kept, of_the_day): (Vec<_>, Vec<_>) = items.iter().copied().partition(is_kept);
    move_all(ctx, &of_the_day, Destination::Today { space, index: 0 });
    let index = usize::MAX;
    move_all(ctx, &kept, Destination::Pinned { space, index });
    // It is what the user will expect to find there.
    let followed = on_screen.filter(|tab| {
        let location = ctx.workspace().locate(*tab);
        location.is_some_and(|location| location.space == Some(space))
    });
    if let (Some(tab), Some(window)) = (followed, ctx.window_mut()) {
        window.active.insert(space, tab);
    }
}

/// Puts the tabs of a site together, in the order the sites first appear. Splits stay above.
pub(super) fn sort_by_site(ctx: &mut Context<'_>) {
    let Some(space) = ctx.window().map(|window| window.space) else {
        return;
    };
    let workspace = ctx.workspace();
    let Some(before) = workspace.space(space).map(|space| space.today.clone()) else {
        return;
    };
    let tabs: Vec<_> = before
        .iter()
        .filter_map(|item| match item {
            ItemId::Tab(tab) => workspace.tab(*tab),
            ItemId::Split(_) | ItemId::Folder(_) => None,
        })
        .map(|tab| TidyTab {
            tab: tab.id,
            url: &tab.url,
            title: &tab.title,
        })
        .collect();
    let plan = group_by_site(&tabs);
    let grouped = plan.groups.into_iter().flat_map(|group| group.tabs);
    let sorted = grouped.chain(plan.alone).map(ItemId::from);
    let splits = before
        .iter()
        .filter(|item| !matches!(item, ItemId::Tab(_)))
        .copied();
    let after: Vec<_> = splits.chain(sorted).collect();
    if after == before {
        return;
    }
    // It was just found.
    let _ = ctx.workspace_mut().reorder_today(space, &after);
    let rows = before;
    let undo = TabCommand::UndoSort { space, rows };
    toasts::show(ctx, Message::TabsSorted, Some((Offer::Undo, undo.into())));
}

/// What the user moved elsewhere since stays there.
pub(super) fn undo_sort(ctx: &mut Context<'_>, space: SpaceId, rows: &[ItemId]) {
    // The space may have left since.
    let _ = ctx.workspace_mut().reorder_today(space, rows);
}
