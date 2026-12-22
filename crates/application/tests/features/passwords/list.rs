//! The list of passwords in the settings, and the vault that holds them.

use super::*;
use solstice_application::command::Command;
use solstice_application::effect::{Effect, SystemRequest};
use solstice_application::features::passwords::{PassphraseForm, PassphraseProblem};
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::ports::storage::{RandomBytes, StorageError, VaultError};
use solstice_application::state::{Overlay, Question};
use solstice_domain::credentials::PasswordRecipe;
use solstice_domain::page::Disposition;
use solstice_domain::time::SECOND;

/// The list of passwords, on screen.
fn list() -> Browser {
    let mut browser = Browser::new();
    let known = [(ADA, "ada"), (CredentialId(2), "grace")];
    let known = known.map(|(id, name)| credential(&browser, id, BANK, name));
    vault_is(&mut browser, VaultState::Ready, known.to_vec());
    browser.send(TabCommand::Open {
        url: "solstice://settings/passwords".into(),
        disposition: Disposition::NewTab,
    });
    browser.take_effects();
    browser
}

fn shown(browser: &Browser) -> Option<(CredentialId, &str)> {
    let revealed = browser.state().vault.revealed.as_ref();
    revealed.map(|(id, password)| (*id, password.reveal()))
}

#[test]
fn a_password_shows_for_half_a_minute() {
    let mut browser = list();
    browser.send(PasswordCommand::Reveal(ADA));
    vault_gives(&mut browser);
    assert_eq!(shown(&browser), Some((ADA, SECRET)));
    browser.advance(29 * SECOND);
    assert!(shown(&browser).is_some());
    browser.advance(SECOND);
    assert_eq!(shown(&browser), None);
}

#[test]
fn a_password_hides_when_asked_and_when_another_one_shows() {
    let mut browser = list();
    browser.send(PasswordCommand::Reveal(ADA));
    vault_gives(&mut browser);
    browser.send(PasswordCommand::Reveal(CredentialId(2)));
    vault_gives(&mut browser);
    assert_eq!(shown(&browser), Some((CredentialId(2), SECRET)));
    browser.send(PasswordCommand::Hide);
    assert_eq!(shown(&browser), None);
}

#[test]
fn a_password_hides_when_its_page_is_left() {
    let mut browser = list();
    browser.send(PasswordCommand::Reveal(ADA));
    vault_gives(&mut browser);
    let page = browser.active_tab().unwrap();
    browser.open("https://news.example/");
    browser.activate(page);
    assert_eq!(shown(&browser), None);
}

#[test]
fn a_password_that_comes_after_its_page_was_left_stays_hidden() {
    let mut browser = list();
    browser.send(PasswordCommand::Reveal(ADA));
    let effects = browser.take_effects();
    let ask = effects.iter().find_map(|effect| match effect {
        Effect::Vault(VaultRequest::Reveal { ask, .. }) => Some(*ask),
        _ => None,
    });
    browser.open("https://news.example/");
    let credential = credential(&browser, ADA, BANK, "ada");
    browser.storage(StorageEvent::PasswordRevealed {
        ask: ask.unwrap(),
        credential,
        password: Secret::new(SECRET),
    });
    assert_eq!(shown(&browser), None);
}

#[test]
fn a_copied_password_is_marked_as_secret_for_the_clipboard() {
    let mut browser = list();
    browser.send(PasswordCommand::Copy(ADA));
    vault_gives(&mut browser);
    let requests = browser.take_system_requests();
    assert_eq!(requests, [SystemRequest::CopySecret(Secret::new(SECRET))]);
    assert_eq!(browser.window().toasts[0].message, Message::PasswordCopied);
    assert_eq!(shown(&browser), None);
}

