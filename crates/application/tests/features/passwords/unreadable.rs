//! A vault whose file cannot be opened: damaged, too recent, out of reach.

use super::*;
use solstice_application::command::Command;
use solstice_application::features::toasts::{Message, Offer, Problem};
use solstice_application::ports::storage::StorageError;
use solstice_application::state::{Overlay, Question};

fn damaged() -> StorageError {
    StorageError::Damaged("passwords.db".into())
}

fn unreadable() -> VaultState {
    VaultState::Unreadable(damaged())
}

/// Nobody knows what it holds.
fn becomes_unreadable(browser: &mut Browser) {
    vault_is(browser, unreadable(), Vec::new());
}

fn messages(browser: &Browser) -> Vec<Message> {
    let toasts = browser.window().toasts.iter();
    toasts.map(|toast| toast.message.clone()).collect()
}

/// The user signs in as Grace and wants the password kept.
fn keep_grace(browser: &mut Browser, tab: TabId) {
    submit(browser, tab, "grace", SECRET);
    answer(browser, tab, Answer::Accept);
}

#[test]
fn a_vault_that_cannot_be_opened_is_a_problem_that_leads_to_the_settings() {
    let mut browser = Browser::new();
    becomes_unreadable(&mut browser);
    let toast = &browser.window().toasts[0];
    let problem = Message::Problem(Problem::VaultOnDisk(damaged()));
    assert_eq!(toast.message, problem);
    assert_eq!(
        toast.offer.as_ref().map(|(offer, _)| *offer),
        Some(Offer::Show)
    );
}

#[test]
fn no_password_is_offered_to_a_vault_that_cannot_be_opened() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    becomes_unreadable(&mut browser);
    submit(&mut browser, tab, "grace", SECRET);
    assert_eq!(offer(&browser, tab), None);
}

#[test]
fn a_password_sent_to_a_vault_that_does_not_open_is_not_said_to_be_saved() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    keep_grace(&mut browser, tab);
    becomes_unreadable(&mut browser);
    assert!(!messages(&browser).contains(&Message::PasswordSaved));
}

/// The question may have been on screen for a while.
#[test]
fn a_password_to_keep_waits_for_a_vault_that_opens_again() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    submit(&mut browser, tab, "grace", SECRET);
    becomes_unreadable(&mut browser);
    browser.take_effects();
    let expected = new_password(&browser, "grace", SECRET);
    answer(&mut browser, tab, Answer::Accept);
    assert_eq!(vault_requests(&mut browser), []);
    vault_is(&mut browser, VaultState::Ready, Vec::new());
    let requests = vault_requests(&mut browser);
    assert_eq!(requests, [VaultRequest::Store(expected)]);
}

#[test]
fn starting_afresh_takes_a_confirmation_of_its_own() {
    let mut browser = Browser::new();
    becomes_unreadable(&mut browser);
    browser.take_effects();
    browser.send(PasswordCommand::Reset);
    assert_eq!(vault_requests(&mut browser), []);
    let Some(Overlay::Confirm(confirmation)) = &browser.window().overlay else {
        panic!("a confirmation");
    };
    assert_eq!(confirmation.question, Question::SetPasswordsAside);
    browser.send(Command::Confirm(true));
    assert_eq!(vault_requests(&mut browser), [VaultRequest::Reset]);
}

#[test]
fn a_vault_that_started_afresh_has_no_passphrase() {
    for shut in [VaultState::Locked, unreadable()] {
        let mut browser = Browser::new();
        vault_is(&mut browser, VaultState::Locked, Vec::new());
        vault_is(&mut browser, shut.clone(), Vec::new());
        browser.send(PasswordCommand::ResetAnyway);
        vault_is(&mut browser, VaultState::Ready, Vec::new());
        assert!(!browser.state().vault.has_passphrase, "{shut:?}");
    }
}

/// For instance a file that another program held for a while.
#[test]
fn a_vault_that_opens_again_still_has_its_passphrase() {
    let mut browser = Browser::new();
    vault_is(&mut browser, VaultState::Locked, Vec::new());
    vault_is(&mut browser, VaultState::Ready, Vec::new());
    becomes_unreadable(&mut browser);
    vault_is(&mut browser, VaultState::Ready, Vec::new());
    assert!(browser.state().vault.has_passphrase);
}
