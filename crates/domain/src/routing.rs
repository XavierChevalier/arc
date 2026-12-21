//! "Links that match X open in Y."

use crate::ids::{RuleId, SpaceId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MatchKind {
    Contains,
    /// The host itself or any of its sub-domains.
    Host,
    Prefix,
    Regex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RouteTarget {
    Space(SpaceId),
    MiniWindow,
    ActiveSpace,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingRule {
    pub id: RuleId,
    pub kind: MatchKind,
    pub pattern: String,
    pub target: RouteTarget,
    pub enabled: bool,
}
