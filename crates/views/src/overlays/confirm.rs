//! "Are you sure?"

use crate::Element;
use crate::view::View;
use solstice_application::state::Confirmation;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>, confirmation: &Confirmation) -> Element {
    let _ = (view, confirmation);
    column()
}
