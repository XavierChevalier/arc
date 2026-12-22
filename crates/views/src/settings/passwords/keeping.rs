//! How passwords are kept, and how to be rid of them.

use super::{offer, passphrase};
use crate::Element;
use crate::settings::parts::{Group, setting};
use crate::view::View;
use solstice_application::features::passwords::PasswordCommand;
use solstice_ui::controls::{ButtonLook, button};

pub(super) fn view(view: &View<'_>) -> Element {
    let vault = &view.state.vault;
    let words = view.words;
    let tokens = &view.look.on_panel();
    let (note, change) = if vault.has_passphrase {
        (words.vault_by_passphrase(), words.vault_change_passphrase())
    } else {
        (words.vault_by_keychain(), words.vault_use_passphrase())
    };
    let is_choosing = vault.passphrase.is_choosing;
    let change = button(tokens, ButtonLook::Plain, change)
        .disabled(is_choosing)
        .on_click(PasswordCommand::ChoosePassphrase.into());
    let encrypted = setting(view, words.vault_encrypted(), Some(note), change).key("encrypted");
    let form = is_choosing.then(|| passphrase::choose(view));
    let erase = (!vault.credentials.is_empty()).then(|| {
        let action = button(tokens, ButtonLook::Plain, words.vault_erase_action())
            .on_click(PasswordCommand::Reset.into());
        let note = Some(words.vault_erase_note());
        setting(view, words.vault_erase(), note, action).key("erase")
    });
    Group::new(words.vault_kept())
        .row(offer(view).key("offer"))
        .row(encrypted)
        .rows(form)
        .rows(erase)
        .element(view)
        .key("keeping")
}
