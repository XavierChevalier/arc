//! A keyring of the desktop with nobody in front of it: what it asks is always refused.
//!
//! It cannot read what it keeps. Its half of the key exchange is the number one, so that whatever
//! the other half is, they agree on the same key each time: what comes in is good to give back.
#![expect(
    clippy::needless_pass_by_value,
    clippy::unused_self,
    clippy::used_underscore_binding,
    reason = "the protocol decides what these methods receive"
)]

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::fdo;
use zbus::object_server::{ObjectServer, SignalEmitter};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const ROOT: &str = "/org/freedesktop/secrets";
const COLLECTION: &str = "/org/freedesktop/secrets/collection/login";
const PROMPT: &str = "/org/freedesktop/secrets/prompt";
/// Where a prompt or an object would be.
const NOTHING: &str = "/";

type Attributes = HashMap<String, String>;
/// Session, initialisation vector, encrypted bytes, kind of content.
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

/// What stays when the service stops.
#[derive(Default)]
struct Drawer {
    kept: BTreeMap<u32, (Attributes, Secret)>,
    is_locked: bool,
    /// Those of an earlier run mean nothing to the next one.
    session: u32,
}

type Shared = Arc<Mutex<Drawer>>;

fn look(drawer: &Shared) -> MutexGuard<'_, Drawer> {
    drawer.lock().unwrap()
}

#[derive(Default)]
pub(crate) struct SecretService {
    drawer: Shared,
    running: Mutex<Option<Connection>>,
}

impl SecretService {
    pub(crate) fn started() -> Self {
        let service = Self::default();
        service.start();
        service
    }

    pub(crate) fn start(&self) {
        let drawer = || self.drawer.clone();
        look(&self.drawer).session += 1;
        let kept: Vec<_> = look(&self.drawer).kept.keys().copied().collect();
        let mut builder = Builder::session()
            .unwrap()
            .serve_at(ROOT, Service(drawer()))
            .unwrap()
            .serve_at(COLLECTION, Collection(drawer()))
            .unwrap()
            .serve_at(PROMPT, Prompt)
            .unwrap();
        for number in kept {
            let item = Item(drawer(), number);
            builder = builder.serve_at(path_of(number), item).unwrap();
        }
        let connection = builder.name("org.freedesktop.secrets").unwrap().build();
        *self.running.lock().unwrap() = Some(connection.unwrap());
    }

    pub(crate) fn stop(&self) {
        if let Some(connection) = self.running.lock().unwrap().take() {
            connection.close().unwrap();
        }
    }

    pub(crate) fn lock(&self) {
        look(&self.drawer).is_locked = true;
    }

    /// Puts something in the drawer before the service starts, as an earlier program did.
    pub(crate) fn keep(&self, attributes: &[(&str, &str)], vector: [u8; 16], encrypted: &[u8]) {
        let attributes = attributes.iter();
        let attributes = attributes.map(|(name, value)| ((*name).into(), (*value).into()));
        let secret = (
            path(NOTHING),
            vector.into(),
            encrypted.into(),
            "application/octet-stream".into(),
        );
        let mut drawer = look(&self.drawer);
        let number = drawer.next_number();
        drawer.kept.insert(number, (attributes.collect(), secret));
    }
}

impl Drawer {
    fn next_number(&self) -> u32 {
        self.kept.keys().last().map_or(1, |last| last + 1)
    }

    fn session(&self) -> OwnedObjectPath {
        path(&format!("{ROOT}/session/{}", self.session))
    }
}

fn path(path: &str) -> OwnedObjectPath {
    OwnedObjectPath::try_from(path).unwrap()
}

fn path_of(number: u32) -> OwnedObjectPath {
    path(&format!("{COLLECTION}/{number}"))
}

struct Service(Shared);

