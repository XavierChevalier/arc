//! Saved passwords: the list, a new one on demand, and how they are kept.

mod keeping;
mod list;
mod maker;
mod passphrase;
mod secret;
mod trouble;

use super::parts::{page, switch_row};
use crate::Element;
use crate::library::parts::search_field;
use crate::view::View;
use solstice_application::features::passwords::PasswordCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_application::ports::storage::VaultState;
use solstice_ui::controls::{ButtonLook, button, icon_button, with_icon};
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>) -> Element {
    let groups = match &view.state.vault.state {
        VaultState::Ready => ready(view),
        VaultState::Locked => vec![trouble::locked(view)],
        VaultState::NoKeychain => vec![trouble::no_keychain(view)],
        VaultState::KeyLost => vec![trouble::key_lost(view)],
        VaultState::Unreadable(error) => vec![trouble::unreadable(view, error)],
    };
    page(view, SettingsSection::Passwords, tools(view), groups)
}

fn tools(view: &View<'_>) -> Vec<Element> {
    let vault = &view.state.vault;
    let words = view.words;
    let tokens = view.tokens();
    if vault.state != VaultState::Ready {
        return Vec::new();
    }
    let search = (!vault.credentials.is_empty()).then(|| {
        search_field(view, words.vault_search(), &vault.query, |query| {
            PasswordCommand::Search(query).into()
        })
    });
    let make = button(tokens, ButtonLook::Plain, words.vault_new())
        .on_click(PasswordCommand::Generate.into());
    let lock = vault.has_passphrase.then(|| {
        icon_button(tokens, "lock", words.vault_lock())
            .key("lock")
            .on_click(PasswordCommand::Lock.into())
            .presence(Presence::fade().scale(0.8), motion::ROWS)
    });
    let make = with_icon(tokens, make, "sparkle").key("make");
    search.into_iter().chain([make]).chain(lock).collect()
}

fn ready(view: &View<'_>) -> Vec<Element> {
    let mut groups = Vec::new();
    groups.extend(maker::view(view));
    groups.extend(list::view(view));
    groups.push(keeping::view(view));
    groups.extend(list::never_saved(view));
    groups
}

/// Whether Solstice speaks of passwords at all when the user signs in.
fn offer(view: &View<'_>) -> Element {
    let words = view.words;
    let is_offered = view.state.settings.offer_to_save_passwords;
    switch_row(
        view,
        words.vault_offer(),
        words.vault_offer_note(),
        is_offered,
        super::parts::change(view, |s| {
            s.offer_to_save_passwords = !s.offer_to_save_passwords;
        }),
    )
}
