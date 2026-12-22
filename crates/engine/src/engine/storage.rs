//! What pages keep on this machine: one storage per profile, plus one in memory for its private
//! pages.

use super::{profile, sites};
use crate::handlers::network::StorageEvents;
use crate::page::Shared;
use crate::process::switches::SPELLING;
use crate::strings::int;
use cef::{
    CefString, ImplPreferenceManager, ImplValue, RequestContext, RequestContextSettings, Value,
    request_context_create_context, value_create,
};
use solstice_application::ports::engine::{NetworkPolicy, StorageKind};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) struct Storages {
    directory: PathBuf,
    open: HashMap<StorageKind, Storage>,
}

struct Storage {
    context: RequestContext,
    /// Chromium reads the profile from the disk before it can be used.
    ready: Arc<AtomicBool>,
}

impl Storages {
    pub(crate) fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            open: HashMap::new(),
        }
    }

    /// The storage if it can be used now. Otherwise it is being opened: ask again later.
    pub(crate) fn get(
        &mut self,
        kind: StorageKind,
        shared: &Arc<Shared>,
    ) -> Option<RequestContext> {
        if !self.open.contains_key(&kind) {
            let ready = Arc::new(AtomicBool::new(false));
            let mut events = StorageEvents::new(Arc::clone(shared), Arc::clone(&ready));
            let settings = self.settings(kind);
            let prepared = self
                .directory(kind)
                .map_or(Ok(()), |place| profile::prepare(&place));
            if let Err(error) = prepared {
                tracing::warn!(%error, "a profile could not be prepared");
            }
            let context = request_context_create_context(Some(&settings), Some(&mut events))?;
            self.open.insert(kind, Storage { context, ready });
        }
        let storage = self.open.get(&kind)?;
        storage
            .ready
            .load(Ordering::Relaxed)
            .then(|| storage.context.clone())
    }

    pub(crate) fn existing(&self, kind: StorageKind) -> Option<&RequestContext> {
        self.open.get(&kind).map(|storage| &storage.context)
    }

    /// Lets go of the storages no page uses. Private ones are forgotten that way.
    pub(crate) fn keep(&mut self, used: &[StorageKind]) {
        self.open.retain(|kind, storage| {
            // One that is still opening is wanted by a page that does not exist yet.
            used.contains(kind) || !storage.ready.load(Ordering::Relaxed)
        });
    }

    pub(crate) fn apply(&self, wishes: &NetworkPolicy) {
        for storage in self
            .open
            .values()
            .filter(|storage| storage.ready.load(Ordering::Relaxed))
        {
            apply_preferences(&storage.context, wishes);
        }
    }

    pub(crate) fn close(&mut self) {
        self.open.clear();
    }

    /// Chromium notes which sites were visited, and so do we to know what to clear: that goes too,
    /// once it stops.
    pub(crate) fn forget_visits(&self, kind: StorageKind) {
        let Some(place) = self.directory(kind) else {
            return;
        };
        let asked =
            profile::ask_to_forget_visits(&place).and_then(|()| sites::ask_to_shorten(&place));
        if let Err(error) = asked {
            tracing::warn!(%error, "some visited sites may be remembered");
        }
    }

    /// To be called while Chromium uses none of these profiles: before the first one opens, in case
    /// the browser was killed the last time, and once Chromium stopped.
    pub(crate) fn sweep(&self) {
        for entry in std::fs::read_dir(&self.directory).into_iter().flatten() {
            let swept = entry.map(|entry| entry.path()).and_then(|place| {
                profile::forget_visits_if_asked(&place)?;
                sites::shorten_if_asked(&place)
            });
            if let Err(error) = swept {
                tracing::warn!(%error, "some visited sites are still remembered");
            }
        }
    }

    fn settings(&self, kind: StorageKind) -> RequestContextSettings {
        let cache_path = self
            .directory(kind)
            .map(|path| CefString::from(path.to_string_lossy().as_ref()))
            .unwrap_or_default();
        RequestContextSettings {
            cache_path,
            ..RequestContextSettings::default()
        }
    }

    fn directory(&self, kind: StorageKind) -> Option<PathBuf> {
        directory_of(&self.directory, kind)
    }
}

