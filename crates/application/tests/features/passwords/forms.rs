//! Login forms: filling them, and keeping what the user typed in them.

use super::*;
use solstice_application::Documents;
use solstice_application::effect::{Effect, SystemRequest};
use solstice_application::features::passwords::suggestions;
use solstice_application::features::toasts::{Message, Offer, Problem};
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{EngineRequest, StorageKind};
use solstice_application::ports::storage::StorageError;
use solstice_domain::credentials::NeverSaveSite;
use solstice_domain::page::ConnectionSecurity;
use solstice_domain::settings::Settings;

fn form(browser: &mut Browser, tab: TabId, origin: &str) {
    let origin = origin.into();
    browser.report(EngineEvent::LoginFormFound { tab, origin });
}

fn filled(browser: &mut Browser) -> Option<(TabId, String, String)> {
    let effects = browser.take_effects().into_iter();
    let mut fills = effects.filter_map(|effect| match effect {
        Effect::Engine(EngineRequest::FillCredentials {
            tab,
            username,
            password,
            ..
        }) => Some((tab, username, password.reveal().to_owned())),
        _ => None,
    });
    fills.next()
}

#[test]
fn the_only_password_of_a_site_goes_in_by_itself() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    form(&mut browser, tab, BANK);
    vault_gives(&mut browser);
    let expected = (tab, "ada".into(), SECRET.into());
    assert_eq!(filled(&mut browser), Some(expected));
}

#[test]
fn a_password_is_not_handed_to_the_page_that_replaced_the_right_one() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    form(&mut browser, tab, BANK);
    browser.arrange(|state| {
        state.pages.get_mut(&tab).unwrap().page.url = "https://bank.example.evil/".into();
    });
    vault_gives(&mut browser);
    assert_eq!(filled(&mut browser), None);
}

#[test]
fn a_password_is_not_handed_to_the_same_site_in_another_profile() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    form(&mut browser, tab, BANK);
    browser.arrange(|state| {
        state.pages.get_mut(&tab).unwrap().storage = StorageKind::Persistent(ProfileId(77));
    });
    vault_gives(&mut browser);
    assert_eq!(filled(&mut browser), None);
}

#[test]
fn behind_a_refused_certificate_a_password_only_goes_in_when_the_user_says_so() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    browser.report(EngineEvent::Navigated {
        tab,
        url: LOGIN.into(),
        in_page: false,
        security: ConnectionSecurity::Broken,
    });
    form(&mut browser, tab, BANK);
    assert_eq!(vault_requests(&mut browser), []);
    let credential = ADA;
    browser.send(PasswordCommand::Fill { tab, credential });
    vault_gives(&mut browser);
    assert!(filled(&mut browser).is_some());
}

#[test]
fn a_page_that_could_not_load_has_no_form_left() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    form(&mut browser, tab, BANK);
    browser.report(EngineEvent::LoadFailed {
        tab,
        code: -106,
        name: "ERR_INTERNET_DISCONNECTED".into(),
        url: LOGIN.into(),
    });
    assert!(!browser.state().vault.has_login_form(tab));
}

#[test]
fn a_form_of_a_page_that_just_left_is_ignored() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    form(&mut browser, tab, "https://other.example");
    assert_eq!(vault_requests(&mut browser), []);
    assert!(!browser.state().vault.has_login_form(tab));
}

#[test]
fn several_accounts_leave_the_choice_to_the_user() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    let grace = CredentialId(2);
    let known = [(ADA, "ada"), (grace, "grace")];
    let known = known.map(|(id, name)| credential(&browser, id, BANK, name));
    vault_is(&mut browser, VaultState::Ready, known.to_vec());
    form(&mut browser, tab, BANK);
    browser.take_effects();
    let names: Vec<_> = suggestions(browser.state(), tab)
        .iter()
        .map(|suggested| suggested.credential.username.clone())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    browser.send(PasswordCommand::Fill {
        tab,
        credential: grace,
    });
    vault_gives(&mut browser);
    let expected = (tab, "grace".into(), SECRET.into());
    assert_eq!(filled(&mut browser), Some(expected));
}

