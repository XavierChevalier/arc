//! Saved passwords: filled where they belong, saved when the user agrees, shown for a short while.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test that goes wrong should stop at once"
)]

mod forms;
mod list;

use solstice_application::Effect;
use solstice_application::effect::VaultRequest;
use solstice_application::event::StorageEvent;
use solstice_application::features::passwords::PasswordCommand;
use solstice_application::features::prompts::{Answer, PageQuestion, PromptCommand};
use solstice_application::ports::engine::{EngineEvent, Secret};
use solstice_application::ports::storage::{NewCredential, VaultState};
use solstice_application::ports::system::AskId;
use solstice_domain::credentials::CredentialSummary;
use solstice_domain::ids::{CredentialId, ProfileId, TabId};
use solstice_testkit::browser::{Browser, START};

const BANK: &str = "https://bank.example";
const LOGIN: &str = "https://bank.example/login";
const SECRET: &str = "correct horse";
const ADA: CredentialId = CredentialId(1);

fn credential(browser: &Browser, id: CredentialId, origin: &str, name: &str) -> CredentialSummary {
    CredentialSummary {
        id,
        profile: profile(browser),
        origin: origin.into(),
        username: name.into(),
        updated_at: START,
    }
}

fn profile(browser: &Browser) -> ProfileId {
    browser.state().workspace.profiles()[0].id
}

fn vault_is(browser: &mut Browser, state: VaultState, credentials: Vec<CredentialSummary>) {
    browser.storage(StorageEvent::VaultChanged { state, credentials });
}

/// A browser on the login page of a bank whose password for Ada is known.
fn at_the_bank(state: VaultState) -> (Browser, TabId) {
    let mut browser = Browser::new();
    let ada = credential(&browser, ADA, BANK, "ada");
    vault_is(&mut browser, state, vec![ada]);
    let tab = browser.open(LOGIN);
    browser.take_effects();
    (browser, tab)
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

/// The vault gives the password that was just asked for.
fn vault_gives(browser: &mut Browser) {
    let requests = vault_requests(browser);
    let [VaultRequest::Reveal { ask, credential }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    let known = browser.state().vault.credentials.iter();
    let credential = known.clone().find(|known| known.id == *credential).unwrap();
    browser.storage(StorageEvent::PasswordRevealed {
        ask: *ask,
        credential: credential.clone(),
        password: Secret::new(SECRET),
    });
}

fn submit(browser: &mut Browser, tab: TabId, username: &str, password: &str) {
    browser.report(EngineEvent::LoginSubmitted {
        tab,
        origin: BANK.into(),
        username: username.into(),
        password: Secret::new(password),
    });
}

/// The vault compares the password that was just sent with the one it holds.
fn vault_compares(browser: &mut Browser, held: &str) {
    let requests = vault_requests(browser);
    let [VaultRequest::Compare { ask, password, .. }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    let (ask, same) = (*ask, password.reveal() == held);
    browser.storage(StorageEvent::PasswordCompared { ask, same });
}

fn offer(browser: &Browser, tab: TabId) -> Option<(String, String, bool)> {
    match &browser.state().prompt_for(tab)?.question {
        PageQuestion::SavePassword {
            username,
            password,
            update,
            ..
        } => Some((username.clone(), password.reveal().to_owned(), *update)),
        _ => None,
    }
}

fn answer(browser: &mut Browser, tab: TabId, answer: Answer) {
    let prompt = browser.state().prompt_for(tab).unwrap().id;
    browser.send(PromptCommand { prompt, answer });
}

fn new_password(browser: &Browser, username: &str, password: &str) -> NewCredential {
    NewCredential {
        profile: profile(browser),
        origin: BANK.into(),
        username: username.into(),
        password: Secret::new(password),
        at: browser.now(),
    }
}
