//! Saved passwords. The clear text only passes through: from the vault to a page, the clipboard
//! or the row the user asked to see.

use crate::asks::Purpose;
use crate::core::Context;
use crate::ports::engine::EngineEvent;
use crate::ports::engine::Secret;
use crate::ports::storage::VaultError;
use crate::ports::storage::VaultState;
use crate::reply::Reply;
use solstice_domain::credentials::{CredentialSummary, NeverSaveSite};
use solstice_domain::ids::{CredentialId, ProfileId, TabId};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasswordCommand {
    Search(String),
    Unlock(Secret),
    Lock,
    SetPassphrase(Secret),
    /// Shows one password; hides the others.
    Reveal(CredentialId),
    Hide,
    Copy(CredentialId),
    Delete(CredentialId),
    /// Fills the login form of a page.
    Fill {
        tab: TabId,
        credential: CredentialId,
    },
    /// Offers a new strong password, copied to the clipboard.
    Generate,
    AllowSaving(NeverSaveSite),
    /// Erases everything. Asks for confirmation.
    Reset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vault {
    pub state: VaultState,
    pub query: String,
    /// Of every profile.
    pub credentials: Vec<CredentialSummary>,
    pub revealed: Option<(CredentialId, Secret)>,
    /// The last passphrase was wrong or too short.
    pub problem: Option<PassphraseProblem>,
    /// Pages with a login form on screen.
    pub(crate) login_forms: BTreeSet<TabId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PassphraseProblem {
    Wrong,
    TooShort,
}

impl Default for Vault {
    fn default() -> Self {
        Self {
            state: VaultState::Locked,
            query: String::new(),
            credentials: Vec::new(),
            revealed: None,
            problem: None,
            login_forms: BTreeSet::new(),
        }
    }
}

impl Vault {
    pub fn of_profile(&self, profile: ProfileId) -> impl Iterator<Item = &CredentialSummary> {
        self.credentials
            .iter()
            .filter(move |credential| credential.profile == profile)
    }

    pub fn has_login_form(&self, tab: TabId) -> bool {
        self.login_forms.contains(&tab)
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: PasswordCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    let _ = (ctx, fact);
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, purpose: &Purpose, reply: Reply) {
    let _ = (ctx, purpose, reply);
}

pub(crate) fn changed(
    ctx: &mut Context<'_>,
    state: VaultState,
    credentials: Vec<CredentialSummary>,
) {
    let _ = (ctx, state, credentials);
}

pub(crate) fn refused(ctx: &mut Context<'_>, error: &VaultError) {
    let _ = (ctx, error);
}
