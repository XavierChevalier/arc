//! Name, icon, colours and profile of a space.

use crate::Element;
use crate::view::View;
use solstice_application::features::spaces::SpaceDraft;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>, draft: &SpaceDraft) -> Element {
    let _ = (view, draft);
    column()
}
