//! The address of a live folder.

use crate::Element;
use crate::view::View;
use solstice_application::features::folders::FeedEditor;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>, editor: &FeedEditor) -> Element {
    let _ = (view, editor);
    column()
}
