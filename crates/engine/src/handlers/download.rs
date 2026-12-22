use super::wish::{Correction, Obedience};
use crate::locks::lock;
use crate::mapping::files::file_name;
use crate::page::{Page, PageKey};
use crate::strings::{owned, string};
use crate::tasks::on_ui_thread;
use cef::{
    BeforeDownloadCallback, Browser, CefString, DownloadHandler, DownloadItem,
    DownloadItemCallback, ImplBeforeDownloadCallback, ImplDownloadHandler, ImplDownloadItem,
    ImplDownloadItemCallback, WrapDownloadHandler, rc::Rc, wrap_download_handler,
};
use solstice_application::ports::engine::{EngineEvent, TransferState};
use solstice_domain::ids::DownloadId;
use std::os::raw::c_int;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub(crate) use super::wish::Wish;

wrap_download_handler! {
    pub(crate) struct Downloads {
        page: Arc<Page>,
    }

    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _url: Option<&CefString>,
            _request_method: Option<&CefString>,
        ) -> c_int {
            1
        }

        /// The application chooses where the file goes; until then nothing is written.
        fn on_before_download(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> c_int {
            let (Some(item), Some(callback)) = (download_item, callback) else { return 0 };
            let page = &self.page;
            // Chromium starts over by itself when a connection is lost, and asks again.
            if let Some(place) = page.shared.transfers.place(page.key, item.id()) {
                callback.cont(Some(&place.as_str().into()), 0);
                return 1;
            }
            let download = page.shared.transfers.offer(page.key, item.id(), callback.clone());
            let url = owned(&item.url());
            let file_name = file_name(&string(suggested_name));
            let mime_type = owned(&item.mime_type());
            let total_bytes = size(item.total_bytes());
            page.report(move |tab| EngineEvent::DownloadOffered {
                download,
                tab,
                url,
                file_name,
                mime_type,
                total_bytes,
            });
            1
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            let (Some(item), Some(callback)) = (download_item, callback) else { return };
            let progress = Progress {
                received_bytes: size(item.received_bytes()).unwrap_or_default(),
                total_bytes: size(item.total_bytes()),
                state: state(item),
            };
            let shared = &self.page.shared;
            if let Some(event) =
                shared.transfers.update(self.page.key, item.id(), callback, progress)
            {
                shared.outbox.push(event);
            }
        }
    }
}

fn size(bytes: i64) -> Option<u64> {
    u64::try_from(bytes).ok().filter(|bytes| *bytes > 0)
}

fn state(item: &DownloadItem) -> TransferState {
    if item.is_complete() == 1 {
        TransferState::Completed
    } else if item.is_canceled() == 1 {
        TransferState::Cancelled
    } else if item.is_interrupted() == 1 {
        TransferState::Interrupted
    } else if item.is_paused() == 1 {
        TransferState::Paused
    } else {
        TransferState::Running
    }
}

