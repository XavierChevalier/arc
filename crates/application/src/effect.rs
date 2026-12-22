//! What the core asks the outside world to do. The runtime performs effects in order, through the
//! ports; none of them blocks the core.

use crate::asks::AskId;
use crate::ports::engine::{EngineRequest, Secret};
use crate::ports::storage::{
    DocumentKey, HistoryDeletion, HistoryQuery, NewCredential, PageDetails, Visit,
};
use crate::ports::system::{
    ClipboardContent, FetchRequest, FileDialog, Notification, WindowPlacement,
};
use crate::state::{Session, WindowKind};
use solstice_domain::canvas::Board;
use solstice_domain::credentials::NeverSave;
use solstice_domain::ids::{CredentialId, ProfileId, WindowId};
use solstice_domain::importing::ImportedVisit;
use solstice_domain::library::Download;
use solstice_domain::page::Zooms;
use solstice_domain::permissions::Grants;
use solstice_domain::routing::RoutingRule;
use solstice_domain::settings::Settings;
use solstice_domain::tweaks::Tweak;
use solstice_domain::workspace::Workspace;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Engine(EngineRequest),
    Save(Box<Document>),
    DeleteDocument(DocumentKey),
    /// The user erased something from this document: its previous copy, kept in case the present
    /// one is damaged, would still tell it. Comes after the save.
    ForgetPrevious(DocumentKey),
    History(HistoryRequest),
    Vault(VaultRequest),
    File(FileRequest),
    Window(WindowId, WindowRequest),
    System(SystemRequest),
    /// Everything is saved: the application can end.
    Quit,
}

/// A document with its content.
#[derive(Clone, Debug, PartialEq)]
pub enum Document {
    Workspace(Workspace),
    Settings(Settings),
    Tweaks(Vec<Tweak>),
    RoutingRules(Vec<RoutingRule>),
    Permissions(Grants),
    NeverSavePasswords(NeverSave),
    Zooms(Zooms),
    Downloads(Vec<Download>),
    Session(Session),
    Board(Board),
}

/// Answered, when there is something to answer, by a [`StorageEvent`](crate::event::StorageEvent).
#[derive(Clone, Debug, PartialEq)]
pub enum HistoryRequest {
    Record(Visit),
    Describe {
        profile: ProfileId,
        url: String,
        details: PageDetails,
    },
    Import {
        profile: ProfileId,
        visits: Vec<ImportedVisit>,
    },
    Search {
        ask: AskId,
        query: HistoryQuery,
    },
    Suggest {
        ask: AskId,
        profile: ProfileId,
        text: String,
        limit: usize,
    },
    Delete {
        profile: ProfileId,
        what: HistoryDeletion,
    },
}

/// Every change is followed by `VaultChanged`, every failure by `VaultRefused`. A vault that cannot
/// be read answers with its state, whatever it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultRequest {
    /// Asks for the state and the list.
    Refresh,
    Unlock(Secret),
    Lock,
    SetPassphrase(Secret),
    Store(NewCredential),
    Reveal {
        ask: AskId,
        credential: CredentialId,
    },
    /// Whether the saved password is this one.
    Compare {
        ask: AskId,
        credential: CredentialId,
        password: Secret,
    },
    /// To make a password of. Answered by `RandomBytesDrawn`; nothing is saved.
    DrawRandomBytes {
        ask: AskId,
        count: usize,
    },
    Delete(CredentialId),
    DeleteProfile(ProfileId),
    Reset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileRequest {
    /// Answered by `FileRead`, unless larger than `limit`.
    Read {
        ask: AskId,
        path: PathBuf,
        limit: usize,
    },
    /// Answered by `FileWritten`. Never replaces an existing file: picks a free name.
    Write {
        ask: AskId,
        path: PathBuf,
        bytes: Arc<[u8]>,
    },
    /// Writes in the pictures folder of the user, or the download folder.
    WritePicture {
        ask: AskId,
        file_name: String,
        png: Arc<[u8]>,
    },
    Delete(PathBuf),
    /// The names of what a directory holds, to avoid replacing anything. Answered by
    /// `DirectoryListed`, with nothing when the directory does not exist or cannot be read.
    ListDirectory {
        ask: AskId,
        path: PathBuf,
    },
    /// Keeps an image for a board. Answered by `AssetStored`, or refused when it is not one.
    StoreAsset {
        ask: AskId,
        bytes: Arc<[u8]>,
    },
    /// Deletes the images no board uses.
    KeepAssets(BTreeSet<String>),
    LookForBrowsers,
    /// Reads the database of another browser, without disturbing it.
    ReadBrowser {
        ask: AskId,
        path: PathBuf,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum WindowRequest {
    Open {
        kind: WindowKind,
        placement: Option<WindowPlacement>,
    },
    Close,
    /// Brings it to the front.
    Focus,
    SetTitle(String),
    Minimize,
    ToggleMaximized,
    SetFullscreen(bool),
    StartMoving,
    /// Takes the keyboard to another part of the window: a pane, the toolbar or the sidebar. Who
    /// has the keyboard is known outside of the core.
    MoveKeyboard(KeyboardMove),
}

/// Parts of a window follow each other in a circle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardMove {
    Next,
    Previous,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemRequest {
    Copy(ClipboardContent),
    CopySecret(Secret),
    /// Answered by `TextPasted`.
    Paste {
        ask: AskId,
    },
    /// Answered by `ImagePasted`.
    PasteImage {
        ask: AskId,
    },
    ShowDialog {
        ask: AskId,
        dialog: FileDialog,
    },
    Fetch {
        ask: AskId,
        request: FetchRequest,
    },
    CancelFetch(AskId),
    OpenAddress(String),
    OpenFile(PathBuf),
    RevealFile(PathBuf),
    /// Hands a PDF to the print dialog of the system, then deletes it.
    PrintFile(PathBuf),
    CheckDefaultBrowser,
    BecomeDefaultBrowser,
    Notify {
        ask: AskId,
        notification: Notification,
    },
    /// Downloads the filter lists again if they are old, and gives them to the engine.
    RefreshFilters,
}
