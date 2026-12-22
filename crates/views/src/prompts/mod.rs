//! Questions of a page, over it.

use crate::Element;
use crate::view::View;
use solstice_application::features::prompts::Prompt;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>, prompt: &Prompt) -> Element {
    let _ = (view, prompt);
    column()
}
