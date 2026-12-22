//! The web engine: a set of live pages, each rendered to a picture.

use solstice_domain::geometry::{Point, Rect, Size};
use solstice_domain::ids::{CredentialId, DownloadId, ProfileId, TabId};
use solstice_domain::page::{ConnectionSecurity, Disposition, MediaState};
use solstice_domain::permissions::PermissionKind;
use std::path::PathBuf;
use zeroize::Zeroize;

/// Which storage a page uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StorageKind {
    Persistent(ProfileId),
    /// Kept in memory and forgotten when the last page using it closes.
    Ephemeral(ProfileId),
}

/// Correlates a question of the engine with the answer of the user. A question is dropped when its
/// page goes elsewhere or closes; an answer that comes later is ignored.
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

/// Styles and scripts injected in every document of a site and of its subdomains. Styles apply from
/// the start of the document. The script runs once the document is complete, out of reach of the
/// page's own scripts.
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
    /// Closes the page. One with unsaved changes asks first, with
    /// [`EngineEvent::LeavePageAsked`]; closing it a second time does not ask.
    /// [`EngineEvent::Closed`] tells when it is gone.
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
    /// Lays the page out for paper; answered by [`EngineEvent::PrintReady`].
    Print {
        tab: TabId,
    },
    /// Answered by [`EngineEvent::PdfSaved`].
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
    /// Fills the login form of the page, only if it still shows `origin`.
    FillCredentials {
        tab: TabId,
        credential: CredentialId,
        /// Where the credential belongs: `scheme://host[:port]`.
        origin: String,
        username: String,
        password: Secret,
    },
    /// Applies an editing command to what is focused or selected in the page.
    Edit {
        tab: TabId,
        command: EditCommand,
    },
    /// Replaces the misspelled word a context menu was opened on.
    ReplaceMisspelled {
        tab: TabId,
        word: String,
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
    /// No path means that the user cancelled.
    AnswerFiles {
        request: RequestId,
        paths: Vec<PathBuf>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditCommand {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    PasteAsPlainText,
    Delete,
    SelectAll,
}

/// What a page wants from the file system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileChoice {
    One,
    Several,
    Folder,
    Save { file_name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificateSummary {
    pub subject: String,
    pub issuer: String,
    /// Seconds since the Unix epoch.
    pub valid_until: i64,
    /// SHA-256 of the certificate, as upper-case pairs separated by colons.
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
    /// `count` is the total for the current document.
    RequestBlocked {
        tab: TabId,
        count: u32,
    },
    /// The page asked to open something; the application decides where, or not at all. Opening
    /// `url` as is, in the same storage, keeps the new page linked to its opener.
    OpenRequested {
        opener: TabId,
        url: String,
        disposition: Disposition,
        user_gesture: bool,
    },
    /// The page asked to be closed (`window.close()`); it lives on until [`EngineRequest::Close`].
    ClosedByPage {
        tab: TabId,
    },
    /// The page is gone, whoever asked for it. Nothing more is reported about it.
    Closed {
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
    /// The page wants files, or a place to save one.
    FilesAsked {
        request: RequestId,
        tab: TabId,
        choice: FileChoice,
        /// Accepted types as extensions with a leading dot; empty accepts everything.
        extensions: Vec<String>,
    },
    /// The page as a PDF ready to be handed to the print dialog of the system. The receiver
    /// deletes the file. On Linux it also comes unasked, when a page or one of its frames calls
    /// `print()`; on macOS such a call shows the dialog by itself.
    PrintReady {
        tab: TabId,
        path: PathBuf,
    },
    PdfSaved {
        tab: TabId,
        path: PathBuf,
        succeeded: bool,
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
        /// Empty when the page could not be captured.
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

/// Leaves no readable copy in freed memory.
impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize();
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
        /// Logical pixels; positive values move the content down and to the right.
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
    /// XKB key code on Linux, virtual key code on macOS; zero when unknown.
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
    /// Where text is being composed, in page coordinates, to place the window of an input method.
    fn composition_area(&self, _tab: TabId) -> Option<Rect> {
        None
    }
    /// Lets Chromium work for a slice of time and returns what happened since the last call. To be
    /// called when the engine asks for it, and at least about thirty times per second.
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
