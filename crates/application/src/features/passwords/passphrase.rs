//! The place where the user types a passphrase. The words themselves stay in the interface until
//! they are sent: the state never holds them.

use super::Vault;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PassphraseProblem {
    Wrong,
    TooShort,
}

/// How the form is used. It is always there while the vault is locked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassphraseForm {
    /// The user is choosing a new passphrase.
    pub is_choosing: bool,
    /// The user wants to read what is typed.
    pub is_readable: bool,
    /// Why the last one was refused.
    pub problem: Option<PassphraseProblem>,
}

impl PassphraseForm {
    pub(super) fn is_untouched(self) -> bool {
        self == Self::default()
    }
}

impl Vault {
    pub(super) fn choose_passphrase(&mut self) {
        self.passphrase = PassphraseForm {
            is_choosing: true,
            ..PassphraseForm::default()
        };
    }

    pub(super) fn forget_passphrase(&mut self) {
        self.passphrase = PassphraseForm::default();
    }
}
