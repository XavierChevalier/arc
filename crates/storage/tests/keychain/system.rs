//! The keychain of the system, on Linux: whatever answers to `org.freedesktop.secrets`.

use crate::contract::Keychain;
use crate::secret_service::SecretService;
use crate::session::apart;
use solstice_storage::{Key, KeyStore, SystemKeychain};

impl Keychain for SecretService {
    fn keys(&self) -> &dyn KeyStore {
        &SystemKeychain
    }

    fn shut(&self) {
        self.lock();
    }
}

fn promises(name: &str, promise: fn(&dyn Keychain)) {
    apart(&format!("system::{name}"), || {
        promise(&SecretService::started());
    });
}

crate::keeps_its_promises!(promises);

/// The names and the encoding below are those of every keychain in use: with others, the passwords
/// saved until now could no longer be read.
#[test]
fn a_key_kept_by_an_earlier_version_is_found() {
    const VECTOR: [u8; 16] = [9; 16];
    /// The bytes from 0 to 31, as the service receives them.
    const ENCRYPTED: [u8; 48] = [
        0xd9, 0xa9, 0x73, 0x51, 0x3c, 0xcd, 0x1e, 0x2d, 0xb0, 0x40, 0xe5, 0x24, 0xbf, 0x9f, 0x9c,
        0x0c, 0xac, 0x5d, 0x39, 0x38, 0xd2, 0xd6, 0xe5, 0x05, 0x7d, 0xd3, 0xb2, 0xf3, 0xda, 0x9c,
        0xd2, 0x65, 0xea, 0xf0, 0x42, 0x9a, 0x7d, 0x7e, 0x8c, 0x86, 0x42, 0xf2, 0xdd, 0x91, 0x1c,
        0xc3, 0x9b, 0x67,
    ];
    apart("system::a_key_kept_by_an_earlier_version_is_found", || {
        let service = SecretService::default();
        let names = [("service", "Solstice passwords"), ("username", "0f3a")];
        service.keep(&names, VECTOR, &ENCRYPTED);
        service.start();
        let bytes: Vec<u8> = (0..32).collect();
        assert_eq!(SystemKeychain.load("0f3a"), Ok(Key::from_bytes(&bytes)));
    });
}

/// The browser may start before the keyring, for instance with the session.
#[test]
fn a_keychain_that_comes_late_is_found() {
    apart("system::a_keychain_that_comes_late_is_found", || {
        let service = SecretService::default();
        assert!(SystemKeychain.load("0f3a").is_err());
        service.start();
        assert_eq!(SystemKeychain.load("0f3a"), Ok(None));
    });
}

#[test]
fn a_keychain_that_started_again_is_found() {
    apart("system::a_keychain_that_started_again_is_found", || {
        let service = SecretService::started();
        let key = Key::from_bytes(&[7; 32]).unwrap();
        SystemKeychain.save("0f3a", &key).unwrap();
        service.stop();
        service.start();
        assert_eq!(SystemKeychain.load("0f3a"), Ok(Some(key)));
    });
}
