//! The vault: what opens it, and what is said when it stays shut.

use super::*;
use solstice_application::ports::storage::{StorageError, VaultError};

const PASSPHRASE: &str = "seven boats at dawn";

fn passphrase() -> Query {
    role(Role::TextInput).named("Passphrase")
}

fn locked() -> Screen {
    screen(section(VaultState::Locked, false))
}

#[test]
fn a_locked_vault_opens_with_a_passphrase_typed_at_once() {
    let mut screen = locked();
    assert!(!screen.exists(row("bank.example")));
    screen.type_text(PASSPHRASE);
    assert!(!screen.dump().contains(PASSPHRASE), "{}", screen.dump());
    screen.press_key(Key::Enter);
    let unlock = PasswordCommand::Unlock(Secret::new(PASSPHRASE));
    assert_eq!(sent(&screen), [unlock.into()]);
}

#[test]
fn a_wrong_passphrase_is_explained_and_can_be_corrected() {
    let mut screen = locked();
    screen.type_text("seven boats at dusk");
    screen.click(button("Unlock"));
    screen.set(|browser| browser.storage(StorageEvent::VaultRefused(VaultError::WrongPassphrase)));
    assert!(screen.exists(label("This is not the right passphrase.")));
    screen.click(button("Show what is typed"));
    let typed = screen.find(passphrase()).value;
    assert_eq!(typed.as_deref(), Some("seven boats at dusk"));
}

#[test]
fn a_forgotten_passphrase_leads_to_erasing_everything_after_a_question() {
    let mut screen = locked();
    screen.click(button("Forgotten? Erase everything…"));
    assert_eq!(sent(&screen), [PasswordCommand::Reset.into()]);
    assert!(screen.exists(role(Role::Dialog)));
}

#[test]
fn only_a_vault_with_a_passphrase_has_a_lock() {
    let mut browser = list();
    assert!(!screen(list()).exists(button("Lock")));
    let known = browser.state().vault.credentials.clone();
    vault_is(&mut browser, VaultState::Locked, known.clone());
    vault_is(&mut browser, VaultState::Ready, known);
    let mut screen = screen(browser);
    screen.click(button("Lock"));
    assert_eq!(sent(&screen), [PasswordCommand::Lock.into()]);
}

#[test]
fn a_passphrase_is_chosen_among_the_settings() {
    let mut screen = screen(list());
    screen.click(button("Use a passphrase…"));
    screen.settle();
    screen.type_text("short");
    screen.click(button("Protect my passwords"));
    let short = PasswordCommand::SetPassphrase(Secret::new("short"));
    assert_eq!(screen.take_messages().last(), Some(&short.into()));
    screen.set(|browser| browser.storage(StorageEvent::VaultRefused(VaultError::WeakPassphrase)));
    let problem = label("At least 8 characters. A few words do very well.");
    assert!(screen.exists(problem));
    screen.press_key(Key::Escape);
    screen.settle();
    assert!(!screen.exists(passphrase()));
}

#[test]
fn without_a_keychain_an_empty_vault_can_have_a_passphrase() {
    let mut screen = screen(section(VaultState::NoKeychain, true));
    screen.click(button("Use a passphrase…"));
    screen.settle();
    screen.type_text(PASSPHRASE);
    screen.press_key(Key::Enter);
    let protect = PasswordCommand::SetPassphrase(Secret::new(PASSPHRASE));
    assert_eq!(sent(&screen).last(), Some(&protect.into()));
}

#[test]
fn without_a_keychain_passwords_wait_for_it() {
    let mut screen = screen(section(VaultState::NoKeychain, false));
    assert!(!screen.exists(button("Use a passphrase…")));
    screen.click(button("Try again"));
    assert_eq!(sent(&screen), [PasswordCommand::TryAgain.into()]);
}

#[test]
fn a_vault_whose_key_is_gone_can_only_start_afresh() {
    let mut screen = screen(section(VaultState::KeyLost, false));
    screen.click(button("Erase and start afresh…"));
    assert_eq!(sent(&screen), [PasswordCommand::Reset.into()]);
}

fn unreadable(error: StorageError) -> Browser {
    section(VaultState::Unreadable(error), true)
}

fn damaged() -> Browser {
    unreadable(StorageError::Damaged("passwords.db".into()))
}

/// Whoever trusted the keychain never chose one.
#[test]
fn a_vault_that_cannot_be_opened_says_why_and_asks_for_no_passphrase() {
    let name = || "passwords.db".to_owned();
    let reasons = [
        (StorageError::Damaged(name()), "“passwords.db” is damaged"),
        (StorageError::TooRecent(name()), "newer version of Solstice"),
        (
            StorageError::AccessDenied(name()),
            "who may read and change",
        ),
        (StorageError::DiskFull, "Make some room"),
        (
            StorageError::Failed("it is on fire".into()),
            "it is on fire",
        ),
    ];
    for (error, words) in reasons {
        let screen = screen(unreadable(error));
        assert!(screen.exists("Your passwords cannot be opened"), "{words}");
        assert!(screen.dump().contains(words), "{}", screen.dump());
        assert!(!screen.exists(passphrase()), "{words}");
    }
}

#[test]
fn a_vault_that_cannot_be_opened_can_be_tried_again() {
    let mut screen = screen(damaged());
    screen.click(button("Try again"));
    assert_eq!(sent(&screen), [PasswordCommand::TryAgain.into()]);
}

#[test]
fn a_vault_that_cannot_be_opened_can_start_afresh_once_the_user_knows_what_becomes_of_the_file() {
    let mut screen = screen(damaged());
    screen.click(button("Start afresh…"));
    assert!(screen.exists(role(Role::Dialog).named("Start without your passwords?")));
    assert!(screen.dump().contains("kept under another name"));
    screen.click(button("Start afresh"));
    let sent = sent(&screen);
    assert_eq!(
        sent,
        [PasswordCommand::Reset.into(), Command::Confirm(true)]
    );
}

/// The new file would not fit on it.
#[test]
fn on_a_full_disk_there_is_no_starting_afresh() {
    let screen = screen(unreadable(StorageError::DiskFull));
    assert!(screen.exists(button("Try again")));
    assert!(!screen.exists(button("Start afresh…")));
}

#[test]
fn a_vault_that_cannot_be_opened_looks_like_its_reference() {
    let mut browser = damaged();
    in_french(&mut browser);
    assert_golden("screens/passwords-unreadable", &section_of_card(browser));
}
