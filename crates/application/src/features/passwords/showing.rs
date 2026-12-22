//! Passwords the user wants to see or to copy, for a short while.

use super::{Vault, is_locked};
use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::{Effect, SystemRequest, VaultRequest};
use crate::features::toasts::{Message, Problem};
use crate::internal_page::{InternalPage, SettingsSection};
use crate::ports::engine::Secret;
use crate::ports::storage::{RandomBytes, VaultState};
use crate::state::State;
use solstice_domain::credentials::{PasswordRecipe, generate_password};
use solstice_domain::ids::CredentialId;
use solstice_domain::time::SECOND;

/// Long enough to type a password on another device, short enough for a forgotten screen.
const SHOWN_FOR: i64 = 30 * SECOND;

impl Vault {
    /// Nothing secret stays on screen.
    pub(super) fn hide(&mut self) {
        self.revealed = None;
        self.generated = None;
        self.hides_at = None;
    }
}

/// Asks the vault for one password.
pub(super) fn ask(ctx: &mut Context<'_>, credential: CredentialId, purpose: Purpose) {
    if ctx.state.vault.state == VaultState::Locked {
        return is_locked(ctx);
    }
    let ask = ctx.ask(purpose);
    ctx.effect(Effect::Vault(VaultRequest::Reveal { ask, credential }));
}

pub(super) fn show(ctx: &mut Context<'_>, credential: CredentialId, password: Secret) {
    let vault = &mut ctx.state.vault;
    vault.revealed = Some((credential, password));
    vault.hides_at = Some(ctx.now.plus(SHOWN_FOR));
}

pub(super) fn copy(ctx: &mut Context<'_>, password: Secret) {
    ctx.system(SystemRequest::CopySecret(password));
    ctx.say(Message::PasswordCopied);
}

/// The core has no randomness of its own.
pub(super) fn generate(ctx: &mut Context<'_>, copy: bool) {
    let recipe = ctx.state.vault.recipe;
    let ask = ctx.ask(Purpose::GeneratePassword { recipe, copy });
    let count = recipe.random_bytes_needed();
    ctx.effect(Effect::Vault(VaultRequest::DrawRandomBytes { ask, count }));
}

pub(super) fn change_recipe(ctx: &mut Context<'_>, recipe: PasswordRecipe) {
    ctx.state.vault.recipe = recipe;
    if ctx.state.vault.generated.is_some() {
        // Not copied: the clipboard would change at each step of a slider.
        generate(ctx, false);
    }
}

pub(super) fn made(
    ctx: &mut Context<'_>,
    recipe: &PasswordRecipe,
    bytes: &RandomBytes,
    copied: bool,
) {
    match generate_password(recipe, bytes.as_slice()) {
        Ok(password) => {
            let password = Secret::new(password);
            ctx.state.vault.generated = Some(password.clone());
            ctx.state.vault.hides_at = Some(ctx.now.plus(SHOWN_FOR));
            if copied {
                copy(ctx, password);
            }
        }
        // The system gave fewer bytes than asked.
        Err(error) => ctx.say(Message::Problem(Problem::System(error.to_string()))),
    }
}

pub(crate) fn tick(ctx: &mut Context<'_>) {
    let vault = &mut ctx.state.vault;
    if vault.hides_at.is_some_and(|at| ctx.now >= at) {
        vault.hide();
    }
}

/// Passwords hide when their page is left.
pub(crate) fn settle(ctx: &mut Context<'_>) {
    let state = &mut *ctx.state;
    let (pages, vault) = (&state.pages, &mut state.vault);
    vault.compared.retain(|tab, _| pages.contains_key(tab));
    vault.login_forms.retain(|tab| pages.contains_key(tab));
    let holds_secrets = vault.hides_at.is_some() || vault.passphrase.is_some();
    if holds_secrets && !is_on_screen(state) {
        state.vault.hide();
        state.vault.forget_passphrase();
    }
}

fn is_on_screen(state: &State) -> bool {
    let list = InternalPage::Settings(SettingsSection::Passwords);
    let mut shown = state
        .windows
        .values()
        .flat_map(|window| state.active_panes(window));
    shown.any(|tab| state.internal_page(tab) == Some(list))
}
