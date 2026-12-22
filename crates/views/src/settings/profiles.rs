//! The identities: their names, the spaces that use them, when their unused tabs are put away.

use super::general::archive_delay;
use super::parts::{Field, Group, form, line, words};
use crate::Element;
use crate::view::View;
use solstice_application::features::settings::{ProfileForm, SettingsCommand};
use solstice_application::features::spaces::ProfileCommand;
use solstice_domain::ids::ProfileId;
use solstice_domain::workspace::Profile;
use solstice_ui::controls::{ButtonLook, button, icon_button, with_icon};
use solstice_ui::prelude::*;

pub(super) fn group(view: &View<'_>) -> Group {
    let texts = view.words;
    let tokens = &view.look.on_panel();
    let form = view.state.settings_form.profile.as_ref();
    let is_new = |form: &&ProfileForm| form.replacing.is_none();
    let create = button(tokens, ButtonLook::Plain, texts.settings_new_profile())
        .on_click(SettingsCommand::EditProfile(None).into())
        .disabled(form.is_some_and(|form| is_new(&form)));
    let profiles = view.state.workspace.profiles().iter();
    let rows = profiles.map(|profile| {
        let changed = form.filter(|form| form.replacing == Some(profile.id));
        match changed {
            Some(form) => name_form(view, form).key(("renamed", profile.id.0)),
            None => row_of(view, profile),
        }
    });
    Group::new(texts.settings_profiles())
        .hint(texts.settings_profiles_hint())
        .tool(with_icon(tokens, create, "plus"))
        .rows(rows)
        .rows(
            form.filter(is_new)
                .map(|form| name_form(view, form).key("new")),
        )
}

fn row_of(view: &View<'_>, profile: &Profile) -> Element {
    let tokens = &view.look.on_panel();
    let texts = view.words;
    let users = users(view, profile.id);
    let hint = if users.is_empty() {
        texts.settings_profile_unused()
    } else {
        texts.settings_profile_used_by(&users)
    };
    let rename = icon_button(tokens, "edit", texts.settings_rename_profile(&profile.name))
        .on_click(SettingsCommand::EditProfile(Some(profile.id)).into());
    let delay = archive_delay(
        view,
        texts.settings_profile_archive(&profile.name),
        profile,
    );
    let person = row()
        .square(34.0)
        .shrink(0.0)
        .centered()
        .radius(17.0)
        .fill(tokens.colors.surface)
        .color(tokens.colors.text_muted)
        .child(icon("user").square(18.0))
        .decorative();
    let told = row()
        .grow(1.0)
        .basis(220.0)
        .gap(12.0)
        .child(person)
        .child(words(tokens, profile.name.clone().into(), Some(hint)).fill_space());
    let controls = row()
        .shrink(0.0)
        .gap(2.0)
        .child(delay.margin_right(6.0))
        .child(rename)
        .child(delete(view, profile, !users.is_empty()));
    line()
        .key(("profile", profile.id.0))
        .wrap()
        .child(told)
        .child(controls)
        .presence(Presence::fade().collapse(), motion::ROWS)
}

/// Out of reach while a space uses the profile, and says why.
fn delete(view: &View<'_>, profile: &Profile, is_used: bool) -> Element {
    let name = view.words.settings_delete_profile(&profile.name);
    let button = icon_button(&view.look.on_panel(), "trash", name)
        .on_click(ProfileCommand::Delete(profile.id).into())
        .disabled(is_used);
    if !is_used {
        return button;
    }
    let why = view.words.settings_profile_in_use();
    button.tooltip(why.clone()).description(why)
}

/// "Home, Work".
fn users(view: &View<'_>, profile: ProfileId) -> String {
    let spaces = view.state.workspace.spaces().iter();
    let names = spaces
        .filter(|space| space.profile == profile)
        .map(|space| space.name.as_str());
    names.collect::<Vec<_>>().join(", ")
}

fn name_form(view: &View<'_>, open: &ProfileForm) -> Element {
    let tokens = &view.look.on_panel();
    let texts = view.words;
    let input = text_field(open.name.clone())
        .placeholder(texts.settings_profile_name_example())
        .select_all_on_focus()
        .on_change(|name| SettingsCommand::DraftProfile(name).into())
        .on_submit(|_| SettingsCommand::SaveProfile.into())
        .on_cancel(SettingsCommand::CancelProfile.into());
    let field = Field {
        label: texts.settings_profile_name(),
        hint: None,
        problem: None,
        input,
    };
    let save = match open.replacing {
        Some(_) => texts.settings_save(),
        None => texts.settings_add(),
    };
    let is_blank = open.name.trim().is_empty();
    let buttons = [
        button(tokens, ButtonLook::Quiet, texts.settings_cancel())
            .on_click(SettingsCommand::CancelProfile.into()),
        button(tokens, ButtonLook::Primary, save)
            .on_click(SettingsCommand::SaveProfile.into())
            .disabled(is_blank),
    ];
    form([field.first(view)], buttons)
}
