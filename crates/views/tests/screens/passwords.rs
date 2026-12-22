//! Passwords in the settings: the list, the vault that holds them, and new ones.

mod maker;
mod vault;

use crate::library::{at_night, in_french, section_of_card};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::effect::{Effect, VaultRequest};
use solstice_application::event::StorageEvent;
use solstice_application::features::passwords::PasswordCommand;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::features::spaces::ProfileCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_application::ports::engine::Secret;
use solstice_application::ports::storage::VaultState;
use solstice_domain::credentials::{CredentialSummary, NeverSaveSite};
use solstice_domain::ids::{CredentialId, ProfileId};
use solstice_testkit::browser::{Browser, START};
use solstice_testkit::golden::assert_golden;
use solstice_ui::testing::{Found, Query, button, label, role};
use solstice_ui::{Key, Role};

/// What the vault holds for Ada at the bank.
const SECRET: &str = "Rain4-on.the=Lake7";
const BANK: CredentialId = CredentialId(1);

const KNOWN: [(&str, &str); 6] = [
    ("https://www.bank.example", "ada@lovelace.example"),
    ("https://atlas.example", "ada"),
    ("https://atlas.example", "grace"),
    ("https://library.example:8443", ""),
    ("http://router.home", "admin"),
    (
        "https://a-very-long-name-that-goes-on-and-on.and-its-domain-too.example",
        "someone.with.a.very.long.name.indeed.that.never.seems.to.end@mail.of.a.large.organisation.example",
    ),
];

fn known(profile: ProfileId) -> Vec<CredentialSummary> {
    let known = KNOWN.iter().zip(1..);
    known
        .map(|((origin, username), id)| CredentialSummary {
            id: CredentialId(id),
            profile,
            origin: (*origin).into(),
            username: (*username).into(),
            updated_at: START,
        })
        .collect()
}

fn vault_is(browser: &mut Browser, state: VaultState, credentials: Vec<CredentialSummary>) {
    browser.storage(StorageEvent::VaultChanged { state, credentials });
}

fn profile(browser: &Browser) -> ProfileId {
    browser.state().workspace.profiles()[0].id
}

/// The section, on screen, with a vault in this state.
fn section(state: VaultState, is_empty: bool) -> Browser {
    let mut browser = Browser::new();
    let credentials = if is_empty {
        Vec::new()
    } else {
        known(profile(&browser))
    };
    vault_is(&mut browser, state, credentials);
    browser.send(SettingsCommand::Open(SettingsSection::Passwords));
    browser.take_effects();
    browser
}

fn list() -> Browser {
    section(VaultState::Ready, false)
}