#[test]
fn a_password_of_another_site_cannot_be_asked_for() {
    let (mut browser, _) = at_the_bank(VaultState::Ready);
    let tab = browser.open("https://news.example/");
    form(&mut browser, tab, "https://news.example");
    browser.take_effects();
    let credential = ADA;
    browser.send(PasswordCommand::Fill { tab, credential });
    assert_eq!(vault_requests(&mut browser), []);
}

#[test]
fn a_locked_vault_says_so_when_the_user_wants_a_password() {
    let (mut browser, tab) = at_the_bank(VaultState::Locked);
    form(&mut browser, tab, BANK);
    assert_eq!(vault_requests(&mut browser), [], "nothing out of the blue");
    let credential = ADA;
    browser.send(PasswordCommand::Fill { tab, credential });
    let toast = &browser.window().toasts[0];
    assert_eq!(toast.message, Message::Problem(Problem::VaultLocked));
    assert!(matches!(toast.offer, Some((Offer::Show, _))));
}

#[test]
fn a_vault_that_cannot_open_says_why_and_shows_where_to_act() {
    let reasons = [
        (VaultError::NoKeychain, Problem::NoKeychain),
        (VaultError::KeyLost, Problem::VaultKeyLost),
    ];
    for (error, problem) in reasons {
        let (mut browser, _) = at_the_bank(VaultState::Ready);
        browser.storage(StorageEvent::VaultRefused(error));
        let toast = &browser.window().toasts[0];
        assert_eq!(toast.message, Message::Problem(problem));
        assert!(matches!(toast.offer, Some((Offer::Show, _))));
    }
}

#[test]
fn an_altered_password_is_told_apart_from_a_refusal_of_the_system() {
    let (mut browser, _) = at_the_bank(VaultState::Ready);
    browser.storage(StorageEvent::VaultRefused(VaultError::Tampered));
    let message = &browser.window().toasts[0].message;
    assert_eq!(*message, Message::Problem(Problem::PasswordAltered));
}

#[test]
fn opening_the_vault_fills_the_form_that_was_waiting() {
    let (mut browser, tab) = at_the_bank(VaultState::Locked);
    form(&mut browser, tab, BANK);
    browser.take_effects();
    let known = browser.state().vault.credentials.clone();
    vault_is(&mut browser, VaultState::Ready, known);
    vault_gives(&mut browser);
    assert!(filled(&mut browser).is_some());
}

#[test]
fn a_new_login_can_be_saved() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    submit(&mut browser, tab, "grace", "cobol");
    browser.load(tab, "https://bank.example/accounts", "");
    let expected = ("grace".into(), "cobol".into(), false);
    assert_eq!(offer(&browser, tab), Some(expected), "it outlives the form");
    answer(&mut browser, tab, Answer::Accept);
    let stored = new_password(&browser, "grace", "cobol");
    let requests = vault_requests(&mut browser);
    assert_eq!(requests, [VaultRequest::Store(stored)]);
    assert!(browser.window().toasts.is_empty(), "not yet");
    vault_is(&mut browser, VaultState::Ready, Vec::new());
    assert_eq!(browser.window().toasts[0].message, Message::PasswordSaved);
}

#[test]
fn a_password_that_did_not_change_says_nothing() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    submit(&mut browser, tab, "ada", SECRET);
    assert_eq!(offer(&browser, tab), None);
    vault_compares(&mut browser, SECRET);
    assert_eq!(offer(&browser, tab), None);
}

#[test]
fn a_password_that_changed_can_be_replaced() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    submit(&mut browser, tab, "ada", "new one");
    vault_compares(&mut browser, SECRET);
    let expected = ("ada".into(), "new one".into(), true);
    assert_eq!(offer(&browser, tab), Some(expected));
}

#[test]
fn a_form_without_a_name_updates_the_only_account() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    submit(&mut browser, tab, "", "new one");
    vault_compares(&mut browser, SECRET);
    let name = offer(&browser, tab).map(|(name, ..)| name);
    assert_eq!(name.as_deref(), Some("ada"));
}

#[test]
fn only_the_last_attempt_is_offered() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    submit(&mut browser, tab, "grace", "typo");
    submit(&mut browser, tab, "grace", "cobol");
    assert_eq!(browser.state().prompts.len(), 1);
    assert_eq!(offer(&browser, tab).unwrap().1, "cobol");
}

