//! Named actions: what menus, shortcuts and the command bar trigger. An action becomes the
//! command that fits the window at that moment.

mod application;
mod page;
mod situation;
mod spaces;
mod splits;
mod tabs;

use crate::command::Command;
use crate::core::Context;
use crate::features::command_bar::CommandBarCommand;
use crate::features::windows;
use crate::state::{State, Window, WindowKind};
use application::Alone;
use situation::Situation;
use solstice_domain::ids::{SpaceId, TabId, WindowId};

/// What an action would do in a window right now; `None` when it makes no sense there.
pub fn command_for(state: &State, window: &Window, id: &str) -> Option<Command> {
    let here = Situation::new(state, window);
    tabs::command(&here, id)
        .or_else(|| splits::command(&here, id))
        .or_else(|| page::command(&here, id))
        .or_else(|| spaces::command(&here, id))
        .or_else(|| application::command(&here, id))
}

/// Whether an action makes sense in a window right now. The command bar and the menus only show
/// those that do.
pub fn is_available(state: &State, window: &Window, id: &str) -> bool {
    command_for(state, window, id).is_some()
}

/// The same when no window is open, which happens on macOS: its menu bar is always there.
pub fn is_available_without_window(id: &str) -> bool {
    application::without_window(id).is_some()
}

/// Does nothing when the action is not available.
pub(crate) fn run(ctx: &mut Context<'_>, id: &'static str) {
    if ctx.window().is_none() {
        match application::without_window(id) {
            Some(Alone::Runs(command)) => return ctx.run(command),
            Some(Alone::OpensWindow) => windows::open(ctx, WindowKind::Main),
            None => return,
        };
    }
    let command = ctx
        .window()
        .and_then(|window| command_for(ctx.state, window, id));
    if let Some(command) = command {
        let before = behind_command_bar(ctx);
        ctx.run(command);
        let after = behind_command_bar(ctx);
        let moved = |(before, after): (Behind, Behind)| before.0 == after.0 && before != after;
        if before.zip(after).is_some_and(moved) {
            ctx.run(CommandBarCommand::Close);
        }
    }
}

/// The window, then what it shows.
type Behind = (WindowId, SpaceId, Option<(TabId, String)>);

/// What the open command bar was asked over: it has no reason to stay above anything else.
fn behind_command_bar(ctx: &Context<'_>) -> Option<Behind> {
    let window = ctx
        .window()
        .filter(|window| window.command_bar().is_some())?;
    let shown = ctx.state.active_tab(window).map(|tab| {
        let address = ctx.state.address(tab).unwrap_or_default();
        (tab, address.to_owned())
    });
    Some((window.id, window.space, shown))
}