/// The vault answers the request of a password.
fn vault_gives(browser: &mut Browser) {
    let requests = vault_requests(browser);
    let [VaultRequest::Reveal { ask, credential }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    let vault = browser.state().vault.credentials.iter();
    let credential = vault.clone().find(|known| known.id == *credential).unwrap();
    browser.storage(StorageEvent::PasswordRevealed {
        ask: *ask,
        credential: credential.clone(),
        password: Secret::new(SECRET),
    });
}

fn vault_requests(browser: &mut Browser) -> Vec<VaultRequest> {
    let effects = browser.take_effects().into_iter();
    effects
        .filter_map(|effect| match effect {
            Effect::Vault(request) => Some(request),
            _ => None,
        })
        .collect()
}

fn row(site: &str) -> Query {
    role(Role::ListItem).named(format!("Password for {site}"))
}

fn sent(screen: &Screen) -> &[Command] {
    screen.messages()
}

#[test]
fn passwords_are_listed_by_site_with_the_name_used_there() {
    let screen = screen(list());
    let user = |row: &Found| row.description.clone().unwrap();
    assert_eq!(
        user(&screen.find(row("bank.example"))),
        "ada@lovelace.example"
    );
    let nobody = screen.find(row("library.example:8443"));
    assert_eq!(user(&nobody), "No user name");
    let atlas = screen.find_all(row("atlas.example"));
    let users: Vec<_> = atlas.iter().map(user).collect();
    assert_eq!(users, ["ada", "grace"]);
    let bank = screen.bounds(row("bank.example"));
    assert!(atlas.iter().all(|row| row.bounds.y < bank.y));
}

#[test]
fn a_site_reached_without_encryption_is_told_apart() {
    let screen = screen(list());
    assert!(screen.exists(row("http://router.home")));
}

#[test]
fn searching_keeps_the_sites_and_the_names_that_match() {
    let mut screen = screen(list());
    screen.click(role(Role::SearchInput).named("Search the passwords"));
    screen.type_text("grace");
    assert!(screen.exists(row("atlas.example")));
    assert_eq!(
        screen
            .find_all(role(Role::ListItem).containing("Password for"))
            .len(),
        1
    );
    screen.type_text(" nowhere");
    assert!(!screen.exists(row("atlas.example")));
    assert!(screen.exists(label("No password for “grace nowhere”")));
}

#[test]
fn a_password_is_shown_on_demand_and_hidden_again() {
    let mut screen = screen(list());
    assert!(!screen.exists(label(SECRET)));
    screen.click(button("Show the password").within(row("bank.example")));
    assert_eq!(sent(&screen), [PasswordCommand::Reveal(BANK).into()]);
    screen.set(vault_gives);
    assert!(screen.exists(label(SECRET).within(row("bank.example"))));
    screen.click(button("Hide the password").within(row("bank.example")));
    screen.settle();
    assert!(!screen.exists(label(SECRET)));
}

#[test]
fn a_password_hides_by_itself() {
    let mut screen = screen(list());
    screen.click(button("Show the password").within(row("bank.example")));
    screen.set(vault_gives);
    screen.set(|browser| browser.advance(31_000));
    screen.settle();
    assert!(!screen.exists(label(SECRET)));
}

#[test]
fn a_password_is_copied_without_being_shown() {
    let mut screen = screen(list());
    screen.click(button("Copy the password").within(row("bank.example")));
    assert_eq!(sent(&screen), [PasswordCommand::Copy(BANK).into()]);
    screen.set(vault_gives);
    screen.settle();
    assert!(!screen.dump().contains(SECRET), "{}", screen.dump());
}

#[test]
fn deleting_a_password_names_its_site_and_waits_for_an_answer() {
    let mut screen = screen(list());
    screen.click(button("Delete the password…").within(row("bank.example")));
    assert!(screen.exists(role(Role::Dialog).named("Delete the password for bank.example?")));
    assert_eq!(screen.state().state().vault.credentials.len(), KNOWN.len());
    screen.click(button("Delete"));
    let agreed: Command = PasswordCommand::Delete(BANK).into();
    assert_eq!(sent(&screen), [agreed, Command::Confirm(true)]);
}

#[test]
fn profiles_keep_their_passwords_apart() {
    let mut browser = list();
    browser.send(ProfileCommand::Create {
        name: "Work".into(),
    });
    let mut credentials = known(profile(&browser));
    credentials[0].profile = browser.state().workspace.profiles()[1].id;
    vault_is(&mut browser, VaultState::Ready, credentials);
    let screen = screen(browser);
    let work = screen.bounds(role(Role::Heading).named("Work"));
    assert!(screen.bounds(row("bank.example")).y > work.y);
}

#[test]
fn without_a_password_the_list_says_how_to_get_one() {
    let screen = screen(section(VaultState::Ready, true));
    assert!(screen.exists(label("No passwords yet")));
    assert!(!screen.exists(role(Role::SearchInput).named("Search the passwords")));
}

#[test]
fn the_offer_to_save_can_be_turned_off() {
    let mut screen = screen(list());
    screen.click(role(Role::Switch).named("Offer to save passwords"));
    assert!(!screen.state().state().settings.offer_to_save_passwords);
}

#[test]
fn a_site_that_was_refused_can_be_offered_again() {
    let mut browser = list();
    let profile = profile(&browser);
    let origin = "https://forum.example";
    browser.arrange(|state| {
        state.never_save.add(profile, origin);
    });
    let mut screen = screen(browser);
    let again = button("Offer again to save passwords for forum.example");
    screen.click(again.clone());
    let site = NeverSaveSite {
        profile,
        origin: origin.into(),
    };
    assert_eq!(sent(&screen), [PasswordCommand::AllowSaving(site).into()]);
    screen.settle();
    assert!(!screen.exists(again));
}

#[test]
fn the_list_looks_like_its_reference() {
    let mut browser = list();
    browser.send(PasswordCommand::Reveal(BANK));
    vault_gives(&mut browser);
    assert_golden("screens/passwords-list", &section_of_card(browser));
}

#[test]
fn an_empty_list_looks_like_its_reference() {
    let mut browser = section(VaultState::Ready, true);
    at_night(&mut browser);
    browser.send(PasswordCommand::ChoosePassphrase);
    assert_golden("screens/passwords-empty", &section_of_card(browser));
}

#[test]
fn a_locked_vault_looks_like_its_reference() {
    let browser = section(VaultState::Locked, false);
    assert_golden("screens/passwords-locked", &section_of_card(browser));
}

#[test]
fn a_new_password_looks_like_its_reference() {
    let mut browser = list();
    in_french(&mut browser);
    at_night(&mut browser);
    browser.send(PasswordCommand::Generate);
    maker::vault_draws(&mut browser);
    assert_golden("screens/passwords-new", &section_of_card(browser));
}

mod shots {
    use super::*;
    use crate::library::shots::shoot;

    #[test]
    fn shots() {
        shoot("passwords-list", list);
        shoot("passwords-revealed", || {
            let mut browser = list();
            let profile = profile(&browser);
            browser.send(PasswordCommand::Reveal(BANK));
            vault_gives(&mut browser);
            browser.arrange(|state| {
                state.never_save.add(profile, "https://forum.example");
                state.never_save.add(profile, "https://work.example");
            });
            browser
        });
        shoot("passwords-made", || {
            let mut browser = list();
            browser.send(PasswordCommand::Generate);
            maker::vault_draws(&mut browser);
            browser
        });
        shoot("passwords-choosing", || {
            let mut browser = section(VaultState::Ready, true);
            browser.send(PasswordCommand::ChoosePassphrase);
            browser
        });
        shoot("passwords-empty", || section(VaultState::Ready, true));
        shoot("passwords-locked", || section(VaultState::Locked, false));
        shoot("passwords-nokeychain", || {
            section(VaultState::NoKeychain, true)
        });
        shoot("passwords-keylost", || section(VaultState::KeyLost, false));
        shoot("passwords-notfound", || {
            let mut browser = list();
            browser.send(PasswordCommand::Search("zebra".into()));
            browser
        });
    }
}