#[zbus::interface(name = "org.freedesktop.Secret.Service")]
impl Service {
    fn open_session(
        &self,
        algorithm: &str,
        _their_half: Value<'_>,
    ) -> fdo::Result<(OwnedValue, OwnedObjectPath)> {
        if algorithm != "dh-ietf1024-sha256-aes128-cbc-pkcs7" {
            return Err(fdo::Error::NotSupported("only encrypted sessions".into()));
        }
        let our_half = Value::from(vec![1_u8]).try_to_owned().unwrap();
        Ok((our_half, look(&self.0).session()))
    }

    /// Those that can be read, then those that are locked.
    fn search_items(&self, wanted: Attributes) -> (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) {
        let drawer = look(&self.0);
        let answers = |kept: &Attributes| wanted.iter().all(|(k, v)| kept.get(k) == Some(v));
        let found = drawer.kept.iter().filter(|(_, (kept, _))| answers(kept));
        let found = found.map(|(number, _)| path_of(*number)).collect();
        if drawer.is_locked {
            (Vec::new(), found)
        } else {
            (found, Vec::new())
        }
    }

    fn unlock(&self, objects: Vec<OwnedObjectPath>) -> (Vec<OwnedObjectPath>, OwnedObjectPath) {
        if look(&self.0).is_locked {
            (Vec::new(), path(PROMPT))
        } else {
            (objects, path(NOTHING))
        }
    }

    fn read_alias(&self, name: &str) -> OwnedObjectPath {
        path(if name == "default" {
            COLLECTION
        } else {
            NOTHING
        })
    }
}

struct Collection(Shared);

#[zbus::interface(name = "org.freedesktop.Secret.Collection")]
impl Collection {
    async fn create_item(
        &self,
        properties: HashMap<String, OwnedValue>,
        secret: Secret,
        _replace: bool,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> (OwnedObjectPath, OwnedObjectPath) {
        let attributes = &properties["org.freedesktop.Secret.Item.Attributes"];
        let attributes = attributes.try_clone().unwrap().try_into().unwrap();
        let number = {
            let mut drawer = look(&self.0);
            let number = drawer.next_number();
            drawer.kept.insert(number, (attributes, secret));
            number
        };
        let item = Item(self.0.clone(), number);
        server.at(path_of(number), item).await.unwrap();
        (path_of(number), path(NOTHING))
    }

    #[zbus(property)]
    fn locked(&self) -> bool {
        look(&self.0).is_locked
    }
}

struct Item(Shared, u32);

#[zbus::interface(name = "org.freedesktop.Secret.Item")]
impl Item {
    fn get_secret(&self, session: ObjectPath<'_>) -> fdo::Result<Secret> {
        let drawer = look(&self.0);
        let current = drawer.session();
        let kept = drawer.kept.get(&self.1).filter(|_| *session == **current);
        let kept = kept.ok_or_else(|| fdo::Error::Failed("no such session or item".into()));
        kept.map(|(_, (_, vector, encrypted, kind))| {
            (current, vector.clone(), encrypted.clone(), kind.clone())
        })
    }

    fn set_secret(&self, secret: Secret) {
        if let Some((_, kept)) = look(&self.0).kept.get_mut(&self.1) {
            *kept = secret;
        }
    }

    fn delete(&self) -> OwnedObjectPath {
        look(&self.0).kept.remove(&self.1);
        path(NOTHING)
    }

    #[zbus(property)]
    fn locked(&self) -> bool {
        look(&self.0).is_locked
    }
}

/// The question "may this be opened?", which nobody answers yes to.
struct Prompt;

#[zbus::interface(name = "org.freedesktop.Secret.Prompt")]
impl Prompt {
    async fn prompt(&self, _window: &str, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) {
        let dismissed = true;
        Self::completed(&emitter, dismissed, Value::from(""))
            .await
            .unwrap();
    }

    #[zbus(signal)]
    async fn completed(
        emitter: &SignalEmitter<'_>,
        dismissed: bool,
        result: Value<'_>,
    ) -> zbus::Result<()>;
}
