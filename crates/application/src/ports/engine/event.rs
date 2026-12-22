use super::{RequestId, Secret};
use solstice_domain::geometry::Point;
use solstice_domain::ids::{DownloadId, TabId};
use solstice_domain::page::{ConnectionSecurity, Disposition, MediaState};
use solstice_domain::permissions::PermissionKind;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DialogKind {
    Alert,
    Confirm,
    Prompt,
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
    /// Help text of the element under the pointer (its `title`).
    TooltipChanged {
        tab: TabId,
        text: Option<String>,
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
    /// The user changed the zoom of the site from inside the page, by turning the wheel with
    /// Control. The other pages of the site have changed with it.
    ZoomChanged {
        tab: TabId,
        factor: f64,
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
    /// The Tab key went past the last element of the page, or before the first one: what is
    /// around the page has the keyboard now.
    KeyboardReleased {
        tab: TabId,
        backwards: bool,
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
        /// The user just clicked or typed in this very document.
        user_gesture: bool,
    },
    AuthenticationAsked {
        request: RequestId,
        tab: TabId,
        /// What the server protects.
        url: String,
        /// It is something inside the page, such as a frame, rather than the page itself.
        embedded: bool,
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
    /// deletes the file. It also comes unasked, when a page or one of its frames calls `print()`.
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
        /// The site whose document leads there. It may be a frame of the page, or the page that
        /// opened this one. `None` when it belongs to no site, or when nobody knows.
        origin: Option<String>,
        /// The user just clicked, typed or chose an address; the page may have changed since.
        user_gesture: bool,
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
