//! The sidebar itself: shown or hidden, its width, rows being renamed, rows selected together.

mod selection;

use crate::command::Command;
use crate::core::Context;
use crate::features::tabs::TabCommand;
use crate::state::{State, Window, WindowKind};
use solstice_domain::ids::{ItemId, SpaceId, TabId};
use solstice_domain::layout::{SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
pub enum SidebarCommand {
    Toggle,
    SetWidth(f32),
    /// Shows a hidden sidebar while the pointer is at the edge.
    Peek(bool),
    StartRenaming(Renaming),
    StopRenaming,
    ToggleSelected(ItemId),
    /// Selects everything between the last selected row and this one.
    SelectTo(ItemId),
    ClearSelection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renaming {
    Item(ItemId),
    Space(SpaceId),
}

/// What was on screen when rows were selected: the selection goes away with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectedOver {
    /// Nothing is selected, or only just.
    Unnoticed,
    /// `None` in an empty space.
    Tab(Option<TabId>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sidebar {
    /// Takes its own room next to the page. Otherwise it hides, and floats while `peeking`.
    pub docked: bool,
    pub peeking: bool,
    pub width: f32,
    pub renaming: Option<Renaming>,
    pub selection: BTreeSet<ItemId>,
    pub(crate) selection_anchor: Option<ItemId>,
    pub(crate) selected_over: SelectedOver,
    /// The sidebar also stays in sight without the pointer, while something in it is renamed.
    pub(crate) pointer_inside: bool,
    /// Pixels travelled by a swipe between spaces, while the fingers are down.
    pub swipe: Option<f32>,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            docked: true,
            peeking: false,
            width: solstice_domain::layout::SIDEBAR_WIDTH,
            renaming: None,
            selection: BTreeSet::new(),
            selection_anchor: None,
            selected_over: SelectedOver::Unnoticed,
            pointer_inside: false,
            swipe: None,
        }
    }
}

impl Sidebar {
    pub(crate) fn clear_selection(&mut self) {
        self.selection.clear();
        self.selection_anchor = None;
        self.selected_over = SelectedOver::Unnoticed;
    }

    pub(crate) fn stop_renaming(&mut self) {
        self.renaming = None;
        self.follow_pointer();
    }

    fn follow_pointer(&mut self) {
        self.peeking = !self.docked && (self.pointer_inside || self.renaming.is_some());
    }

    fn toggle(&mut self) {
        self.docked = !self.docked;
        self.pointer_inside = false;
        self.follow_pointer();
    }

    fn set_width(&mut self, width: f32) {
        if !width.is_nan() {
            self.width = width.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
        }
    }

    fn peek(&mut self, inside: bool) {
        self.pointer_inside = inside;
        self.follow_pointer();
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: SidebarCommand) {
    match command {
        SidebarCommand::StartRenaming(what) => return start_renaming(ctx, what),
        SidebarCommand::ToggleSelected(item) => return selection::toggle(ctx, item),
        SidebarCommand::SelectTo(item) => return selection::extend_to(ctx, item),
        _ => {}
    }
    let Some(sidebar) = sidebar_mut(ctx) else {
        return;
    };
    match command {
        SidebarCommand::Toggle => sidebar.toggle(),
        SidebarCommand::SetWidth(width) => sidebar.set_width(width),
        SidebarCommand::Peek(inside) => sidebar.peek(inside),
        SidebarCommand::StopRenaming => sidebar.stop_renaming(),
        SidebarCommand::ClearSelection => sidebar.clear_selection(),
        SidebarCommand::StartRenaming(_)
        | SidebarCommand::ToggleSelected(_)
        | SidebarCommand::SelectTo(_) => {}
    }
}

/// Opens the name of something for typing, in a sidebar the user can see.
pub(crate) fn start_renaming(ctx: &mut Context<'_>, what: Renaming) {
    let exists = ctx
        .window()
        .is_some_and(|window| can_rename(ctx.state, window, what));
    if let Some(sidebar) = sidebar_mut(ctx).filter(|_| exists) {
        sidebar.renaming = Some(what);
        sidebar.follow_pointer();
    }
}

/// What other commands mean for the sidebar.
pub(crate) fn notice(ctx: &mut Context<'_>, command: &Command) {
    let Some(window) = ctx.window_mut() else {
        return;
    };
    let sidebar = &mut window.sidebar;
    match command {
        Command::Tab(TabCommand::Activate(_)) => sidebar.clear_selection(),
        Command::Tab(TabCommand::Rename { item, .. })
            if sidebar.renaming == Some(Renaming::Item(*item)) =>
        {
            sidebar.stop_renaming();
        }
        _ => {}
    }
}

/// Forgets the rows that left, and a selection made while another tab was on screen.
pub(crate) fn settle(ctx: &mut Context<'_>) {
    let state = &*ctx.state;
    let busy = state.windows.values().filter(|window| {
        let sidebar = &window.sidebar;
        let was_selected = sidebar.selected_over != SelectedOver::Unnoticed;
        !sidebar.selection.is_empty() || was_selected || sidebar.renaming.is_some()
    });
    let settled: Vec<_> = busy
        .map(|window| {
            let keeps_name = window
                .sidebar
                .renaming
                .is_some_and(|what| can_rename(state, window, what));
            (window.id, selection::settled(state, window), keeps_name)
        })
        .collect();
    for (id, selection, keeps_name) in settled {
        let Some(window) = ctx.state.windows.get_mut(&id) else {
            continue;
        };
        let sidebar = &mut window.sidebar;
        match selection {
            Some((rows, over)) => {
                sidebar.selection = rows;
                sidebar.selected_over = SelectedOver::Tab(over);
            }
            None => sidebar.clear_selection(),
        }
        if !keeps_name && sidebar.renaming.is_some() {
            sidebar.stop_renaming();
        }
    }
}

fn can_rename(state: &State, window: &Window, what: Renaming) -> bool {
    match what {
        Renaming::Item(item) => state.workspace_of(window).locate(item).is_some(),
        // The space of a private window keeps its name.
        Renaming::Space(space) => state.workspace.space(space).is_some(),
    }
}

/// `None` in a mini window, which has no sidebar.
fn sidebar_mut<'a>(ctx: &'a mut Context<'_>) -> Option<&'a mut Sidebar> {
    let window = ctx.window_mut()?;
    (window.kind != WindowKind::Mini).then_some(&mut window.sidebar)
}
