//! What the settings page is in the middle of.

use super::Recording;
use crate::features::library::Clearing;
use solstice_domain::ids::{ProfileId, RuleId};
use solstice_domain::library::TimeRange;
use solstice_domain::routing::{MatchKind, PatternError, RouteTarget};
use solstice_domain::settings::{EngineDraft, EngineError};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsForm {
    pub engine: Option<EngineForm>,
    pub recording: Option<Recording>,
    pub rule: Option<RuleForm>,
    pub profile: Option<ProfileForm>,
    pub exception: SiteForm,
    /// Typed in the field above the shortcuts.
    pub shortcut_query: String,
    pub(super) clearing: Option<Clearing>,
    /// The user asked to make us the default browser, and waits for the answer of the system.
    pub(super) becoming_default: bool,
}

impl SettingsForm {
    /// What the user chose to clear. At first, what costs nothing: forgetting the cookies signs
    /// out of every site.
    pub fn clearing(&self) -> Clearing {
        self.clearing.unwrap_or(Clearing {
            range: TimeRange::LastHour,
            history: true,
            site_data: false,
            cache: true,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineForm {
    /// Id of the engine being changed; `None` for a new one.
    pub replacing: Option<String>,
    pub draft: EngineDraft,
    /// Shown after a first attempt to save.
    pub problem: Option<EngineError>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RuleForm {
    /// The rule being changed; `None` for a new one.
    pub replacing: Option<RuleId>,
    pub draft: RuleDraft,
    /// Shown after a first attempt to save.
    pub problem: Option<PatternError>,
}

/// A rule for links, as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleDraft {
    pub kind: MatchKind,
    pub pattern: String,
    pub target: RouteTarget,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileForm {
    /// The profile being renamed; `None` for a new one.
    pub replacing: Option<ProfileId>,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SiteForm {
    pub text: String,
    /// The last attempt to add it failed: this is not the name of a site.
    pub refused: bool,
}
