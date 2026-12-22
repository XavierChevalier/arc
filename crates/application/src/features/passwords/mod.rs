//! Saved passwords. The clear text only passes through: from the vault to a page, the clipboard
//! or the row the user asked to see.

mod forms;
mod passphrase;
mod saving;
mod showing;

pub use forms::suggestions;
pub use passphrase::{PassphraseForm, PassphraseProblem};
pub(crate) use saving::{never_save, save};
pub(crate) use showing::{settle, tick};

use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::{Effect, VaultRequest};
use crate::features::settings::SettingsCommand;
use crate::features::toasts::{self, Message, Offer, Problem};
use crate::internal_page::SettingsSection;
use crate::ports::engine::{EngineEvent, Secret};
use crate::ports::storage::{DocumentKey, VaultError, VaultState};
use crate::reply::Reply;
use crate::state::Question;
use saving::{Login, Saving};
use solstice_domain::credentials::{CredentialSummary, NeverSaveSite, PasswordRecipe};
use solstice_domain::ids::{CredentialId, ProfileId, TabId};
use solstice_domain::time::Timestamp;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasswordCommand {
    Search(String),
    Unlock(Secret),
    Lock,
    /// Opens the form to choose a passphrase.
    ChoosePassphrase,
    SetPassphrase(Secret),
    /// Whether the passphrase can be read while it is typed.
    ShowPassphrase(bool),
    CancelPassphrase,
    /// Asks the vault for news: the keychain of the system may answer by now.
    TryAgain,
    /// Shows one password; hides the others.
    Reveal(CredentialId),
    Hide,
    Copy(CredentialId),
    /// Asks for confirmation.
    Delete(CredentialId),
    /// The user confirmed.
    DeleteAnyway(CredentialId),
    /// Fills the login form of a page.
    Fill {
        tab: TabId,
        credential: CredentialId,
    },
    /// Offers a new strong password, copied to the clipboard.
    Generate,
    /// How passwords are made from now on; the one on screen is made again.
    ChangeRecipe(PasswordRecipe),
    CopyGenerated,
    AllowSaving(NeverSaveSite),
    /// Erases everything. Asks for confirmation.
    Reset,
    /// The user confirmed.
    ResetAnyway,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vault {
    pub state: VaultState,
    pub query: String,
    /// Of every profile.
    pub credentials: Vec<CredentialSummary>,
    pub revealed: Option<(CredentialId, Secret)>,
    /// The password just made, shown until it hides like the others.
    pub generated: Option<Secret>,
    /// A passphrase opens the vault, rather than the keychain of the system: it can be locked.
    pub has_passphrase: bool,
    pub recipe: PasswordRecipe,
    pub passphrase: PassphraseForm,
    /// Pages with a login form on screen.
    pub(crate) login_forms: BTreeSet<TabId>,
    /// When the passwords on screen hide by themselves.
    hides_at: Option<Timestamp>,
    /// Logins compared with what the vault holds.
    compared: BTreeMap<TabId, Login>,
    saving: Option<Saving>,
    /// A new passphrase was sent to the vault.
    changes_passphrase: bool,
}

impl Default for Vault {
    fn default() -> Self {
        Self {
            state: VaultState::Locked,
            query: String::new(),
            credentials: Vec::new(),
            revealed: None,
            recipe: PasswordRecipe::default(),
            passphrase: PassphraseForm::default(),
            generated: None,
            has_passphrase: false,
            login_forms: BTreeSet::new(),
            hides_at: None,
            compared: BTreeMap::new(),
            saving: None,
            changes_passphrase: false,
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
    use PasswordCommand as C;
    let vault = &mut ctx.state.vault;
    match command {
        C::Search(query) => vault.query = query,
        C::Unlock(passphrase) => {
            vault.passphrase.problem = None;
            ctx.effect(Effect::Vault(VaultRequest::Unlock(passphrase)));
        }
        C::Lock => {
            vault.hide();
            ctx.effect(Effect::Vault(VaultRequest::Lock));
        }
        C::ChoosePassphrase => vault.choose_passphrase(),
        C::SetPassphrase(passphrase) => {
            vault.passphrase.problem = None;
            vault.changes_passphrase = true;
            ctx.effect(Effect::Vault(VaultRequest::SetPassphrase(passphrase)));
        }
        C::ShowPassphrase(is_readable) => vault.passphrase.is_readable = is_readable,
        C::CancelPassphrase => vault.forget_passphrase(),
        C::TryAgain => ctx.effect(Effect::Vault(VaultRequest::Refresh)),
        C::Reveal(id) => showing::ask(ctx, id, Purpose::ShowPassword(id)),
        C::Hide => vault.hide(),
        C::Copy(id) => showing::ask(ctx, id, Purpose::CopyPassword(id)),
        C::Delete(id) => ask_to_delete(ctx, id),
        C::DeleteAnyway(id) => ctx.effect(Effect::Vault(VaultRequest::Delete(id))),
        C::Fill { tab, credential } => forms::fill(ctx, tab, credential),
        C::Generate => showing::generate(ctx, true),
        C::ChangeRecipe(recipe) => showing::change_recipe(ctx, recipe),
        C::CopyGenerated => {
            if let Some(password) = vault.generated.clone() {
                showing::copy(ctx, password);
            }
        }
        C::AllowSaving(NeverSaveSite { profile, origin }) => {
            ctx.state.never_save.remove(profile, &origin);
            ctx.effect(Effect::ForgetPrevious(DocumentKey::NeverSavePasswords));
        }
        C::Reset => ctx.confirm(Question::ResetPasswords, C::ResetAnyway),
        C::ResetAnyway => ctx.effect(Effect::Vault(VaultRequest::Reset)),
    }
}

fn ask_to_delete(ctx: &mut Context<'_>, id: CredentialId) {
    let mut known = ctx.state.vault.credentials.iter();
    if let Some(credential) = known.find(|known| known.id == id) {
        let origin = credential.origin.clone();
        let agreed = PasswordCommand::DeleteAnyway(id);
        ctx.confirm(Question::DeletePassword { origin }, agreed);
    }
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    match fact {
        EngineEvent::LoginFormFound { tab, origin } => forms::found(ctx, *tab, origin),
        EngineEvent::LoginSubmitted {
            tab,
            origin,
            username,
            password,
        } => saving::submitted(ctx, *tab, origin, username, password),
        EngineEvent::Navigated {
            tab,
            in_page: false,
            ..
        }
        | EngineEvent::LoadFailed { tab, .. }
        | EngineEvent::Crashed { tab }
        | EngineEvent::Closed { tab } => {
            ctx.state.vault.login_forms.remove(tab);
        }
        _ => {}
    }
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, purpose: &Purpose, reply: Reply) {
    match (purpose, reply) {
        (
            Purpose::FillPassword { tab, origin, .. },
            Reply::Password {
                credential,
                password,
            },
        ) => forms::give(ctx, *tab, origin, credential, password),
        (Purpose::ShowPassword(id), Reply::Password { password, .. }) => {
            showing::show(ctx, *id, password);
        }
        (Purpose::CopyPassword(_), Reply::Password { password, .. }) => {
            showing::copy(ctx, password);
        }
        (Purpose::ComparePassword(tab), Reply::SamePassword(same)) => {
            saving::compared(ctx, *tab, same);
        }
        (Purpose::GeneratePassword { recipe, copy }, Reply::RandomBytes(bytes)) => {
            showing::made(ctx, recipe, &bytes, *copy);
        }
        _ => {}
    }
}

/// The vault was opened, closed, or holds something else than before.
pub(crate) fn changed(
    ctx: &mut Context<'_>,
    state: VaultState,
    credentials: Vec<CredentialSummary>,
) {
    let vault = &mut ctx.state.vault;
    let opened = vault.state != VaultState::Ready && state == VaultState::Ready;
    vault.state = state;
    vault.credentials = credentials;
    vault.has_passphrase = match state {
        // Only a passphrase locks a vault.
        VaultState::Locked => true,
        VaultState::Ready => vault.has_passphrase || vault.changes_passphrase,
        VaultState::NoKeychain | VaultState::KeyLost => false,
    };
    if opened || vault.changes_passphrase {
        vault.forget_passphrase();
    }
    vault.changes_passphrase = false;
    let is_known = |id| vault.credentials.iter().any(|known| known.id == id);
    let still_there = vault.revealed.as_ref().is_some_and(|(id, _)| is_known(*id));
    if state != VaultState::Ready || vault.revealed.is_some() && !still_there {
        vault.hide();
    }
    if state != VaultState::Locked {
        saving::settle(ctx);
    }
    if opened {
        forms::fill_waiting(ctx);
    }
}

pub(crate) fn refused(ctx: &mut Context<'_>, error: &VaultError) {
    let vault = &mut ctx.state.vault;
    vault.changes_passphrase = false;
    vault.compared.clear();
    vault.forget_sent();
    match error {
        VaultError::WrongPassphrase => {
            vault.passphrase.problem = Some(PassphraseProblem::Wrong);
        }
        VaultError::WeakPassphrase => {
            vault.passphrase.problem = Some(PassphraseProblem::TooShort);
        }
        VaultError::Locked => is_locked(ctx),
        // The list was out of date: the vault sends the right one.
        VaultError::NotFound => ctx.effect(Effect::Vault(VaultRequest::Refresh)),
        VaultError::NoKeychain => show_vault(ctx, Problem::NoKeychain),
        VaultError::KeyLost => show_vault(ctx, Problem::VaultKeyLost),
        VaultError::Tampered => ctx.say(Message::Problem(Problem::PasswordAltered)),
        VaultError::Storage(error) => {
            ctx.say(Message::Problem(Problem::VaultOnDisk(error.clone())));
        }
    }
}

fn is_locked(ctx: &mut Context<'_>) {
    show_vault(ctx, Problem::VaultLocked);
}

/// Says what keeps the vault shut, and offers to go where it can be opened.
fn show_vault(ctx: &mut Context<'_>, problem: Problem) {
    let open = SettingsCommand::Open(SettingsSection::Passwords);
    let offer = (Offer::Show, open.into());
    toasts::show(ctx, Message::Problem(problem), Some(offer));
}
