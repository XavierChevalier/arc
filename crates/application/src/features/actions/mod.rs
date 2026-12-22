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
use crate::state::{State, Window};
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

/// Does nothing when the action is not available.
pub(crate) fn run(ctx: &mut Context<'_>, id: &'static str) {
    let command = ctx
        .window()
        .and_then(|window| command_for(ctx.state, window, id));
    if let Some(command) = command {
        ctx.run(command);
    }
}
