//! What sites are allowed to do.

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
