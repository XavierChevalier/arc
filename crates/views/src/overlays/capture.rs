//! Choosing an area of a page, then what to do with its picture.

use crate::Element;
use crate::view::View;
use solstice_application::features::capture::Capture;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>, capture: &Capture) -> Element {
    let _ = (view, capture);
    column()
}
