//! The editor of tweaks, beside the page.

use crate::Element;
use crate::view::View;
use solstice_application::features::tweaks::TweakEditor;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>, editor: &TweakEditor) -> Element {
    let _ = (view, editor);
    column()
}
