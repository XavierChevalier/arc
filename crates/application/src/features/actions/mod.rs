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
use crate::features::windows;
use crate::state::{State, Window, WindowKind};
use application::Alone;
use situation::Situation;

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
        ctx.run(command);
    }
}
