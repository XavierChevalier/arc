//! Where links open: those of other applications, those of pinned tabs.

use super::parts::{Group, change, page, setting, switch_row};
use super::rules;
use crate::Element;
use crate::view::View;
use solstice_application::internal_page::SettingsSection;
use solstice_domain::settings::ExternalLinkTarget;
use solstice_ui::controls::segmented;

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let settings = &view.state.settings;
    let opening = Group::new(words.settings_opening())
        .row(external(view))
        .row(switch_row(
            view,
            words.settings_preview(),
            words.settings_preview_hint(),
            settings.preview_from_pinned,
            change(view, |s| s.preview_from_pinned = !s.preview_from_pinned),
        ));
    let groups = [opening, rules::group(view)].map(|group| group.element(view));
    page(view, SettingsSection::Links, Vec::new(), groups)
}

fn external(view: &View<'_>) -> Element {
    let words = view.words;
    let targets = [
        (
            ExternalLinkTarget::MiniWindow,
            words.settings_external_mini(),
        ),
        (
            ExternalLinkTarget::ActiveSpace,
            words.settings_external_space(),
        ),
    ];
    let current = view.state.settings.external_links;
    let chosen = targets.iter().position(|(target, _)| *target == current);
    let targets =
        targets.map(|(target, name)| (name, change(view, move |s| s.external_links = target)));
    let title = words.settings_external();
    let control = segmented(
        &view.look.on_panel(),
        title.clone(),
        targets,
        chosen.unwrap_or_default(),
    );
    setting(view, title, Some(words.settings_external_hint()), control)
}
