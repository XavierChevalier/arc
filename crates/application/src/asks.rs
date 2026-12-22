//! Questions sent to the outside world, remembered until their answer comes back.

pub(crate) use crate::ports::system::AskId;

use crate::ports::engine::RequestId;
use solstice_domain::credentials::PasswordRecipe;
use solstice_domain::ids::{BoardId, CredentialId, DownloadId, FolderId, TabId, WindowId};
use std::collections::BTreeMap;

/// Why something was asked: tells which feature gets the answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Completions of a search engine for the command bar of a window.
    RemoteSuggestions(WindowId),
    /// Pages of the history for the command bar of a window.
    HistorySuggestions(WindowId),
    /// The list of the library page.
    HistoryList,
    Feed(FolderId),
    /// The address being typed in the editor of live folders.
    FeedDraft(WindowId),
    PageFiles(RequestId),
    DownloadPlace(DownloadId),
    DownloadDirectory,
    PdfPlace(TabId),
    PicturePlace(WindowId),
    BoardImage(BoardId),
    ImportFile,
    ExportPlace,
    TweaksFromClipboard,
    /// A clicked notification shows the download.
    DownloadNotification(DownloadId),
    FillPassword {
        tab: TabId,
        credential: CredentialId,
        /// Where the page was when the password was asked for.
        origin: String,
    },
    ShowPassword(CredentialId),
    CopyPassword(CredentialId),
    /// Whether the password just sent by a page is the one already saved.
    ComparePassword(TabId),
    GeneratePassword {
        /// The wishes may change before the answer comes.
        recipe: PasswordRecipe,
        /// To the clipboard, at once.
        copy: bool,
    },
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Asks {
    last: u64,
    pending: BTreeMap<AskId, Purpose>,
}

impl Asks {
    pub(crate) fn remember(&mut self, purpose: Purpose) -> AskId {
        self.last += 1;
        let ask = AskId(self.last);
        self.pending.insert(ask, purpose);
        ask
    }

    /// The reason of an ask, once. `None` when nobody waits for the answer any more.
    pub(crate) fn answer(&mut self, ask: AskId) -> Option<Purpose> {
        self.pending.remove(&ask)
    }

    /// The answer, if it comes, will be ignored.
    pub(crate) fn forget(&mut self, ask: AskId) {
        self.pending.remove(&ask);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_delivered_once() {
        let mut asks = Asks::default();
        let ask = asks.remember(Purpose::HistoryList);
        assert_eq!(asks.answer(ask), Some(Purpose::HistoryList));
        assert_eq!(asks.answer(ask), None);
    }

    #[test]
    fn the_answer_to_a_forgotten_ask_is_ignored() {
        let mut asks = Asks::default();
        let first = asks.remember(Purpose::HistoryList);
        let second = asks.remember(Purpose::ImportFile);
        assert_ne!(first, second);
        asks.forget(first);
        assert_eq!(asks.answer(first), None);
        assert_eq!(asks.answer(second), Some(Purpose::ImportFile));
    }
}
