//! The operating system: clipboard, dialogs, files, notifications, preferences, network fetches.
//!
//! Nothing here makes the interface wait. What takes time is asked with an identifier chosen by
//! the caller, and answered later by a [`SystemEvent`].

use super::engine::EditCommand;
use serde::{Deserialize, Serialize};
use solstice_domain::geometry::Rect;
use solstice_domain::shortcuts::Shortcut;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Identifies something asked to the system, to recognise its answer. Unique among pending asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AskId(pub u64);

/// What the system reports, in answer to a request or on its own.
#[derive(Clone, Debug, PartialEq)]
pub enum SystemEvent {
    /// Empty when the user cancelled.
    FilesChosen {
        ask: AskId,
        paths: Vec<PathBuf>,
    },
    Fetched {
        ask: AskId,
        result: Result<Fetched, FetchError>,
    },
    /// Another application, or a second launch of this one, wants these opened. Already checked:
    /// absolute web or `file` addresses. Empty when the user merely launched us again.
    AddressesReceived(Vec<String>),
    PreferencesChanged(SystemPreferences),
    NotificationClicked(AskId),
    DefaultBrowserChecked(DefaultBrowser),
    /// An entry of the native menu bar; carries the id of an action.
    MenuChosen(String),
    /// An entry of the Edit menu, for whatever has the keyboard. The shell knows what it is.
    EditChosen(EditCommand),
    /// A character picked in a palette of the system, or words it heard: text that no key typed,
    /// for whatever has the keyboard. The shell knows what it is.
    TextChosen(String),
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SystemError {
    /// The address or the path is not something we agree to hand to the system.
    #[error("“{0}” cannot be opened safely")]
    Refused(String),
    #[error("this system does not offer that")]
    Unsupported,
    #[error("{0}")]
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardContent {
    Text(String),
    /// `text` is what applications without rich text paste.
    Html {
        html: String,
        text: String,
    },
    /// A PNG file.
    Image(Vec<u8>),
}

pub trait Clipboard {
    fn read_text(&mut self) -> Result<Option<String>, SystemError>;
    fn read_html(&mut self) -> Result<Option<String>, SystemError>;
    /// The picture as a PNG file.
    fn read_image(&mut self) -> Result<Option<Vec<u8>>, SystemError>;
    fn write(&mut self, content: ClipboardContent) -> Result<(), SystemError>;
    /// For passwords: asks clipboard managers not to remember it.
    fn write_secret(&mut self, text: &str) -> Result<(), SystemError>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileFilter {
    /// Shown to the user.
    pub name: String,
    /// Without the dot.
    pub extensions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileDialogKind {
    OpenFile,
    OpenFiles,
    OpenDirectory,
    Save { file_name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDialog {
    pub kind: FileDialogKind,
    pub title: String,
    pub directory: Option<PathBuf>,
    pub filters: Vec<FileFilter>,
}

pub trait FileDialogs {
    /// Answered by [`SystemEvent::FilesChosen`].
    fn show(&mut self, ask: AskId, dialog: FileDialog);
}

/// Why a file is fetched. Decides how large and how slow it may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FetchPurpose {
    SearchSuggestions,
    Favicon,
    Feed,
    FilterList,
}

impl FetchPurpose {
    pub const fn max_bytes(self) -> u64 {
        const KIB: u64 = 1024;
        const MIB: u64 = 1024 * KIB;
        match self {
            Self::SearchSuggestions => 256 * KIB,
            Self::Favicon => MIB,
            Self::Feed => 8 * MIB,
            Self::FilterList => 32 * MIB,
        }
    }

    /// For the whole exchange, redirects included.
    pub const fn timeout(self) -> Duration {
        Duration::from_secs(match self {
            Self::SearchSuggestions => 3,
            Self::Favicon => 10,
            Self::Feed => 20,
            Self::FilterList => 90,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchRequest {
    pub url: String,
    pub purpose: FetchPurpose,
    /// The page that gave the address, when the user did not choose it. Such an address may not
    /// reach the private network, except the host of the page itself.
    pub from_page: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    /// After redirects.
    pub url: String,
    /// Lower case, without parameters; empty when the server did not say.
    pub mime_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FetchError {
    #[error("the address is not valid")]
    InvalidAddress,
    #[error("the address is not secure")]
    NotSecure,
    #[error("the address belongs to a private network")]
    PrivateAddress,
    #[error("too many redirects")]
    TooManyRedirects,
    #[error("the server answered {0}")]
    Status(u16),
    #[error("the file is too large")]
    TooLarge,
    #[error("the server took too long")]
    TimedOut,
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Network(String),
}

/// Fetches made by the browser itself, without cookies and outside any profile.
pub trait Fetcher {
    /// Answered by exactly one [`SystemEvent::Fetched`], even when cancelled.
    fn fetch(&mut self, ask: AskId, request: FetchRequest);
    fn cancel(&mut self, ask: AskId);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DefaultBrowser {
    Yes,
    No,
    /// The system does not tell.
    Unknown,
}

/// Hands things over to other applications.
pub trait Desktop {
    /// Opens an address in the application registered for its scheme (`mailto:`, `tel:`…).
    fn open_address(&self, url: &str) -> Result<(), SystemError>;
    fn open_file(&self, path: &Path) -> Result<(), SystemError>;
    /// Shows the file in the file manager.
    fn reveal_file(&self, path: &Path) -> Result<(), SystemError>;
    /// Answered by [`SystemEvent::DefaultBrowserChecked`].
    fn check_default_browser(&self);
    /// Answered the same way. The system may ask the user to confirm after the answer.
    fn become_default_browser(&self);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notification {
    pub title: String,
    pub body: String,
}

pub trait Notifier {
    /// A click is reported by [`SystemEvent::NotificationClicked`]. Using the id of a visible
    /// notification replaces it.
    fn notify(&mut self, ask: AskId, notification: Notification);
    fn withdraw(&mut self, ask: AskId);
}

/// Where a window was, to put it back there next time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowPlacement {
    /// While neither maximized nor full screen. In logical pixels.
    pub frame: Rect,
    pub maximized: bool,
    pub fullscreen: bool,
}

/// Choices the user made for the whole system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemPreferences {
    pub dark: bool,
    pub reduced_motion: bool,
    /// Language tag such as `fr-CA`.
    pub locale: String,
}

impl Default for SystemPreferences {
    fn default() -> Self {
        Self {
            dark: false,
            reduced_motion: false,
            locale: "en-US".into(),
        }
    }
}

pub trait Preferences {
    /// Later changes come as [`SystemEvent::PreferencesChanged`].
    fn preferences(&self) -> SystemPreferences;
}

/// A menu of the bar that macOS shows at the top of the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub title: String,
    pub role: MenuRole,
    pub entries: Vec<MenuEntry>,
}

/// Menus the system completes by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MenuRole {
    #[default]
    Ordinary,
    /// Receives the list of windows.
    Windows,
    /// Receives the search field.
    Help,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    /// Answered by [`SystemEvent::MenuChosen`] with this identifier.
    Action {
        id: String,
        label: String,
        shortcut: Option<Shortcut>,
        enabled: bool,
        /// For entries with a tick.
        checked: Option<bool>,
    },
    /// The system does the work.
    System {
        item: SystemItem,
        label: String,
    },
    Submenu(Menu),
    Separator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SystemItem {
    /// For the text that has the keyboard, be it in a dialog of the system. In our windows it is
    /// answered by [`SystemEvent::EditChosen`].
    Edit(EditCommand),
    Services,
    HideApplication,
    HideOthers,
    ShowAll,
    Minimize,
    Zoom,
    BringAllToFront,
}

pub trait MenuBar {
    /// Replaces the whole bar. The first menu belongs to the application.
    fn show(&mut self, menus: &[Menu]);
}