#[test]
fn a_site_can_be_left_alone_for_good() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    submit(&mut browser, tab, "grace", "cobol");
    answer(&mut browser, tab, Answer::RefuseAlways);
    submit(&mut browser, tab, "grace", "cobol");
    assert_eq!(offer(&browser, tab), None);
    let profile = profile(&browser);
    assert!(browser.documents().never_save.contains(profile, BANK));
    let origin = BANK.into();
    browser.send(PasswordCommand::AllowSaving(NeverSaveSite {
        profile,
        origin,
    }));
    submit(&mut browser, tab, "grace", "cobol");
    assert!(offer(&browser, tab).is_some());
}

#[test]
fn nothing_is_offered_to_someone_who_does_not_want_it() {
    let settings = Settings {
        offer_to_save_passwords: false,
        ..Settings::default()
    };
    let documents = Documents {
        settings,
        ..Documents::default()
    };
    let mut browser = Browser::with_documents(documents);
    vault_is(&mut browser, VaultState::Ready, Vec::new());
    let tab = browser.open(LOGIN);
    submit(&mut browser, tab, "grace", "cobol");
    assert_eq!(offer(&browser, tab), None);
}

#[test]
fn nothing_is_offered_when_the_vault_cannot_keep_anything() {
    for state in [VaultState::NoKeychain, VaultState::KeyLost] {
        let (mut browser, tab) = at_the_bank(state);
        submit(&mut browser, tab, "grace", "cobol");
        assert_eq!(offer(&browser, tab), None);
    }
}

#[test]
fn a_private_window_neither_fills_nor_saves() {
    let (mut browser, _) = at_the_bank(VaultState::Ready);
    browser.send(WindowCommand::NewPrivate);
    let tab = browser.open(LOGIN);
    browser.take_effects();
    form(&mut browser, tab, BANK);
    submit(&mut browser, tab, "grace", "cobol");
    assert_eq!(vault_requests(&mut browser), []);
    assert!(suggestions(browser.state(), tab).is_empty());
    assert_eq!(offer(&browser, tab), None);
}

#[test]
fn a_password_accepted_while_the_vault_is_locked_goes_in_once_it_opens() {
    let (mut browser, tab) = at_the_bank(VaultState::Locked);
    submit(&mut browser, tab, "grace", "cobol");
    let stored = new_password(&browser, "grace", "cobol");
    answer(&mut browser, tab, Answer::Accept);
    assert_eq!(vault_requests(&mut browser), []);
    let message = &browser.window().toasts[0].message;
    assert_eq!(*message, Message::Problem(Problem::VaultLocked));
    vault_is(&mut browser, VaultState::Ready, Vec::new());
    let requests = vault_requests(&mut browser);
    assert_eq!(requests, [VaultRequest::Store(stored)]);
}

#[test]
fn a_password_never_shows_in_what_is_logged_or_said() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    submit(&mut browser, tab, "grace", "cobol");
    submit(&mut browser, tab, "ada", "cobol");
    answer(&mut browser, tab, Answer::Accept);
    let effects = browser.take_effects();
    assert!(!format!("{effects:?}").contains("cobol"));
    assert!(!format!("{:?}", browser.state()).contains("cobol"));
    assert!(!format!("{:?}", browser.documents()).contains("cobol"));
    let copied = |effect: &Effect| matches!(effect, Effect::System(SystemRequest::Copy(_)));
    assert!(!effects.iter().any(copied));
}

#[test]
fn a_password_the_vault_refused_is_never_said_to_be_saved() {
    let (mut browser, tab) = at_the_bank(VaultState::Ready);
    submit(&mut browser, tab, "grace", "cobol");
    answer(&mut browser, tab, Answer::Accept);
    let refused = VaultError::Storage(StorageError::DiskFull);
    browser.storage(StorageEvent::VaultRefused(refused));
    vault_is(&mut browser, VaultState::Ready, Vec::new());
    let toasts = browser.window().toasts.iter();
    let said: Vec<&Message> = toasts.map(|toast| &toast.message).collect();
    assert!(!said.contains(&&Message::PasswordSaved), "{said:?}");
}
