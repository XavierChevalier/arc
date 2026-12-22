//! The vault does not open: why, and what to do about it.

use super::passphrase;
use crate::Element;
use crate::library::parts::empty;
use crate::settings::parts::Words;
use crate::view::View;
use solstice_application::features::passwords::PasswordCommand;
use solstice_application::ports::storage::StorageError;
use solstice_ui::controls::{ButtonLook, button};
use solstice_ui::prelude::*;

pub(super) fn locked(view: &View<'_>) -> Element {
    let words = view.words;
    let forgotten = button(view.tokens(), ButtonLook::Quiet, words.vault_forgotten())
        .on_click(PasswordCommand::Reset.into());
    notice(
        view,
        "lock",
        words.vault_locked(),
        words.vault_locked_note(),
    )
    .child(passphrase::unlock(view))
    .child(forgotten.margin_top(-8.0))
}

/// While the vault is empty a passphrase can stand in for the keychain. Later it cannot: the key
/// is in there.
pub(super) fn no_keychain(view: &View<'_>) -> Element {
    let vault = &view.state.vault;
    let words = view.words;
    let is_empty = vault.credentials.is_empty();
    let note = if is_empty {
        words.vault_no_keychain_empty()
    } else {
        words.vault_no_keychain_full()
    };
    let notice = notice(view, "unplug", words.vault_no_keychain(), note);
    if vault.passphrase.is_choosing {
        return notice.child(passphrase::choose(view).max_width(420.0));
    }
    let replace = is_empty.then(|| {
        button(
            view.tokens(),
            ButtonLook::Primary,
            words.vault_use_passphrase(),
        )
        .key("replace")
        .on_click(PasswordCommand::ChoosePassphrase.into())
    });
    notice.child(actions(try_again(view), replace))
}

pub(super) fn key_lost(view: &View<'_>) -> Element {
    let words = view.words;
    let erase = start_over(view, words.vault_start_afresh());
    notice(
        view,
        "key",
        words.vault_key_lost(),
        words.vault_key_lost_note(),
    )
    .child(actions(try_again(view), Some(erase)))
}

/// Nobody knows what protects a vault that cannot be read: asking for a passphrase would send the
/// user looking for one that may never have existed.
pub(super) fn unreadable(view: &View<'_>, error: &StorageError) -> Element {
    let words = view.words;
    let note = match error {
        StorageError::Damaged(file) => words.vault_damaged(file),
        StorageError::TooRecent(file) => words.vault_too_recent(file),
        StorageError::AccessDenied(file) => words.vault_access_denied(file),
        StorageError::DiskFull => words.vault_disk_full(),
        StorageError::Failed(reason) => words.vault_disk_failed(reason),
    };
    // A new file would not fit on the disk either.
    let has_room = *error != StorageError::DiskFull;
    let leave = has_room.then(|| start_over(view, words.vault_leave_file()));
    notice(view, "warning", words.vault_unreadable(), note).child(actions(try_again(view), leave))
}

fn start_over(view: &View<'_>, label: Words) -> Element {
    button(view.tokens(), ButtonLook::Danger, label)
        .key("afresh")
        .on_click(PasswordCommand::Reset.into())
}

fn notice(view: &View<'_>, picto: &'static str, title: Words, note: Words) -> Element {
    // Higher than the middle: the form comes under it.
    empty(view, picto, title, note)
        .key(picto)
        .padding_top(56.0)
        .padding_bottom(28.0)
}

fn try_again(view: &View<'_>) -> Element {
    button(
        view.tokens(),
        ButtonLook::Plain,
        view.words.vault_try_again(),
    )
    .key("again")
    .on_click(PasswordCommand::TryAgain.into())
}

fn actions(first: Element, second: Option<Element>) -> Element {
    row().gap(8.0).child(first).children(second)
}
