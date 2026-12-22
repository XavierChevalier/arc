use crate::ports::system::WindowPlacement;
use serde::{Deserialize, Serialize};
use solstice_domain::ids::{SpaceId, TabId};
use std::collections::BTreeMap;

/// The main windows, to find them again at the next launch. Private and mini windows are never
/// written.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub windows: Vec<SavedWindow>,
    /// The welcome page was seen to the end.
    pub welcomed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedWindow {
    pub space: SpaceId,
    /// The tab on screen in each space.
    #[serde(default)]
    pub active: BTreeMap<SpaceId, TabId>,
    #[serde(default)]
    pub sidebar_docked: bool,
    pub sidebar_width: f32,
    #[serde(default)]
    pub placement: Option<WindowPlacement>,
}
