//! Short messages at the edge of a window. They leave by themselves.

use crate::command::Command;
use crate::core::Context;
use crate::ports::storage::StorageError;
use solstice_domain::ids::ToastId;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToastCommand {
    Dismiss(ToastId),
    /// Runs the command offered by the toast.
    Act(ToastId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub id: ToastId,
    pub message: Message,
    /// What the button of the toast does.
    pub offer: Option<(Offer, Command)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Offer {
    Undo,
    Show,
    Open,
    Retry,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    AddressCopied,
    MarkdownCopied,
    TextCopied,
    PasswordCopied,
    PasswordSaved,
    TabsArchived(usize),
    TabsSorted,
    LinkOpenedIn {
        space: String,
    },
    DownloadStarted {
        file_name: String,
    },
    DownloadFinished {
        file_name: String,
    },
    DownloadFailed {
        file_name: String,
    },
    PictureCopied,
    PictureSaved {
        path: PathBuf,
    },
    PictureAdded {
        board: String,
    },
    PdfSaved {
        path: PathBuf,
    },
    TweakCopied,
    TweaksAdded(usize),
    BookmarksImported {
        tabs: usize,
    },
    HistoryImported {
        pages: usize,
    },
    BookmarksExported {
        path: PathBuf,
    },
    /// A page tried to open something without a click.
    PopupBlocked {
        host: String,
    },
    /// A page took the whole window. Nothing else tells it from a picture of the browser.
    PageCoversWindow {
        /// `None` for an address without a host.
        host: Option<String>,
    },
    DataCleared,
    DefaultBrowser,
    Problem(Problem),
}

/// Something that did not work, and that the user can do something about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    FavoritesFull,
    FolderTooDeep,
    SplitFull,
    LastSpace,
    /// The profile is still used by a space.
    ProfileInUse,
    BlankName,
    AddressRefused,
    ClipboardEmpty,
    NotATweak,
    ImageUnreadable,
    CaptureFailed,
    /// Only pages of the web have a picture.
    NothingToCapture,
    PdfFailed,
    VaultLocked,
    /// The system does not give the key of the passwords.
    NoKeychain,
    VaultKeyLost,
    /// Somebody changed a saved password outside of the browser.
    PasswordAltered,
    /// The disk does not give the passwords, or does not take them.
    VaultOnDisk(StorageError),
    /// A document could not be saved.
    NotSaved(StorageError),
    /// A damaged document was replaced by its previous version.
    Recovered,
    /// A document had no usable version, and starts over.
    StartedOver,
    /// The history could not be opened: what is visited goes with the session.
    HistoryNotKept(StorageError),
    /// Pages of the history are still there, or did not come.
    HistoryUnchanged(StorageError),
    /// Another browser gave its bookmarks, and not its history.
    HistoryLeftBehind,
    /// Links still open elsewhere, although the user asked for them.
    NotDefaultBrowser,
    System(String),
}

impl Message {
    pub const fn is_problem(&self) -> bool {
        matches!(self, Self::Problem(_) | Self::DownloadFailed { .. })
    }
}

/// More than this and the oldest leaves.
const MOST: usize = 4;

/// Shows a message in the current window.
pub(crate) fn show(ctx: &mut Context<'_>, message: Message, offer: Option<(Offer, Command)>) {
    let id = ctx.state.ids.allocate();
    let Some(window) = ctx.window_mut() else {
        return;
    };
    // Saying the same thing twice would only move the messages around.
    window.toasts.retain(|toast| toast.message != message);
    window.toasts.push(Toast { id, message, offer });
    while window.toasts.len() > MOST {
        // A page can cause as many messages as it wants: none may hide who covers the window.
        let covers = |toast: &Toast| matches!(toast.message, Message::PageCoversWindow { .. });
        let oldest = window.toasts.iter().position(|toast| !covers(toast));
        window.toasts.remove(oldest.unwrap_or_default());
    }
}

/// Takes back what turned out to be wrong, in every window.
pub(crate) fn retract(ctx: &mut Context<'_>, is_wrong: impl Fn(&Message) -> bool) {
    for window in ctx.state.windows.values_mut() {
        window.toasts.retain(|toast| !is_wrong(&toast.message));
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: &ToastCommand) {
    let (ToastCommand::Dismiss(id) | ToastCommand::Act(id)) = command;
    let Some(window) = ctx.window_mut() else {
        return;
    };
    let Some(index) = window.toasts.iter().position(|toast| toast.id == *id) else {
        return;
    };
    let toast = window.toasts.remove(index);
    if let (ToastCommand::Act(_), Some((_, offered))) = (command, toast.offer) {
        ctx.run(offered);
    }
}
