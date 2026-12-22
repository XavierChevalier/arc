//! Reading documents written by earlier versions.

use serde_json::Value;
use solstice_application::ports::storage::DocumentKey;

/// Turns the value of one version into the value of the next one.
pub type Migration = fn(Value) -> Result<Value, String>;

/// The steps from each version to the next, per kind of document.
///
/// The version of a document is the number of steps it went through: adding a step is all it
/// takes to change a format, and the two can never disagree.
#[derive(Clone, Debug, Default)]
pub struct Migrations(Vec<(&'static str, Migration)>);

impl Migrations {
    /// Appends a step for every document of the same kind as `key`.
    #[must_use]
    pub fn then(mut self, key: DocumentKey, step: Migration) -> Self {
        self.0.push((kind(key), step));
        self
    }

    pub(super) fn current_version(&self, key: DocumentKey) -> usize {
        self.steps(key).count()
    }

    pub(super) fn upgrade(
        &self,
        key: DocumentKey,
        version: usize,
        value: Value,
    ) -> Result<Value, String> {
        self.steps(key)
            .skip(version)
            .try_fold(value, |value, step| step(value))
    }

    fn steps(&self, key: DocumentKey) -> impl Iterator<Item = Migration> {
        let kind = kind(key);
        self.0
            .iter()
            .filter(move |(name, _)| *name == kind)
            .map(|(_, step)| *step)
    }
}

/// Also the start of the file name.
pub(super) const fn kind(key: DocumentKey) -> &'static str {
    match key {
        DocumentKey::Workspace => "workspace",
        DocumentKey::Settings => "settings",
        DocumentKey::Tweaks => "tweaks",
        DocumentKey::RoutingRules => "routing-rules",
        DocumentKey::Permissions => "permissions",
        DocumentKey::TrackerExceptions => "tracker-exceptions",
        DocumentKey::Downloads => "downloads",
        DocumentKey::WindowPlacement => "window-placement",
        DocumentKey::Board(_) => "board",
        DocumentKey::Note(_) => "note",
    }
}
