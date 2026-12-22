//! Named actions: what menus, shortcuts and the command bar trigger. An action becomes the
//! command that fits the window at that moment.

use crate::core::Context;
use crate::state::{State, Window};
/// Whether an action makes sense in a window right now. The command bar and the menus only show
/// those that do.
pub fn is_available(state: &State, window: &Window, id: &str) -> bool {
    let _ = (state, window, id);
    true
}

/// Does nothing when the action is not available.
pub(crate) fn run(ctx: &mut Context<'_>, id: &'static str) {
    let _ = (ctx, id);
}
