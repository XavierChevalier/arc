//! The web engine: a set of live pages, each rendered to a picture.

use solstice_domain::geometry::{Point, Rect, Size};
use solstice_domain::ids::{CredentialId, DownloadId, ProfileId, TabId};
use solstice_domain::page::{ConnectionSecurity, Disposition, MediaState};
use solstice_domain::permissions::PermissionKind;
use std::path::PathBuf;

/// Which storage a page uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StorageKind {
    Persistent(ProfileId),
    /// Kept in memory and forgotten when the last page using it closes.
    Ephemeral(ProfileId),
}

/// Correlates a question of the engine with the answer of the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RequestId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaptureArea {
    Viewport,
    FullPage,
    /// In page pixels.
    Region {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
}

/// Styles and scripts injected in every document of a site.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Injection {
    pub host: String,
    pub css: String,
    pub script: String,
}

/// Privacy switches the engine applies to network requests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetworkPolicy {
    pub block_trackers: bool,
    pub tracker_exceptions: Vec<String>,
    pub block_third_party_cookies: bool,
    pub global_privacy_control: bool,
}

/// Orders to the engine. Unknown pages are ignored: a page may close at any time.
#[derive(Clone, Debug, PartialEq)]
pub enum EngineRequest {
    Open {
        tab: TabId,
        url: String,
        storage: StorageKind,
    },
    Close {
        tab: TabId,
    },
    Navigate {
        tab: TabId,
        url: String,
    },
    Back {
        tab: TabId,
    },
    Forward {
        tab: TabId,
    },
    Reload {
        tab: TabId,
        ignore_cache: bool,
    },
    Stop {
        tab: TabId,
    },
    /// Hidden pages stop painting.
    SetVisible {
        tab: TabId,
        visible: bool,
    },
    Resize {
        tab: TabId,
        size: Size,
        scale: f32,
    },
    Focus {
        tab: TabId,
        focused: bool,
    },
    SetZoom {
        tab: TabId,
        factor: f64,
    },
    SetMuted {
        tab: TabId,
        muted: bool,
    },
    Find {
        tab: TabId,
        query: String,
        forward: bool,
        next: bool,
    },
    StopFinding {
        tab: TabId,
    },
    Print {
        tab: TabId,
    },
    SavePdf {
        tab: TabId,
        path: PathBuf,
    },
    Download {
        tab: TabId,
        url: String,
    },
    ViewSource {
        tab: TabId,
    },
    ToggleDevTools {
        tab: TabId,
    },
    Capture {
        tab: TabId,
        area: CaptureArea,
    },
    /// Plays or pauses the main media element.
    TogglePlayback {
        tab: TabId,
    },
    ExitFullscreen {
        tab: TabId,
    },
    /// Replaces every injection; applied to open pages as well.
    SetInjections(Vec<Injection>),
    SetNetworkPolicy(NetworkPolicy),
    /// Lets the user point at an element; answered by [`EngineEvent::ElementPicked`].
    StartPicking {
        tab: TabId,
    },
    StopPicking {
        tab: TabId,
    },
    FillCredentials {
        tab: TabId,
        credential: CredentialId,
    },
    AnswerPermission {
        request: RequestId,
        allow: bool,
    },
    AnswerAuthentication {
        request: RequestId,
        credentials: Option<(String, String)>,
    },
    /// Overrides a certificate error for this session only.
    AnswerCertificate {
        request: RequestId,
        proceed: bool,
    },
    AnswerLeavePage {
        request: RequestId,
        leave: bool,
    },
    AnswerDialog {
        request: RequestId,
        accept: bool,
        text: Option<String>,
    },
    AcceptDownload {
        download: DownloadId,
        path: PathBuf,
    },
    PauseDownload(DownloadId),
    ResumeDownload(DownloadId),
    CancelDownload(DownloadId),
    ClearData {
        profile: ProfileId,
        origin: Option<String>,
        cookies: bool,
        cache: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DialogKind {
    Alert,
    Confirm,
    Prompt,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificateSummary {
    pub subject: String,
    pub issuer: String,
    pub valid_until: i64,
    pub fingerprint: String,
}

/// What the page under the pointer is, when a context menu is asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContextTarget {
    pub position: Point,
    pub link: Option<String>,
    pub image: Option<String>,
    pub selection: Option<String>,
    pub editable: bool,
    pub misspelled: Option<String>,
    pub spelling_suggestions: Vec<String>,
}

/// Facts reported by the engine.
#[derive(Clone, Debug, PartialEq)]
pub enum EngineEvent {
    TitleChanged {
        tab: TabId,
        title: String,
    },
    FaviconChanged {
        tab: TabId,
        url: Option<String>,
    },
    /// The address changed; `in_page` for history API and fragment navigations.
    Navigated {
        tab: TabId,
        url: String,
        in_page: bool,
        security: ConnectionSecurity,
    },
    LoadingChanged {
        tab: TabId,
        loading: bool,
        can_go_back: bool,
        can_go_forward: bool,
    },
    Progress {
        tab: TabId,
        progress: f32,
    },
    LoadFailed {
        tab: TabId,
        code: i32,
        name: String,
        url: String,
    },
    Crashed {
        tab: TabId,
    },
    AudibleChanged {
        tab: TabId,
        audible: bool,
    },
    MediaChanged {
        tab: TabId,
        media: Option<MediaState>,
    },
    LinkHovered {
        tab: TabId,
        url: Option<String>,
    },
    FindProgress {
        tab: TabId,
        current: u32,
        total: u32,
    },
    FullscreenChanged {
        tab: TabId,
        fullscreen: bool,
    },
    RequestBlocked {
        tab: TabId,
        count: u32,
    },
    /// The page asked to open something; the application decides where, or not at all.
    OpenRequested {
        opener: TabId,
        url: String,
        disposition: Disposition,
        user_gesture: bool,
    },
    /// A top-level navigation started by the page is on hold until the application rules.
    ClosedByPage {
        tab: TabId,
    },
    ContextMenu {
        tab: TabId,
        target: ContextTarget,
    },
    PermissionAsked {
        request: RequestId,
        tab: TabId,
        origin: String,
        permissions: Vec<PermissionKind>,
    },
    AuthenticationAsked {
        request: RequestId,
        tab: TabId,
        host: String,
        realm: String,
        proxy: bool,
    },
    CertificateRejected {
        request: RequestId,
        tab: TabId,
        url: String,
        name: String,
        certificate: Option<CertificateSummary>,
    },
    LeavePageAsked {
        request: RequestId,
        tab: TabId,
    },
    DialogAsked {
        request: RequestId,
        tab: TabId,
        kind: DialogKind,
        origin: String,
        message: String,
        default_text: String,
    },
    LoginSubmitted {
        tab: TabId,
        origin: String,
        username: String,
        password: Secret,
    },
    LoginFormFound {
        tab: TabId,
        origin: String,
    },
    ElementPicked {
        tab: TabId,
        selector: Option<String>,
    },
    Captured {
        tab: TabId,
        png: Vec<u8>,
    },
    DownloadOffered {
        download: DownloadId,
        tab: TabId,
        url: String,
        file_name: String,
        mime_type: String,
        total_bytes: Option<u64>,
    },
    DownloadProgress {
        download: DownloadId,
        received_bytes: u64,
        total_bytes: Option<u64>,
        state: TransferState,
    },
    ExternalProtocol {
        tab: TabId,
        url: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TransferState {
    Running,
    Paused,
    Completed,
    Cancelled,
    Interrupted,
}

/// A password in transit. Its `Debug` form never shows it, so it cannot leak through logs.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// Input forwarded to a page, in page coordinates (logical pixels).
#[derive(Clone, Debug, PartialEq)]
pub enum PageInput {
    PointerMoved {
        position: Point,
        modifiers: Modifiers,
        buttons: Buttons,
    },
    PointerLeft,
    PointerPressed {
        position: Point,
        button: Button,
        clicks: u8,
        modifiers: Modifiers,
    },
    PointerReleased {
        position: Point,
        button: Button,
        clicks: u8,
        modifiers: Modifiers,
    },
    Wheel {
        position: Point,
        delta: Point,
        precise: bool,
        modifiers: Modifiers,
    },
    Key(KeyInput),
    /// Text being composed with an input method.
    Compose {
        text: String,
        cursor: Option<(usize, usize)>,
    },
    Commit {
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyInput {
    pub pressed: bool,
    pub repeat: bool,
    /// Windows virtual key code, the vocabulary Chromium speaks on every platform.
    pub virtual_key: u16,
    pub native_key: u32,
    /// Text produced by the key, if any.
    pub text: Option<String>,
    pub modifiers: Modifiers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Left,
    Middle,
    Right,
    Back,
    Forward,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each modifier is held or not"
)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    /// Command on macOS, Super elsewhere.
    pub meta: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Buttons {
    pub left: bool,
    pub middle: bool,
    pub right: bool,
}

/// Pointer shape requested by a page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cursor {
    #[default]
    Default,
    Pointer,
    Text,
    Move,
    Grab,
    Grabbing,
    NotAllowed,
    Crosshair,
    Wait,
    Progress,
    Help,
    ResizeHorizontal,
    ResizeVertical,
    ResizeDiagonalDown,
    ResizeDiagonalUp,
    ZoomIn,
    ZoomOut,
    Hidden,
}

/// A freshly painted picture of a page. Pixels are premultiplied BGRA.
#[derive(Clone, Copy, Debug)]
pub struct PageFrame<'a> {
    pub tab: TabId,
    pub layer: FrameLayer,
    pub width: u32,
    pub height: u32,
    pub pixels: &'a [u8],
    /// Areas that changed since the previous frame, in physical pixels.
    pub damage: &'a [[u32; 4]],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrameLayer {
    View,
    /// A drop-down drawn over the page (`<select>`); `None` once it closes.
    Popup(Option<Rect>),
}

/// Receives pictures as Chromium paints them.
pub trait FrameSink {
    fn paint(&mut self, frame: PageFrame<'_>);
}

pub trait WebEngine {
    fn request(&mut self, request: EngineRequest);
    /// Kept apart from [`Self::request`]: input takes the shortest path to the page.
    fn input(&mut self, tab: TabId, input: PageInput);
    fn cursor(&self, tab: TabId) -> Cursor;
    /// Lets Chromium work for a slice of time and returns what happened since the last call.
    fn pump(&mut self, frames: &mut dyn FrameSink) -> Vec<EngineEvent>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_never_shows_up_in_debug_output() {
        let event = EngineEvent::LoginSubmitted {
            tab: TabId(1),
            origin: "https://example.com".into(),
            username: "ada".into(),
            password: Secret::new("hunter2"),
        };
        assert!(!format!("{event:?}").contains("hunter2"));
    }
}
