use super::{RequestId, Secret, StorageKind};
use solstice_domain::geometry::{Point, Size};
use solstice_domain::ids::{CredentialId, DownloadId, ProfileId, TabId};
use solstice_domain::page::Zooms;
use std::path::PathBuf;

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
    /// Nobody sees the page until [`Self::SetVisible`] says so, wherever it was opened from.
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
    /// Shows in the developer tools the element at a place of the page, in logical pixels. Asks
    /// for them with [`EngineEvent::OpenRequested`], even when they are open: it is for the
    /// application to bring them on screen.
    Inspect {
        tab: TabId,
        position: Point,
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
    /// The colour scheme pages are asked to follow (`prefers-color-scheme`).
    SetColorScheme {
        tab: TabId,
        dark: bool,
    },
    /// Links the user follows out of this site do not replace the page: they are reported by
    /// [`EngineEvent::OpenRequested`](super::EngineEvent::OpenRequested) as a preview. `None`
    /// lifts the rule. Sites are compared as [`solstice_domain::web_address::site_of`] does.
    KeepOnSite {
        tab: TabId,
        site: Option<String>,
    },
    /// Makes the main video of the page fill its whole area, for the mini player; undone when
    /// `isolated` is false.
    IsolateVideo {
        tab: TabId,
        isolated: bool,
    },
    /// Replaces every injection; applied to open pages as well.
    SetInjections(Vec<Injection>),
    SetNetworkPolicy(NetworkPolicy),
    /// How large each site is shown, in place of what was said before; applied to open pages as
    /// well. A zoom is not that of a page: Chromium shows all those of a host at the same size.
    SetZooms(Zooms),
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
        credentials: Option<(String, Secret)>,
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
    /// Whatever is asked for besides, the engine forgets that it visited these sites.
    ClearData {
        profile: ProfileId,
        origin: Option<String>,
        cookies: bool,
        cache: bool,
    },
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
