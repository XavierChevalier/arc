//! A Markdown note, as text or formatted.

use crate::Element;
use crate::view::View;
use solstice_domain::ids::NoteId;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>, note: NoteId) -> Element {
    let _ = (view, note);
    column()
}
