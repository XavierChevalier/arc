//! Login forms of pages, and the passwords that go into them.

use super::is_locked;
use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::{Effect, VaultRequest};
use crate::ports::engine::{EngineRequest, Secret, StorageKind};
use crate::ports::storage::VaultState;
use crate::state::{LivePage, State};
use solstice_domain::credentials::{self, CredentialMatch, CredentialSummary};
use solstice_domain::ids::{CredentialId, ProfileId, TabId};
use solstice_domain::page::ConnectionSecurity;
use solstice_domain::web_address::origin_of;

/// What the vault knows for the login form of a page, best first. Private windows know nothing.
pub fn suggestions(state: &State, tab: TabId) -> Vec<CredentialMatch<'_>> {
    let page = regular_profile(state, tab).zip(state.address(tab));
    match page {
        Some((profile, address)) if state.vault.has_login_form(tab) => {
            credentials::suggestions(&state.vault.credentials, profile, address)
        }
        _ => Vec::new(),
    }
}

/// The profile whose passwords a page may use and keep.
pub(super) fn regular_profile(state: &State, tab: TabId) -> Option<ProfileId> {
    match state.page(tab)?.storage {
        StorageKind::Persistent(profile) => Some(profile),
        StorageKind::Ephemeral(_) => None,
    }
}

pub(super) fn found(ctx: &mut Context<'_>, tab: TabId, origin: &str) {
    // The page may have left since; the next one announces its own form.
    if ctx.state.address(tab).and_then(origin_of) == origin_of(origin) {
        ctx.state.vault.login_forms.insert(tab);
        fill_by_itself(ctx, tab);
    }
}

/// Fills the forms that were on screen while the vault was locked.
pub(super) fn fill_waiting(ctx: &mut Context<'_>) {
    for tab in ctx.state.vault.login_forms.clone() {
        fill_by_itself(ctx, tab);
    }
}

fn fill_by_itself(ctx: &mut Context<'_>, tab: TabId) {
    let state = &*ctx.state;
    if state.vault.state != VaultState::Ready {
        return;
    }
    // Whoever stands between the user and the site could be the one who gets the password.
    let is_doubtful = |live: &LivePage| live.page.security == ConnectionSecurity::Broken;
    if state.page(tab).is_none_or(is_doubtful) {
        return;
    }
    let page = regular_profile(state, tab).zip(state.address(tab));
    let known = page.and_then(|(profile, address)| {
        credentials::autofill(&state.vault.credentials, profile, address)
    });
    if let Some(credential) = known.map(|known| known.id) {
        fill(ctx, tab, credential);
    }
}

pub(super) fn fill(ctx: &mut Context<'_>, tab: TabId, credential: CredentialId) {
    let is_suggested = suggestions(ctx.state, tab)
        .iter()
        .any(|suggested| suggested.credential.id == credential);
    let Some(origin) = ctx.state.address(tab).and_then(origin_of) else {
        return;
    };
    if !is_suggested {
        return;
    }
    if ctx.state.vault.state == VaultState::Locked {
        return is_locked(ctx);
    }
    let ask = ctx.ask(Purpose::FillPassword {
        tab,
        credential,
        origin,
    });
    ctx.effect(Effect::Vault(VaultRequest::Reveal { ask, credential }));
}

/// Hands a password to the page, provided that it did not go elsewhere in the meantime.
pub(super) fn give(
    ctx: &mut Context<'_>,
    tab: TabId,
    origin: &str,
    credential: CredentialSummary,
    password: Secret,
) {
    let shown = ctx
        .state
        .page(tab)
        .and_then(|page| origin_of(&page.page.url));
    let is_same_page = shown.as_deref() == Some(origin);
    if !is_same_page || regular_profile(ctx.state, tab) != Some(credential.profile) {
        return;
    }
    ctx.engine(EngineRequest::FillCredentials {
        tab,
        credential: credential.id,
        origin: origin.to_owned(),
        username: credential.username,
        password,
    });
}