/// Answers with the bytes 0, 7, 14…, and gives the number of bytes asked.
fn draw(browser: &mut Browser, given: usize) -> usize {
    let requests = vault_requests(browser);
    let [VaultRequest::DrawRandomBytes { ask, count }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    let bytes = (0..given).map(|index| u8::try_from(index * 7 % 256).unwrap());
    let bytes = RandomBytes::new(bytes.collect());
    let ask: AskId = *ask;
    browser.storage(StorageEvent::RandomBytesDrawn { ask, bytes });
    *count
}

#[test]
fn a_new_password_is_made_of_random_bytes_and_copied() {
    let mut browser = list();
    browser.send(PasswordCommand::Generate);
    let count = draw(&mut browser, 512);
    assert!(count >= 20, "{count} bytes cannot make a strong password");
    let made = browser.state().vault.generated.clone().unwrap();
    assert_eq!(made.reveal().chars().count(), 20);
    let requests = browser.take_system_requests();
    assert_eq!(requests, [SystemRequest::CopySecret(made)]);
    browser.advance(30 * SECOND);
    assert_eq!(browser.state().vault.generated, None);
}

#[test]
fn a_change_of_recipe_makes_the_password_on_screen_again_without_copying_it() {
    let mut browser = list();
    let short = PasswordRecipe {
        length: 12,
        symbols: false,
        ..PasswordRecipe::default()
    };
    browser.send(PasswordCommand::ChangeRecipe(short));
    assert_eq!(vault_requests(&mut browser), [], "nothing is on screen yet");
    browser.send(PasswordCommand::Generate);
    draw(&mut browser, 512);
    browser.take_effects();
    let shorter = PasswordRecipe {
        length: 10,
        ..short
    };
    browser.send(PasswordCommand::ChangeRecipe(shorter));
    draw(&mut browser, 512);
    let made = browser.state().vault.generated.clone().unwrap();
    assert_eq!(made.reveal().chars().count(), 10);
    assert!(made.reveal().chars().all(char::is_alphanumeric));
    assert!(browser.take_system_requests().is_empty());
    browser.send(PasswordCommand::CopyGenerated);
    let requests = browser.take_system_requests();
    assert_eq!(requests, [SystemRequest::CopySecret(made)]);
}

#[test]
fn too_few_random_bytes_make_no_password() {
    let mut browser = list();
    browser.send(PasswordCommand::Generate);
    draw(&mut browser, 3);
    assert_eq!(browser.state().vault.generated, None);
    assert!(browser.window().toasts[0].message.is_problem());
}

#[test]
fn a_wrong_passphrase_is_explained_until_the_right_one() {
    let mut browser = list();
    let known = browser.state().vault.credentials.clone();
    vault_is(&mut browser, VaultState::Locked, known.clone());
    assert!(browser.state().vault.has_passphrase);
    browser.take_effects();
    let passphrase = Secret::new("wrong one");
    browser.send(PasswordCommand::Unlock(passphrase.clone()));
    let requests = vault_requests(&mut browser);
    assert_eq!(requests, [VaultRequest::Unlock(passphrase)]);
    browser.storage(StorageEvent::VaultRefused(VaultError::WrongPassphrase));
    let problem = browser.state().vault.passphrase.problem;
    assert_eq!(problem, Some(PassphraseProblem::Wrong));
    vault_is(&mut browser, VaultState::Ready, known);
    assert_eq!(browser.state().vault.passphrase.problem, None);
}

#[test]
fn locking_hides_what_is_on_screen() {
    let mut browser = list();
    browser.send(PasswordCommand::Reveal(ADA));
    vault_gives(&mut browser);
    browser.take_effects();
    browser.send(PasswordCommand::Lock);
    assert_eq!(shown(&browser), None);
    assert_eq!(vault_requests(&mut browser), [VaultRequest::Lock]);
}

#[test]
fn only_a_vault_with_a_passphrase_can_be_locked() {
    let mut browser = list();
    assert!(!browser.state().vault.has_passphrase);
    let short = Secret::new("short");
    browser.send(PasswordCommand::SetPassphrase(short.clone()));
    let requests = vault_requests(&mut browser);
    assert_eq!(requests, [VaultRequest::SetPassphrase(short)]);
    browser.storage(StorageEvent::VaultRefused(VaultError::WeakPassphrase));
    let problem = browser.state().vault.passphrase.problem;
    assert_eq!(problem, Some(PassphraseProblem::TooShort));
    vault_is(&mut browser, VaultState::Ready, Vec::new());
    assert!(!browser.state().vault.has_passphrase);
    let long = Secret::new("a much longer one");
    browser.send(PasswordCommand::SetPassphrase(long));
    vault_is(&mut browser, VaultState::Ready, Vec::new());
    assert!(browser.state().vault.has_passphrase);
}

#[test]
fn erasing_everything_takes_a_confirmation() {
    let mut browser = list();
    browser.send(PasswordCommand::Reset);
    assert_eq!(vault_requests(&mut browser), []);
    let Some(Overlay::Confirm(confirmation)) = &browser.window().overlay else {
        panic!("a confirmation");
    };
    assert_eq!(confirmation.question, Question::ResetPasswords);
    browser.send(Command::Confirm(true));
    assert_eq!(vault_requests(&mut browser), [VaultRequest::Reset]);
}

#[test]
fn deleting_a_password_takes_a_confirmation() {
    let mut browser = list();
    browser.send(PasswordCommand::Delete(ADA));
    assert_eq!(vault_requests(&mut browser), []);
    let Some(Overlay::Confirm(confirmation)) = &browser.window().overlay else {
        panic!("a confirmation");
    };
    let origin = BANK.to_owned();
    assert_eq!(confirmation.question, Question::DeletePassword { origin });
    browser.send(Command::Confirm(true));
    assert_eq!(vault_requests(&mut browser), [VaultRequest::Delete(ADA)]);
}

#[test]
fn a_deleted_password_leaves_the_screen_with_its_row() {
    let mut browser = list();
    browser.send(PasswordCommand::Reveal(ADA));
    vault_gives(&mut browser);
    browser.take_effects();
    browser.send(PasswordCommand::Delete(ADA));
    browser.send(Command::Confirm(true));
    vault_is(&mut browser, VaultState::Ready, Vec::new());
    assert_eq!(shown(&browser), None);
}

#[test]
fn a_list_out_of_date_is_asked_again() {
    let mut browser = list();
    browser.storage(StorageEvent::VaultRefused(VaultError::NotFound));
    assert_eq!(vault_requests(&mut browser), [VaultRequest::Refresh]);
}

#[test]
fn the_form_of_a_new_passphrase_closes_once_the_vault_has_it() {
    let mut browser = list();
    let known = browser.state().vault.credentials.clone();
    let form = |browser: &Browser| browser.state().vault.passphrase;
    browser.send(PasswordCommand::ChoosePassphrase);
    browser.send(PasswordCommand::ShowPassphrase(true));
    browser.send(PasswordCommand::SetPassphrase(Secret::new("short")));
    browser.storage(StorageEvent::VaultRefused(VaultError::WeakPassphrase));
    let refused = PassphraseForm {
        is_choosing: true,
        is_readable: true,
        problem: Some(PassphraseProblem::TooShort),
    };
    assert_eq!(form(&browser), refused, "it can be corrected");
    let passphrase = Secret::new("sunrise over the lake");
    browser.send(PasswordCommand::SetPassphrase(passphrase));
    assert_eq!(form(&browser).problem, None);
    vault_is(&mut browser, VaultState::Ready, known);
    assert_eq!(form(&browser), PassphraseForm::default());
    assert!(browser.state().vault.has_passphrase);
}

#[test]
fn the_form_of_a_new_passphrase_does_not_outlive_its_page() {
    for leave in [
        |browser: &mut Browser| browser.send(PasswordCommand::CancelPassphrase),
        |browser: &mut Browser| {
            browser.open("https://news.example/");
        },
    ] {
        let mut browser = list();
        browser.send(PasswordCommand::ChoosePassphrase);
        assert!(browser.state().vault.passphrase.is_choosing);
        leave(&mut browser);
        assert!(!browser.state().vault.passphrase.is_choosing);
    }
}

#[test]
fn a_keychain_that_was_silent_can_be_asked_again() {
    let mut browser = list();
    vault_is(&mut browser, VaultState::NoKeychain, Vec::new());
    browser.take_effects();
    browser.send(PasswordCommand::TryAgain);
    assert_eq!(vault_requests(&mut browser), [VaultRequest::Refresh]);
}

#[test]
fn the_passwords_of_a_profile_are_told_from_those_of_the_others() {
    let mut browser = Browser::new();
    let mine = credential(&browser, ADA, BANK, "ada");
    let other = ProfileId(77);
    let theirs = CredentialSummary {
        id: CredentialId(2),
        profile: other,
        ..mine.clone()
    };
    vault_is(&mut browser, VaultState::Ready, vec![mine, theirs]);
    let names = |profile| {
        let known = browser.state().vault.of_profile(profile);
        known.map(|known| known.id).collect::<Vec<_>>()
    };
    assert_eq!(names(profile(&browser)), [ADA]);
    assert_eq!(names(other), [CredentialId(2)]);
}

#[test]
fn a_password_hides_when_it_leaves_the_vault() {
    let mut browser = list();
    browser.send(PasswordCommand::Reveal(ADA));
    vault_gives(&mut browser);
    let grace = credential(&browser, CredentialId(2), BANK, "grace");
    vault_is(&mut browser, VaultState::Ready, vec![grace]);
    assert_eq!(shown(&browser), None);
}

#[test]
fn a_disk_that_refuses_a_password_is_a_problem_said_to_the_user() {
    let mut browser = list();
    let error = StorageError::DiskFull;
    let refused = VaultError::Storage(error.clone());
    browser.storage(StorageEvent::VaultRefused(refused));
    let problem = Message::Problem(Problem::VaultOnDisk(error));
    assert_eq!(browser.window().toasts[0].message, problem);
}

#[test]
fn a_new_passphrase_only_closes_its_own_form() {
    let mut browser = list();
    let known = browser.state().vault.credentials.clone();
    let passphrase = Secret::new("sunrise over the lake");
    browser.send(PasswordCommand::SetPassphrase(passphrase));
    vault_is(&mut browser, VaultState::Ready, known);
    browser.send(PasswordCommand::ChoosePassphrase);
    vault_is(&mut browser, VaultState::Ready, Vec::new());
    assert!(browser.state().vault.passphrase.is_choosing);
}
