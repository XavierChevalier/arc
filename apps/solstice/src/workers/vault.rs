//! The saved passwords, on their own thread: the keychain of the system may keep us waiting, and
//! deriving a key from a passphrase takes a while on purpose.

use super::Answers;
use solstice_application::effect::VaultRequest;
use solstice_application::event::StorageEvent;
use solstice_application::ports::storage::{PasswordVault, StorageError, VaultError};
use solstice_domain::ids::ProfileId;
use solstice_storage::{Background, Vault, random_bytes};
use std::fmt;
use std::io;

type Open = Box<dyn Fn() -> Result<Vault, StorageError> + Send>;

/// Opened at the first request, on the thread.
struct Lazy {
    open: Open,
    vault: Option<Vault>,
}

impl fmt::Debug for Lazy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lazy")
            .field("vault", &self.vault)
            .finish_non_exhaustive()
    }
}

impl Lazy {
    fn vault(&mut self) -> Result<&mut Vault, StorageError> {
        let vault = match self.vault.take() {
            Some(vault) => vault,
            None => (self.open)()?,
        };
        Ok(self.vault.insert(vault))
    }
}

#[derive(Debug)]
pub(crate) struct Safe {
    thread: Background<Lazy>,
    answers: Answers,
}

impl Safe {
    pub(crate) fn new(
        open: impl Fn() -> Result<Vault, StorageError> + Send + 'static,
        answers: Answers,
    ) -> io::Result<Self> {
        let lazy = Lazy {
            open: Box::new(open),
            vault: None,
        };
        let thread = Background::spawn("passwords", lazy)?;
        Ok(Self { thread, answers })
    }

    /// `profiles` are those whose passwords are listed after a change.
    pub(crate) fn request(&self, request: VaultRequest, profiles: Vec<ProfileId>) {
        let answers = self.answers.clone();
        self.thread.submit(move |lazy| {
            let vault = match lazy.vault() {
                Ok(vault) => vault,
                Err(error) => return answers.store(StorageEvent::VaultRefused(error.into())),
            };
            match perform(vault, request) {
                Ok(Some(event)) => answers.store(event),
                Ok(None) => answers.store(content(vault, &profiles)),
                Err(error) => answers.store(StorageEvent::VaultRefused(error)),
            }
        });
    }
}

/// `None` when the content may have changed.
fn perform(vault: &mut Vault, request: VaultRequest) -> Result<Option<StorageEvent>, VaultError> {
    match request {
        VaultRequest::Refresh => {}
        VaultRequest::Unlock(passphrase) => vault.unlock(&passphrase)?,
        VaultRequest::Lock => vault.lock(),
        VaultRequest::SetPassphrase(passphrase) => vault.set_passphrase(&passphrase)?,
        VaultRequest::Store(credential) => {
            vault.store(&credential)?;
        }
        VaultRequest::Delete(id) => vault.delete(id)?,
        VaultRequest::DeleteProfile(profile) => vault.delete_profile(profile)?,
        VaultRequest::Reset => vault.reset()?,
        VaultRequest::Reveal { ask, credential } => {
            let (credential, password) = vault.reveal(credential)?;
            return Ok(Some(StorageEvent::PasswordRevealed {
                ask,
                credential,
                password,
            }));
        }
        VaultRequest::DrawRandomBytes { ask, count } => {
            let bytes = random_bytes(count)?;
            return Ok(Some(StorageEvent::RandomBytesDrawn { ask, bytes }));
        }
        VaultRequest::Compare {
            ask,
            credential,
            password,
        } => {
            let (_, saved) = vault.reveal(credential)?;
            let same = saved == password;
            return Ok(Some(StorageEvent::PasswordCompared { ask, same }));
        }
    }
    Ok(None)
}

fn content(vault: &mut Vault, profiles: &[ProfileId]) -> StorageEvent {
    let state = vault.state();
    let list = |profile: &ProfileId| {
        // A locked vault has nothing to show, and says so with its state.
        vault.list(*profile).unwrap_or_default()
    };
    let credentials = profiles.iter().flat_map(list).collect();
    StorageEvent::VaultChanged { state, credentials }
}
