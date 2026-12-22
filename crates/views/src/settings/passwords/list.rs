//! What is saved, and for which sites nothing ever is.

use super::secret;
use crate::Element;
use crate::library::parts::{SiteIcon, body, detail, empty, on_demand, origin_name};
use crate::settings::parts::{Group, Words, line};
use crate::view::View;
use solstice_application::features::passwords::PasswordCommand;
use solstice_domain::credentials::{CredentialSummary, NeverSaveSite};
use solstice_domain::omnibox::match_text;
use solstice_domain::workspace::Profile;
use solstice_ui::controls::{ButtonLook, button, icon_button};
use solstice_ui::prelude::*;

/// One group for each profile that has passwords; the words that say there are none otherwise.
pub(super) fn view(view: &View<'_>) -> Vec<Element> {
    let vault = &view.state.vault;
    let words = view.words;
    let profiles = view.state.workspace.profiles();
    let groups: Vec<_> = profiles
        .iter()
        .filter_map(|profile| of_profile(view, profile, profiles.len() > 1))
        .collect();
    if !groups.is_empty() {
        return groups;
    }
    let nothing = if vault.credentials.is_empty() {
        empty(
            view,
            "key",
            words.vault_is_empty(),
            words.vault_empty_note(),
        )
    } else {
        let query = vault.query.trim().to_owned();
        let title = words.vault_not_found(&query);
        empty(view, "search", title, words.vault_not_found_note()).key("not-found")
    };
    // The rest of the settings comes right under it.
    let nothing = nothing.grow(0.0).basis(Length::Auto).shrink(0.0);
    vec![nothing.padding_top(36.0).padding_bottom(20.0)]
}

fn of_profile(view: &View<'_>, profile: &Profile, is_named: bool) -> Option<Element> {
    let vault = &view.state.vault;
    let mut found: Vec<_> = vault
        .of_profile(profile.id)
        .map(|credential| (origin_name(&credential.origin), credential))
        .filter(|(site, credential)| answers(&vault.query, site, credential))
        .collect();
    found.sort_by(|(site, one), (other_site, other)| {
        (site, &one.username).cmp(&(other_site, &other.username))
    });
    let heading = if is_named {
        profile.name.clone().into()
    } else {
        view.words.vault_saved()
    };
    let rows = found
        .iter()
        .map(|(site, credential)| saved(view, site, credential));
    let group = Group::new(heading).rows(rows).element(view);
    (!found.is_empty()).then(|| group.role(Role::List).key(("profile", profile.id.0)))
}

fn answers(query: &str, site: &str, credential: &CredentialSummary) -> bool {
    let text = format!("{site} {}", credential.username);
    query.trim().is_empty() || match_text(query, &text).is_some()
}

fn saved(view: &View<'_>, site: &str, credential: &CredentialSummary) -> Element {
    let tokens = &view.look.on_panel();
    let vault = &view.state.vault;
    let id = credential.id;
    let shown = vault.revealed.as_ref().filter(|(shown, _)| *shown == id);
    let user: Words = if credential.username.is_empty() {
        view.words.vault_no_name()
    } else {
        credential.username.clone().into()
    };
    let names = column()
        .fill_space()
        .min_width(0.0)
        .gap(1.0)
        .child(body(tokens, site.to_owned()).weight(500).truncate())
        .child(detail(tokens, user.clone()).truncate());
    let head = line()
        .gap_x(12.0)
        .child(SiteIcon::new(view, None, &credential.origin).element(28.0))
        .child(names)
        .child(controls(view, credential, shown.is_some()));
    let password = shown.map(|(_, password)| {
        row()
            .key("password")
            .label(view.words.vault_password_of(site))
            .role(Role::Group)
            .margin_left(51.0)
            .margin_right(11.0)
            .margin_bottom(11.0)
            .child(password_and_note(
                view,
                secret::characters(tokens, password),
            ))
            .presence(Presence::fade().collapse(), motion::ROWS)
    });
    column()
        .key(("saved", id.0))
        .role(Role::ListItem)
        .label(view.words.vault_password_of(site))
        .description(user)
        .hover_group()
        .child(head)
        .children(password)
        .glide(motion::ROWS)
        .presence(Presence::fade().collapse(), motion::ROWS)
}

fn password_and_note(view: &View<'_>, password: Element) -> Element {
    column()
        .fill_space()
        .min_width(0.0)
        .gap(2.0)
        .child(password)
        .child(detail(view.tokens(), view.words.vault_hides_soon()))
}

fn controls(view: &View<'_>, credential: &CredentialSummary, is_shown: bool) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let id = credential.id;
    let (picto, name, look) = if is_shown {
        ("eye-off", words.vault_hide(), PasswordCommand::Hide)
    } else {
        ("eye", words.vault_reveal(), PasswordCommand::Reveal(id))
    };
    let look = icon_button(tokens, picto, name).on_click(look.into());
    let copy =
        icon_button(tokens, "copy", words.vault_copy()).on_click(PasswordCommand::Copy(id).into());
    let delete = icon_button(tokens, "trash", words.vault_delete())
        .on_click(PasswordCommand::Delete(id).into());
    row()
        .shrink(0.0)
        .gap(2.0)
        .child(on_demand(tokens, delete))
        .child(copy)
        .child(look)
}

/// The sites where the user answered "never".
pub(super) fn never_saved(view: &View<'_>) -> Option<Element> {
    let sites = &view.state.never_save;
    let mut rows = Vec::new();
    for profile in view.state.workspace.profiles() {
        let origins = sites.for_profile(profile.id);
        rows.extend(origins.map(|origin| {
            let profile = profile.id;
            let origin = origin.to_owned();
            refused(view, &NeverSaveSite { profile, origin })
        }));
    }
    if rows.is_empty() {
        return None;
    }
    let group = Group::new(view.words.vault_never_saved()).rows(rows);
    Some(group.element(view).key("never"))
}

fn refused(view: &View<'_>, site: &NeverSaveSite) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let name = origin_name(&site.origin);
    let key = ("never", format!("{}/{}", site.profile.0, site.origin));
    let again = button(tokens, ButtonLook::Quiet, words.vault_offer_again())
        .label(words.vault_offer_again_for(&name))
        .on_click(PasswordCommand::AllowSaving(site.clone()).into());
    line()
        .key(key)
        .gap_x(12.0)
        .child(SiteIcon::new(view, None, &site.origin).element(28.0))
        .child(body(tokens, name).weight(500).truncate().fill_space())
        .child(again)
        .glide(motion::ROWS)
        .presence(Presence::fade().collapse(), motion::ROWS)
}
