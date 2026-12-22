//! What reaches the core.

use crate::asks::AskId;
use crate::command::Command;
use crate::features::import::ImportSource;
use crate::ports::engine::{EngineEvent, Secret};
use crate::ports::storage::{
    HistoryPage, RandomBytes, SaveFailure, StorageError, VaultError, VaultState,
};
use crate::ports::system::{SystemEvent, WindowPlacement};
use solstice_domain::credentials::CredentialSummary;
use solstice_domain::geometry::Size;
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::importing::ImportedData;
use solstice_domain::library::HistoryEntry;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The user asked for something in a window.
    Command(WindowId, Command),
    Engine(EngineEvent),
    System(SystemEvent),
    Storage(StorageEvent),
    Window(WindowId, WindowEvent),
    /// Sent every few seconds, for what depends on time passing.
    Tick,
}

#[derive(Clone, Debug, PartialEq)]
pub enum WindowEvent {
    /// The inside of the window, in logical pixels.
    Resized {
        size: Size,
        scale: f32,
    },
    Focused(bool),
    /// Nobody can see the window any more, or somebody can again.
    Covered(bool),
    /// Rare: once the window rests, not at every pixel.
    Placed(WindowPlacement),
    /// The user closed the window with the controls of the system.
    CloseRequested,
    /// The keyboard went to a page, or to the interface.
    PageFocused(Option<TabId>),
}

/// Answers of the threads that own the durable data.
#[derive(Clone, Debug, PartialEq)]
pub enum StorageEvent {
    HistoryFound {
        ask: AskId,
        page: HistoryPage,
    },
    HistorySuggested {
        ask: AskId,
        entries: Vec<HistoryEntry>,
    },
    /// Every password of every profile, without the secrets. Sent at start and after a change.
    VaultChanged {
        state: VaultState,
        credentials: Vec<CredentialSummary>,
    },
    VaultRefused(VaultError),
    PasswordRevealed {
        ask: AskId,
        credential: CredentialSummary,
        password: Secret,
    },
    /// The password of a login that was just submitted is the one already saved, or not.
    PasswordCompared {
        ask: AskId,
        same: bool,
    },
    RandomBytesDrawn {
        ask: AskId,
        bytes: RandomBytes,
    },
    AssetStored {
        ask: AskId,
        name: String,
        /// Pixels.
        size: Size,
    },
    FileRead {
        ask: AskId,
        bytes: Vec<u8>,
    },
    FileWritten {
        ask: AskId,
        path: PathBuf,
    },
    /// A file could not be read or written, or is not what it should be.
    FileRefused {
        ask: AskId,
        reason: String,
    },
    DirectoryListed {
        ask: AskId,
        names: Vec<String>,
    },
    TextPasted {
        ask: AskId,
        text: Option<String>,
    },
    /// A PNG file, if the clipboard has a picture.
    ImagePasted {
        ask: AskId,
        png: Option<Vec<u8>>,
    },
    BrowsersFound(Vec<ImportSource>),
    BrowserRead {
        ask: AskId,
        data: ImportedData,
    },
    /// The history could not be changed: what was to disappear is still there, or what was to come
    /// did not.
    HistoryRefused(StorageError),
    NotSaved(SaveFailure),
}
