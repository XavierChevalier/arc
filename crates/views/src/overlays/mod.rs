//! What floats above the stage: command bar, switcher, editors, questions, messages.

mod capture;
mod confirm;
mod feed_editor;
mod mini_player;
mod site_panel;
mod space_editor;
mod switcher;
mod toasts;

use crate::view::View;
use crate::{Element, command_bar, tweaks};
use solstice_application::state::Overlay;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>) -> Element {
    let overlay = view
        .window
        .overlay
        .as_ref()
        .and_then(|overlay| match overlay {
            Overlay::CommandBar(bar) => Some(command_bar::view(view, bar)),
            Overlay::Switcher(switcher) => Some(switcher::view(view, switcher)),
            Overlay::SpaceEditor(draft) => Some(space_editor::view(view, draft)),
            Overlay::FeedEditor(editor) => Some(feed_editor::view(view, editor)),
            Overlay::SitePanel => site_panel::view(view),
            Overlay::Capture(capture) => Some(capture::view(view, capture)),
            Overlay::Confirm(confirmation) => Some(confirm::view(view, confirmation)),
        });
    column()
        .key("overlays")
        .absolute()
        .inset(0.0)
        .children(mini_player::view(view))
        .children(overlay)
        .children(tweaks::import_question(view))
        .child(toasts::view(view))
}
