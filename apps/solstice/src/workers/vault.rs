//! The saved passwords, on their own thread: the keychain of the system may keep us waiting, and
//! deriving a key from a passphrase takes a while on purpose.

use super::Answers;
use solstice_application::effect::VaultRequest;
use solstice_application::event::StorageEvent;
use solstice_application::ports::storage::{PasswordVault, StorageError, VaultError, VaultState};
use solstice_domain::ids::ProfileId;
use solstice_storage::{Background, Vault, random_bytes};
use std::fmt;
use std::io;
use std::path::PathBuf;

type Open = Box<dyn Fn() -> Result<Vault, StorageError> + Send>;

/// Opened at the first request, on the thread.
struct Lazy {
    path: PathBuf,
    open: Open,
    vault: Option<Vault>,
}

impl fmt::Debug for Lazy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lazy")
            .field("path", &self.path)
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

    fn answer(&mut self, request: VaultRequest, profiles: &[ProfileId]) -> StorageEvent {
        // The only request that does without what is in the file.
        if request == VaultRequest::Reset
            && let Err(error) = self.reset()
            && self.vault.is_some()
        {
            return StorageEvent::VaultRefused(error);
        }
        let vault = match self.vault() {
            Ok(vault) => vault,
            Err(error) => return unreadable(error),
        };
        match perform(vault, request) {
            Ok(Some(event)) => return event,
            Ok(None) => {}
            Err(error) => return StorageEvent::VaultRefused(error),
        }
        match content(vault, profiles) {
            Ok(event) => event,
            Err(VaultError::Storage(error)) => {
                // Opened again at the next request: the file may have been put right by then.
                self.vault = None;
                unreadable(error)
            }
            Err(error) => StorageEvent::VaultRefused(error),
        }
    }

    /// Erases everything. A file of no use goes aside instead: emptying it takes reading it.
    fn reset(&mut self) -> Result<(), VaultError> {
        let opened = self.vault().map_err(VaultError::from);
        match opened.and_then(PasswordVault::reset) {
            // A new file would not fit on the disk either.
            Err(VaultError::Storage(error)) if error != StorageError::DiskFull => {}
            done => return done,
        }
        // Closed first: SQLite removes its journal by name, which would be that of the new file.
        self.vault = None;
        Vault::set_aside(&self.path);
        self.vault()?;
        Ok(())
    }
}

#[derive(Debug)]
pub(crate) struct Safe {
    thread: Background<Lazy>,
    answers: Answers,
}

impl Safe {
    /// `open` opens the vault that is at `path`, or makes a new one there.
    pub(crate) fn new(
        path: PathBuf,
        open: impl Fn() -> Result<Vault, StorageError> + Send + 'static,
        answers: Answers,
    ) -> io::Result<Self> {
        let lazy = Lazy {
            path,
            open: Box::new(open),
            vault: None,
        };
        let thread = Background::spawn("passwords", lazy)?;
        Ok(Self { thread, answers })
    }

    /// `profiles` are those whose passwords are listed after a change.
    pub(crate) fn request(&self, request: VaultRequest, profiles: Vec<ProfileId>) {
        let answers = self.answers.clone();
        self.thread
            .submit(move |lazy| answers.store(lazy.answer(request, &profiles)));
    }
}

/// `None` when the content may have changed.
fn perform(vault: &mut Vault, request: VaultRequest) -> Result<Option<StorageEvent>, VaultError> {
    match request {
        // Everything was erased before this.
        VaultRequest::Refresh | VaultRequest::Reset => {}
        VaultRequest::Unlock(passphrase) => vault.unlock(&passphrase)?,
        VaultRequest::Lock => vault.lock(),
        VaultRequest::SetPassphrase(passphrase) => vault.set_passphrase(&passphrase)?,
        VaultRequest::Store(credential) => {
            vault.store(&credential)?;
        }
        VaultRequest::Delete(id) => vault.delete(id)?,
        VaultRequest::DeleteProfile(profile) => vault.delete_profile(profile)?,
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

fn content(vault: &mut Vault, profiles: &[ProfileId]) -> Result<StorageEvent, VaultError> {
    let state = vault.state();
    if let VaultState::Unreadable(error) = state {
        return Err(error.into());
    }
    let mut credentials = Vec::new();
    for profile in profiles {
        // An empty list would tell the user that every password is gone.
        credentials.extend(vault.list(*profile)?);
    }
    Ok(StorageEvent::VaultChanged { state, credentials })
}

const fn unreadable(error: StorageError) -> StorageEvent {
    StorageEvent::VaultChanged {
        state: VaultState::Unreadable(error),
        credentials: Vec::new(),
    }
}
