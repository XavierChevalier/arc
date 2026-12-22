//! The passphrase of the vault, while the user types it.

use super::Vault;
use crate::ports::engine::Secret;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassphraseForm {
    pub text: Secret,
    /// The user wants to read what was typed.
    pub is_visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PassphraseProblem {
    Wrong,
    TooShort,
}

impl Vault {
    pub(super) fn type_passphrase(&mut self, text: Secret) {
        self.problem = None;
        let is_visible = self.passphrase.as_ref().is_some_and(|form| form.is_visible);
        self.passphrase = Some(PassphraseForm { text, is_visible });
    }

    pub(super) fn show_passphrase(&mut self, is_visible: bool) {
        if let Some(form) = &mut self.passphrase {
            form.is_visible = is_visible;
        }
    }

    pub(super) fn forget_passphrase(&mut self) {
        self.passphrase = None;
        self.problem = None;
    }
}
