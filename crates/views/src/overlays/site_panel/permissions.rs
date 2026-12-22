//! The answers given to a site, each of which can be changed or forgotten.

use super::Site;
use crate::stage::lettering;
use crate::view::View;
use crate::{Element, grants};
use solstice_application::features::permissions::SiteCommand;
use solstice_application::ports::engine::StorageKind;
use solstice_ui::controls::{ButtonLook, button, separator};
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>, site: &Site) -> Option<Element> {
    let origin = site.origin.as_deref()?;
    site.host.as_ref()?;
    // Those of the page: a mini window may be in a space of another profile.
    let (StorageKind::Persistent(profile) | StorageKind::Ephemeral(profile)) =
        view.state.page(site.tab)?.storage;
    let given: Vec<_> = view.state.grants.for_origin(profile, origin).collect();
    let tokens = view.tokens();
    let words = view.words;
    let heading = lettering::label(tokens, words.site_permissions()).heading(2);
    let nothing = given.is_empty().then(|| {
        let nothing = lettering::muted(tokens, words.site_no_permission());
        nothing.padding_x(8.0).padding_bottom(6.0)
    });
    let quiet = |words, command: SiteCommand| {
        button(tokens, ButtonLook::Quiet, words)
            .color(tokens.colors.text_muted)
            .padding_x(8.0)
            .on_click(command.into())
    };
    let forget = (!given.is_empty()).then(|| {
        let forget = SiteCommand::ResetPermissions {
            profile,
            origin: origin.into(),
        };
        quiet(words.site_reset_permissions(), forget)
    });
    // A site shown inside this one was answered under its own name.
    let others = quiet(words.site_every_answer(), SiteCommand::ReviewAnswers);
    let answers = given.into_iter().map(|grant| {
        let name = words.permission_name(grant.permission);
        grants::line(view, grant, name).padding_x(8.0)
    });
    let list = column()
        .gap(4.0)
        .child(separator(tokens))
        .child(heading.padding_x(8.0).padding_top(6.0))
        .children(nothing)
        .children(answers)
        .child(row().wrap().children(forget).child(others));
    Some(list)
}
