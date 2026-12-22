//! The definition of an action.

use super::{Platform, Shortcut};

/// Groups actions in the menus and in the shortcut settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Tabs,
    Spaces,
    Splits,
    Page,
    View,
    Windows,
    Library,
    Tweaks,
    Application,
}

/// Something the user can trigger from a menu, a shortcut or the command bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionDefinition {
    /// Stable: written in the settings of the user.
    pub id: &'static str,
    pub category: Category,
    /// Key of the label in the catalogue of texts. Numbered actions share one.
    pub label_key: &'static str,
    /// For actions that come in a series, such as "go to tab 3".
    pub number: Option<u8>,
    /// Words that find the action in the command bar, besides its label; lower case, in the
    /// languages of the interface.
    pub keywords: &'static str,
    /// Proposed by the command bar. The others only make sense from a key or a button.
    pub listed: bool,
    pub(super) macos: &'static str,
    pub(super) linux: &'static str,
}

impl ActionDefinition {
    /// The shortcuts of a fresh installation; the first one is the one to show.
    pub fn default_shortcuts(&self, platform: Platform) -> Vec<Shortcut> {
        // A test guarantees that every default can be read.
        Shortcut::parse_all(self.default_setting(platform), platform).unwrap_or_default()
    }

    pub(super) fn default_setting(&self, platform: Platform) -> &'static str {
        match platform {
            Platform::MacOs => self.macos,
            Platform::Linux => self.linux,
        }
    }
}
