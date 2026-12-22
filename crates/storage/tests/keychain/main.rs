//! What a vault expects of whoever keeps its key. The keychain of the system is held to it as much
//! as the one in memory, which takes its place in every other test.
#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

mod contract;
#[cfg(target_os = "linux")]
mod secret_service;
#[cfg(target_os = "linux")]
mod session;
#[cfg(target_os = "linux")]
mod system;

/// Makes a test of each promise of the contract, for the keychain that `$run` hands to it.
macro_rules! keeps_its_promises {
    ($run:ident) => {
        crate::keeps_its_promises! { $run:
            a_saved_key_comes_back,
            a_key_nobody_saved_is_absent_and_not_an_error,
            a_key_saved_again_replaces_the_first,
            a_deleted_key_is_absent,
            deleting_a_key_nobody_saved_is_no_error,
            each_vault_has_its_own_key,
            a_shut_keychain_is_an_error_and_not_an_absence,
        }
    };
    ($run:ident: $($promise:ident,)*) => {
        $(
            #[test]
            fn $promise() {
                $run(stringify!($promise), crate::contract::$promise);
            }
        )*
    };
}
use keeps_its_promises;

mod memory {
    use crate::contract::Keychain;
    use solstice_storage::{KeyStore, MemoryKeyStore};

    impl Keychain for MemoryKeyStore {
        fn keys(&self) -> &dyn KeyStore {
            self
        }

        fn shut(&self) {
            self.set_broken(true);
        }
    }

    fn promises(_name: &str, promise: fn(&dyn Keychain)) {
        promise(&MemoryKeyStore::default());
    }

    crate::keeps_its_promises!(promises);
}