/// Chromium wants profiles side by side, right under its root.
pub(super) fn directory_of(root: &Path, kind: StorageKind) -> Option<PathBuf> {
    match kind {
        StorageKind::Persistent(profile) => Some(root.join(format!("profile-{}", profile.0))),
        StorageKind::Ephemeral(_) => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Preference {
    Flag(bool),
    Number(i32),
}

use Preference::{Flag, Number};

/// Chromium's own services: this browser has its own, or does not want any.
const FIXED: &[(&str, Preference)] = &[
    ("safebrowsing.enabled", Flag(false)),
    ("safebrowsing.enhanced", Flag(false)),
    ("safebrowsing.scout_reporting_enabled", Flag(false)),
    ("alternate_error_pages.enabled", Flag(false)),
    // Our own history is the only one.
    ("history.saving_disabled", Flag(true)),
    ("search.suggest_enabled", Flag(false)),
    ("signin.allowed", Flag(false)),
    ("signin.allowed_on_next_startup", Flag(false)),
    ("translate.enabled", Flag(false)),
    ("autofill.profile_enabled", Flag(false)),
    ("autofill.credit_card_enabled", Flag(false)),
    ("credentials_enable_service", Flag(false)),
    ("credentials_enable_autosignin", Flag(false)),
    ("browser.enable_spellchecking", Flag(SPELLING)),
    ("spellcheck.use_spelling_service", Flag(false)),
    // In case a page finds the way to it.
    ("printing.enabled", Flag(false)),
    // Neither looks up nor connects to a site before the user goes there.
    ("net.network_prediction_options", Number(2)),
    ("privacy_sandbox.m1.topics_enabled", Flag(false)),
    ("privacy_sandbox.m1.fledge_enabled", Flag(false)),
    ("privacy_sandbox.m1.ad_measurement_enabled", Flag(false)),
    ("url_keyed_anonymized_data_collection.enabled", Flag(false)),
];

const BLOCK_THIRD_PARTY: i32 = 1;
const ALLOW_COOKIES: i32 = 0;

fn chosen(wishes: &NetworkPolicy) -> [(&'static str, Preference); 2] {
    let cookies = if wishes.block_third_party_cookies {
        BLOCK_THIRD_PARTY
    } else {
        ALLOW_COOKIES
    };
    [
        ("profile.cookie_controls_mode", Number(cookies)),
        ("enable_do_not_track", Flag(wishes.global_privacy_control)),
    ]
}

pub(crate) fn apply_preferences(context: &RequestContext, wishes: &NetworkPolicy) {
    for (name, preference) in FIXED.iter().copied().chain(chosen(wishes)) {
        let name_there = CefString::from(name);
        // An empty text rather than none: without a place for its explanation, Chromium refuses.
        let mut problem = CefString::from("");
        let done = context.can_set_preference(Some(&name_there)) == 1
            && value(preference).is_some_and(|mut value| {
                context.set_preference(Some(&name_there), Some(&mut value), Some(&mut problem)) == 1
            });
        if !done {
            // Preferences come and go with versions of Chromium.
            tracing::warn!(name, %problem, "a preference could not be set");
        }
    }
}

fn value(preference: Preference) -> Option<Value> {
    let value = value_create()?;
    match preference {
        Flag(flag) => value.set_bool(int(flag)),
        Number(number) => value.set_int(number),
    };
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_domain::ids::ProfileId;

    #[test]
    fn a_private_storage_has_no_place_on_the_disk() {
        crate::process::load_for_a_test();
        let storages = Storages::new(PathBuf::from("/data"));
        let path = |kind| storages.settings(kind).cache_path.to_string();
        assert_eq!(
            path(StorageKind::Persistent(ProfileId(3))),
            "/data/profile-3"
        );
        assert_eq!(path(StorageKind::Ephemeral(ProfileId(3))), "");
    }

    #[test]
    fn third_party_cookies_follow_the_wish_of_the_user() {
        let wishes = NetworkPolicy {
            block_third_party_cookies: true,
            ..NetworkPolicy::default()
        };
        assert!(chosen(&wishes).contains(&("profile.cookie_controls_mode", Number(1))));
        let cookies = chosen(&NetworkPolicy::default());
        assert!(cookies.contains(&("profile.cookie_controls_mode", Number(0))));
    }
}
