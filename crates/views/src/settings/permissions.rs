//! What every site was answered when it asked for something. The panel of a site only knows the
//! page on screen: neither the sites shown inside it, nor those that were left.

use super::parts::{Group, line};
use super::privacy::remark;
use crate::library::parts::{SiteIcon, body, detail, origin_name};
use crate::view::View;
use crate::{Element, grants};
use solstice_application::features::permissions::SiteCommand;
use solstice_domain::permissions::PermissionGrant;
use solstice_domain::workspace::Profile;
use solstice_ui::controls::icon_button;
use solstice_ui::prelude::*;

const ICON: f32 = 20.0;
/// Between the icon of a site and its name. The pictures of its permissions stand under the name.
const GAP: f32 = 10.0;

/// Those of the window: a private one has its own, which leave with it.
pub(super) fn group(view: &View<'_>) -> Element {
    let words = view.words;
    let profiles = view.state.workspace_of(view.window).profiles();
    let several = profiles.len() > 1;
    let mut sites = Vec::new();
    for profile in profiles {
        let given: Vec<_> = view.state.grants.for_profile(profile.id).collect();
        // They are kept site by site.
        let by_site = given.chunk_by(|one, next| one.origin == next.origin);
        sites.extend(by_site.map(|grants| site(view, profile, several, grants)));
    }
    let group = Group::new(words.settings_permissions()).hint(words.settings_permissions_hint());
    if sites.is_empty() {
        let nothing = remark(view, words.settings_no_permission()).key("nothing");
        return group.row(nothing).element(view);
    }
    group.rows(sites).element(view).role(Role::List)
}

fn site(view: &View<'_>, profile: &Profile, several: bool, grants: &[&PermissionGrant]) -> Element {
    let tokens = &view.look.on_panel();
    let words = view.words;
    let origin = grants.first().map_or("", |grant| grant.origin.as_str());
    let name = origin_name(origin);
    let forget = SiteCommand::ResetPermissions {
        profile: profile.id,
        origin: origin.into(),
    };
    let forget =
        icon_button(tokens, "close", words.settings_forget_answers(&name)).on_click(forget.into());
    let whose = several.then(|| detail(tokens, profile.name.clone()).truncate());
    let names = column()
        .fill_space()
        .min_width(0.0)
        .child(body(tokens, name.clone()).weight(500).truncate())
        .children(whose);
    let head = row()
        .align(Align::Center)
        .gap(GAP)
        .child(SiteIcon::new(view, None, origin).element(ICON))
        .child(names)
        .child(forget);
    let answers = grants.iter().map(|grant| {
        let permission = words.permission_name(grant.permission);
        let label = words.settings_permission_of(&name, &permission);
        grants::line(view, grant, label).padding_left(ICON + GAP)
    });
    let label = if several {
        format!("{name}, {}", profile.name)
    } else {
        name.clone()
    };
    line()
        .key(("answers", format!("{}/{origin}", profile.id.0)))
        .role(Role::ListItem)
        .label(label)
        .direction(Direction::Column)
        .align(Align::Stretch)
        .gap(6.0)
        .child(head)
        .children(answers)
        .presence(Presence::fade().collapse(), motion::ROWS)
}
