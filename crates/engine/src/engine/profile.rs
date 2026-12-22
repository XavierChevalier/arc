//! Files of a profile written before Chromium first opens it. Some of its services act as soon as
//! a profile opens, too early for the preferences set later.

use serde_json::{Value, json};
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const CENTURY: u64 = 100 * 366 * 24 * 3600;
/// Chromium counts seconds from 1601.
const FROM_1601_TO_1970: u64 = 11_644_473_600;

const PREFERENCES: &str = "Preferences";
const TRANSLATION_MODEL: &str = "Translate Ranker Model";
const TRANSLATION_MODEL_SOURCE: &str = "https://www.gstatic.com/chrome/intelligence/assist/ranker/\
     models/translate/2017/03/translate_ranker_model_20170329.pb.bin";

/// Where Chromium notes, in clear and for its own use, which sites were visited. It holds these
/// files open while it runs. Losing them costs a little time on the next visits.
const NOTES_ON_SITES: &[&str] = &[
    "DIPS",
    "Network Action Predictor",
    "Network Persistent State",
    "Reporting and NEL",
];
/// Asks for these notes to go as soon as Chromium lets go of them. A file, so that it holds even if
/// the browser is killed first.
const FORGET: &str = "Forget visits";

pub(crate) fn ask_to_forget_visits(directory: &Path) -> io::Result<()> {
    std::fs::create_dir_all(directory)?;
    std::fs::write(directory.join(FORGET), [])
}

/// To be called when Chromium does not use the profile.
pub(crate) fn forget_visits_if_asked(directory: &Path) -> io::Result<()> {
    if !directory.join(FORGET).exists() {
        return Ok(());
    }
    for name in NOTES_ON_SITES {
        for journal in ["-journal", "-wal", "-shm", ""] {
            remove(&directory.join(format!("{name}{journal}")))?;
        }
    }
    remove(&directory.join(FORGET))
}

fn remove(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Writes what is missing. A profile that was already used keeps its own preferences, except for
/// the permissions of sites: the application remembers those, and answers for the user.
pub(crate) fn prepare(directory: &Path) -> io::Result<()> {
    std::fs::create_dir_all(directory)?;
    forget_visits_if_asked(directory)?;
    let path = directory.join(PREFERENCES);
    match std::fs::read_to_string(&path) {
        Ok(preferences) => {
            if let Some(cleaned) = without_permissions(&preferences) {
                std::fs::write(path, cleaned)?;
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            std::fs::write(path, initial_preferences())?;
        }
        Err(error) => return Err(error),
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    std::fs::write(directory.join(TRANSLATION_MODEL), translation_model(now))
}

/// The preferences without what sites were allowed, or nothing if there is nothing to change.
fn without_permissions(preferences: &str) -> Option<String> {
    let mut preferences: Value = serde_json::from_str(preferences).ok()?;
    let settings = preferences
        .pointer_mut("/profile/content_settings")?
        .as_object_mut()?;
    settings.remove("exceptions")?;
    Some(preferences.to_string())
}

fn initial_preferences() -> String {
    json!({
        "alternate_error_pages": { "enabled": false },
        "browser": { "enable_spellchecking": false },
        // Our own history is the only one.
        "history": { "saving_disabled": true },
        "net": { "network_prediction_options": 2 },
        "safebrowsing": { "enabled": false, "enhanced": false },
        "search": { "suggest_enabled": false },
        "signin": { "allowed": false, "allowed_on_next_startup": false },
        // Chromium downloads these dictionaries as soon as a text field is used, even when the
        // spelling is not checked. The list falls back on the single one when it is empty.
        "spellcheck": { "dictionaries": [], "dictionary": "", "use_spelling_service": false },
        "translate": { "enabled": false },
    })
    .to_string()
}

/// Chromium downloads a model that helps to offer translations, even with translation disabled,
/// unless it already has a recent one. This one is empty and good for a hundred years.
fn translation_model(now: u64) -> Vec<u8> {
    let mut metadata = Message::default();
    metadata.number(2, FROM_1601_TO_1970 + now);
    metadata.bytes(3, TRANSLATION_MODEL_SOURCE.as_bytes());
    metadata.number(4, CENTURY);
    let mut translation = Message::default();
    translation.number(1, 1);
    translation.bytes(2, &[]);
    let mut model = Message::default();
    model.bytes(1, &metadata.0);
    model.bytes(2, &translation.0);
    model.0
}

/// The few parts of the protocol buffer format needed here.
#[derive(Default)]
struct Message(Vec<u8>);

impl Message {
    fn number(&mut self, field: u64, value: u64) {
        self.varint(field << 3);
        self.varint(value);
    }

    fn bytes(&mut self, field: u64, value: &[u8]) {
        self.varint(field << 3 | 2);
        self.varint(value.len() as u64);
        self.0.extend_from_slice(value);
    }

    fn varint(&mut self, mut value: u64) {
        while value > 0x7f {
            self.0.push((value & 0x7f) as u8 | 0x80);
            value >>= 7;
        }
        self.0.push(value as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_used_profile_keeps_its_preferences() {
        let directory = tempfile::tempdir().unwrap();
        prepare(directory.path()).unwrap();
        let preferences = directory.path().join(PREFERENCES);
        std::fs::write(&preferences, "{}").unwrap();
        prepare(directory.path()).unwrap();
        assert_eq!(std::fs::read_to_string(preferences).unwrap(), "{}");
    }

    #[test]
    fn the_notes_of_chromium_on_visited_sites_go_when_asked_and_only_then() {
        let directory = tempfile::tempdir().unwrap();
        let path = |name: &str| directory.path().join(name);
        for name in ["DIPS", "DIPS-journal", "Cookies"] {
            std::fs::write(path(name), "shop.example").unwrap();
        }
        prepare(directory.path()).unwrap();
        assert!(path("DIPS").exists());
        ask_to_forget_visits(directory.path()).unwrap();
        prepare(directory.path()).unwrap();
        assert!(!path("DIPS").exists() && !path("DIPS-journal").exists());
        assert!(path("Cookies").exists());
        std::fs::write(path("DIPS"), "news.example").unwrap();
        prepare(directory.path()).unwrap();
        assert!(path("DIPS").exists());
    }

    #[test]
    fn what_sites_were_allowed_is_not_kept_twice() {
        let used = r#"{"net":1,"profile":{"content_settings":{"exceptions":{"a":{}},"b":2}}}"#;
        let expected = json!({ "net": 1, "profile": { "content_settings": { "b": 2 } } });
        let cleaned = without_permissions(used).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&cleaned).unwrap(), expected);
        assert_eq!(without_permissions(&cleaned), None);
        assert_eq!(without_permissions("damaged"), None);
    }

    #[test]
    fn numbers_and_bytes_follow_the_protocol_buffer_format() {
        let mut message = Message::default();
        message.number(1, 300);
        message.bytes(2, b"hi");
        assert_eq!(message.0, [0x08, 0xac, 0x02, 0x12, 0x02, b'h', b'i']);
    }
}
