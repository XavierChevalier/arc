//! The recent tabs, while a key is held.

use crate::Element;
use crate::view::View;
use solstice_application::features::switcher::Switcher;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>, switcher: &Switcher) -> Element {
    let _ = (view, switcher);
    column()
}
