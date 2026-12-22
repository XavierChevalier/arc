//! What sites are allowed to do.

mod grants;
mod origin;
mod policy;

pub use grants::{GrantError, Grants};
pub use origin::Origin;
pub use policy::{PermissionOutcome, PermissionRequest, decide, decide_together};

use crate::ids::ProfileId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionKind {
    Camera,
    Microphone,
    ScreenCapture,
    Geolocation,
    Notifications,
    ClipboardRead,
    MidiSysex,
    PointerLock,
    KeyboardLock,
    IdleDetection,
    StorageAccess,
    LocalFonts,
    WindowManagement,
    ProtectedMedia,
    MultipleDownloads,
    OpenExternalApp,
}

impl PermissionKind {
    pub const ALL: [Self; 16] = [
        Self::Camera,
        Self::Microphone,
        Self::ScreenCapture,
        Self::Geolocation,
        Self::Notifications,
        Self::ClipboardRead,
        Self::MidiSysex,
        Self::PointerLock,
        Self::KeyboardLock,
        Self::IdleDetection,
        Self::StorageAccess,
        Self::LocalFonts,
        Self::WindowManagement,
        Self::ProtectedMedia,
        Self::MultipleDownloads,
        Self::OpenExternalApp,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionDecision {
    Allow,
    Deny,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionGrant {
    pub profile: ProfileId,
    /// `scheme://host[:port]`
    pub origin: String,
    pub permission: PermissionKind,
    pub decision: PermissionDecision,
}
