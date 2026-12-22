//! The answers given to a site, each of which can be changed or forgotten.

use super::{PICTO, Site};
use crate::Element;
use crate::prompts::pictogram;
use crate::stage::lettering;
use crate::view::View;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::ports::engine::StorageKind;
use solstice_domain::permissions::{PermissionDecision, PermissionGrant};
use solstice_ui::controls::{ButtonLook, button, select, separator};
use solstice_ui::motion;
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>, site: &Site) -> Option<Element> {
    let origin = site.origin.as_deref()?;
    site.host.as_ref()?;
    // Those of the page: a mini window may be in a space of another profile.
    let (StorageKind::Persistent(profile) | StorageKind::Ephemeral(profile)) =
        view.state.page(site.tab)?.storage;
    let grants: Vec<_> = view.state.grants.for_origin(profile, origin).collect();
    let tokens = view.tokens();
    let words = view.words;
    let heading = lettering::label(tokens, words.site_permissions()).heading(2);
    let nothing = grants.is_empty().then(|| {
        let nothing = lettering::muted(tokens, words.site_no_permission());
        nothing.padding_x(8.0).padding_bottom(6.0)
    });
    let forget = (!grants.is_empty()).then(|| {
        let forget = SiteCommand::ResetPermissions(origin.into());
        button(tokens, ButtonLook::Quiet, words.site_reset_permissions())
            .color(tokens.colors.text_muted)
            .padding_x(8.0)
            .align_self(Align::Start)
            .on_click(forget.into())
    });
    let list = column()
        .gap(4.0)
        .child(separator(tokens))
        .child(heading.padding_x(8.0).padding_top(6.0))
        .children(nothing)
        .children(grants.into_iter().map(|grant| line(view, grant)))
        .children(forget);
    Some(list)
}

fn line(view: &View<'_>, grant: &PermissionGrant) -> Element {
    let tokens = &view.look.on_panel();
    let words = view.words;
    let name = words.permission_name(grant.permission);
    let answers = [
        (words.site_ask(), None),
        (words.site_allow(), Some(PermissionDecision::Allow)),
        (words.site_deny(), Some(PermissionDecision::Deny)),
    ];
    let chosen = answers.iter().position(|(_, d)| *d == Some(grant.decision));
    let choices = answers.map(|(words, decision)| {
        let command = SiteCommand::SetPermission {
            origin: grant.origin.clone(),
            permission: grant.permission,
            decision,
        };
        (words, command.into())
    });
    let picto = icon(pictogram(grant.permission)).square(PICTO).decorative();
    row()
        .key(format!("{:?}", grant.permission))
        .align(Align::Center)
        .gap(10.0)
        .padding_x(8.0)
        .presence(Presence::fade().collapse(), motion::ROWS)
        .child(picto.color(tokens.colors.text_muted))
        .child(lettering::body(tokens, name.clone()).fill_space())
        .child(select(tokens, name, choices, chosen, "").shrink(0.0))
}