/// Acts a little later: Chromium answers by reporting again, and that must come after the report
/// under way.
fn correct(control: DownloadItemCallback, correction: Correction) {
    on_ui_thread(move || match correction {
        Correction::Pause => control.pause(),
        Correction::PauseAgain => {
            control.resume();
            control.pause();
        }
        Correction::Resume => control.resume(),
        Correction::Cancel => control.cancel(),
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Progress {
    received_bytes: u64,
    total_bytes: Option<u64>,
    state: TransferState,
}

/// Downloads under way, under the identifiers known to the application.
pub(crate) struct Transfers {
    state: Mutex<TransferTable>,
}

struct TransferTable {
    next: u64,
    transfers: Vec<Transfer>,
}

struct Transfer {
    download: DownloadId,
    page: PageKey,
    /// Chromium's number, unique for a page.
    number: u32,
    offer: Option<BeforeDownloadCallback>,
    /// Where the user wants the file.
    place: Option<String>,
    /// Arrives with the first progress report.
    control: Option<DownloadItemCallback>,
    obedience: Obedience,
    last: Option<Progress>,
}

impl Transfers {
    pub(crate) fn new(first: DownloadId) -> Self {
        Self {
            state: Mutex::new(TransferTable {
                next: first.0,
                transfers: Vec::new(),
            }),
        }
    }

    fn offer(&self, page: PageKey, number: u32, offer: BeforeDownloadCallback) -> DownloadId {
        let mut state = lock(&self.state);
        let download = DownloadId(state.next);
        state.next += 1;
        state.transfers.push(Transfer {
            download,
            page,
            number,
            offer: Some(offer),
            place: None,
            control: None,
            obedience: Obedience::default(),
            last: None,
        });
        download
    }

    /// The place already chosen for a transfer.
    fn place(&self, page: PageKey, number: u32) -> Option<String> {
        let state = lock(&self.state);
        let mut transfers = state.transfers.iter();
        transfers
            .find(|it| it.page == page && it.number == number)?
            .place
            .clone()
    }

    /// Records progress; gives the event worth reporting, if any.
    fn update(
        &self,
        page: PageKey,
        number: u32,
        control: &DownloadItemCallback,
        progress: Progress,
    ) -> Option<EngineEvent> {
        let mut state = lock(&self.state);
        let index = state
            .transfers
            .iter()
            .position(|transfer| transfer.page == page && transfer.number == number)?;
        let transfer = &mut state.transfers[index];
        let download = transfer.download;
        let finished = !matches!(
            progress.state,
            TransferState::Running | TransferState::Paused
        );
        let undecided = transfer.offer.is_some() && !transfer.obedience.gave_up();
        let news = transfer.last != Some(progress);
        transfer.last = Some(progress);
        let correction = transfer
            .obedience
            .check(progress.state, progress.received_bytes);
        if transfer.control.is_none() {
            transfer.control = Some(control.clone());
        }
        let done = finished.then(|| state.transfers.remove(index));
        // Chromium may call back while its objects are used or released.
        drop(state);
        drop(done);
        if let Some(correction) = correction {
            correct(control.clone(), correction);
        }
        // Chromium starts fetching before the user agreed; that is not worth showing.
        let shown = news && (finished || !undecided);
        shown.then_some(EngineEvent::DownloadProgress {
            download,
            received_bytes: progress.received_bytes,
            total_bytes: progress.total_bytes,
            state: progress.state,
        })
    }

    pub(crate) fn accept(&self, download: DownloadId, path: &Path) {
        let place = path.to_string_lossy().into_owned();
        let offer = lock(&self.state)
            .transfers
            .iter_mut()
            .find(|transfer| transfer.download == download)
            .and_then(|transfer| {
                transfer.place = Some(place.clone());
                transfer.offer.take()
            });
        if let Some(offer) = offer {
            offer.cont(Some(&place.as_str().into()), 0);
        }
    }

    /// An order that comes too early is repeated by `update`.
    pub(crate) fn order(&self, download: DownloadId, wish: Wish) {
        let control = {
            let mut state = lock(&self.state);
            let transfer = state
                .transfers
                .iter_mut()
                .find(|transfer| transfer.download == download);
            let Some(transfer) = transfer else { return };
            transfer.obedience.wants(wish);
            transfer.control.clone()
        };
        let Some(control) = control else { return };
        match wish {
            Wish::Pause => control.pause(),
            Wish::Run => control.resume(),
            Wish::Cancel => control.cancel(),
        }
    }

    /// Whether the page is still needed to receive a file.
    pub(crate) fn uses(&self, page: PageKey) -> bool {
        lock(&self.state)
            .transfers
            .iter()
            .any(|transfer| transfer.page == page && transfer.offer.is_none())
    }

    /// The page is gone, and its transfers with it.
    pub(crate) fn withdraw(&self, page: PageKey) -> Vec<EngineEvent> {
        let gone: Vec<Transfer> = {
            let mut state = lock(&self.state);
            let (gone, still) = state
                .transfers
                .drain(..)
                .partition(|transfer| transfer.page == page);
            state.transfers = still;
            gone
        };
        gone.iter()
            .map(|transfer| EngineEvent::DownloadProgress {
                download: transfer.download,
                received_bytes: transfer.last.map_or(0, |progress| progress.received_bytes),
                total_bytes: transfer.last.and_then(|progress| progress.total_bytes),
                state: TransferState::Cancelled,
            })
            .collect()
    }
}
