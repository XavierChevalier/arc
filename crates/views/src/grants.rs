//! An answer given to a site, which can be changed or taken back: in the panel of the site, and
//! among those of every site in the settings.

use crate::Element;
use crate::prompts::pictogram;
use crate::stage::lettering;
use crate::view::View;
use solstice_application::features::permissions::SiteCommand;
use solstice_domain::permissions::{PermissionDecision, PermissionGrant};
use solstice_ui::controls::select;
use solstice_ui::motion;
use solstice_ui::prelude::*;
use std::borrow::Cow;

/// Side of the picture of a permission. Every line of the panel of a site starts with one of this
/// size: their words line up.
pub(crate) const PICTO: f32 = 18.0;

/// What was asked, then the answer. `label` names the choice for who does not see its line.
pub(crate) fn line(
    view: &View<'_>,
    grant: &PermissionGrant,
    label: impl Into<Cow<'static, str>>,
) -> Element {
    let tokens = &view.look.on_panel();
    let words = view.words;
    let answers = [
        (words.site_ask(), None),
        (words.site_allow(), Some(PermissionDecision::Allow)),
        (words.site_deny(), Some(PermissionDecision::Deny)),
    ];
    let chosen = answers.iter().position(|(_, d)| *d == Some(grant.decision));
    let choices = answers.map(|(words, decision)| {
        let command = SiteCommand::SetPermission {
            profile: grant.profile,
            origin: grant.origin.clone(),
            permission: grant.permission,
            decision,
        };
        (words, command.into())
    });
    let picto = icon(pictogram(grant.permission)).square(PICTO).decorative();
    let name = words.permission_name(grant.permission);
    row()
        .key(format!("{:?}", grant.permission))
        .align(Align::Center)
        .gap(10.0)
        .presence(Presence::fade().collapse(), motion::ROWS)
        .child(picto.color(tokens.colors.text_muted))
        .child(lettering::body(tokens, name).fill_space())
        .child(select(tokens, label, choices, chosen, "").shrink(0.0))
}
