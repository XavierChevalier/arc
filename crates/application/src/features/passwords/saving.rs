//! From a login just sent to a password kept, or left alone.

use super::forms::regular_profile;
use super::{Vault, show_vault};
use crate::asks::{AskId, Purpose};
use crate::core::Context;
use crate::effect::{Effect, VaultRequest};
use crate::features::prompts::{self, PageQuestion};
use crate::features::toasts::{Message, Problem};
use crate::ports::engine::Secret;
use crate::ports::storage::{NewCredential, VaultState};
use solstice_domain::credentials::{SaveOffer, SubmittedLogin, offer_after_login};
use solstice_domain::ids::{CredentialId, TabId};

/// A login that may bring a new password for a known account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Login {
    ask: AskId,
    origin: String,
    username: String,
    password: Secret,
}

/// A password the user agreed to keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Saving {
    /// The vault is shut: kept until it opens.
    Waiting(NewCredential),
    /// The vault will say whether it worked.
    Sent,
}

impl Vault {
    /// The vault did not do what it was asked.
    pub(super) fn forget_requests(&mut self) {
        self.compared.clear();
        if self.saving == Some(Saving::Sent) {
            self.saving = None;
        }
    }
}

pub(super) fn submitted(
    ctx: &mut Context<'_>,
    tab: TabId,
    origin: &str,
    username: &str,
    password: &Secret,
) {
    let vault = &ctx.state.vault;
    let is_usable = matches!(vault.state, VaultState::Ready | VaultState::Locked);
    let Some(profile) = regular_profile(ctx.state, tab) else {
        return;
    };
    if !is_usable || !ctx.state.settings.offer_to_save_passwords {
        return;
    }
    let login = SubmittedLogin {
        profile,
        origin,
        username,
        has_password: !password.reveal().is_empty(),
    };
    match offer_after_login(&vault.credentials, &ctx.state.never_save, login) {
        SaveOffer::Nothing => {}
        SaveOffer::Save => {
            let username = username.trim().to_owned();
            offer(
                ctx,
                tab,
                origin.to_owned(),
                username,
                password.clone(),
                false,
            );
        }
        SaveOffer::Update(credential) => compare(ctx, tab, origin, credential, password),
    }
}

/// Only the vault can tell whether the password changed.
fn compare(
    ctx: &mut Context<'_>,
    tab: TabId,
    origin: &str,
    credential: CredentialId,
    password: &Secret,
) {
    let known = ctx.state.vault.credentials.iter();
    let account = known.into_iter().find(|known| known.id == credential);
    let Some(username) = account.map(|account| account.username.clone()) else {
        return;
    };
    // A locked vault cannot compare, and asking to replace a password that is the same would
    // only worry the user.
    if ctx.state.vault.state != VaultState::Ready {
        return;
    }
    let ask = ctx.ask(Purpose::ComparePassword(tab));
    let login = Login {
        ask,
        // The vault recognises the account by both.
        origin: origin.to_owned(),
        username,
        password: password.clone(),
    };
    if let Some(previous) = ctx.state.vault.compared.insert(tab, login) {
        ctx.state.asks.forget(previous.ask);
    }
    ctx.effect(Effect::Vault(VaultRequest::Compare {
        ask,
        credential,
        password: password.clone(),
    }));
}

pub(super) fn compared(ctx: &mut Context<'_>, tab: TabId, same: bool) {
    if let Some(login) = ctx.state.vault.compared.remove(&tab)
        && !same
    {
        offer(ctx, tab, login.origin, login.username, login.password, true);
    }
}

fn offer(
    ctx: &mut Context<'_>,
    tab: TabId,
    origin: String,
    username: String,
    password: Secret,
    update: bool,
) {
    // After a first attempt with a typing mistake, only the last password counts.
    prompts::withdraw(ctx, tab, |question| {
        matches!(question, PageQuestion::SavePassword { .. })
    });
    let question = PageQuestion::SavePassword {
        origin,
        username,
        password,
        update,
    };
    prompts::ask(ctx, tab, question);
}

/// The user wants the password kept.
pub(crate) fn save(
    ctx: &mut Context<'_>,
    tab: TabId,
    origin: String,
    username: String,
    password: Secret,
) {
    let Some(profile) = regular_profile(ctx.state, tab) else {
        return;
    };
    let credential = NewCredential {
        profile,
        origin,
        username,
        password,
        at: ctx.now,
    };
    let problem = match &ctx.state.vault.state {
        VaultState::Locked => Problem::VaultLocked,
        VaultState::Unreadable(error) => Problem::VaultOnDisk(error.clone()),
        _ => return store(ctx, credential),
    };
    ctx.state.vault.saving = Some(Saving::Waiting(credential));
    show_vault(ctx, problem);
}

fn store(ctx: &mut Context<'_>, credential: NewCredential) {
    ctx.state.vault.saving = Some(Saving::Sent);
    ctx.effect(Effect::Vault(VaultRequest::Store(credential)));
}

/// The vault answered: what waited can go in, and what was sent is there.
pub(super) fn settle(ctx: &mut Context<'_>) {
    match ctx.state.vault.saving.take() {
        Some(Saving::Waiting(credential)) if ctx.state.vault.state == VaultState::Ready => {
            store(ctx, credential);
        }
        Some(Saving::Sent) => ctx.say(Message::PasswordSaved),
        // Nothing opens a vault that lost its key.
        Some(Saving::Waiting(_)) | None => {}
    }
}

/// The user does not want to hear about passwords on this site any more.
pub(crate) fn never_save(ctx: &mut Context<'_>, tab: TabId, origin: &str) {
    if let Some(profile) = regular_profile(ctx.state, tab) {
        ctx.state.never_save.add(profile, origin);
    }
}
