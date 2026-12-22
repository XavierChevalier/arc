//! The menus macOS shows at the top of the screen.

use solstice_application::State;
use solstice_application::ports::system::Menu;

pub fn menu_bar(state: &State) -> Vec<Menu> {
    let _ = state;
    Vec::new()
}
