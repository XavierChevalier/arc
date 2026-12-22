//! The field to type in, and its suggestions.

use crate::Element;
use crate::view::View;
use solstice_application::features::command_bar::CommandBar;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>, bar: &CommandBar) -> Element {
    let _ = (view, bar);
    column()
}
