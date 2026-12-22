use super::leaflet::Leaflet;
use crate::devtools::{Command, Session};
use crate::locks::lock;
use crate::page::Page;
use crate::strings::int;
use cef::{
    CefString, ImplBrowserHost, ImplPdfPrintCallback, PdfPrintCallback, PdfPrintSettings,
    WrapPdfPrintCallback, rc::Rc, wrap_pdf_print_callback,
};
use serde_json::json;
use solstice_application::ports::engine::EngineEvent;
use std::os::raw::c_int;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// On Linux Chromium's own printing opens windows, even just to complain about the printer. On
/// macOS it shows the panel of the system, which is what users expect.
pub(crate) const INTERCEPTED_PRINTING: bool = cfg!(target_os = "linux");

/// What is being laid out for paper.
#[derive(Debug, Default)]
pub(crate) struct Paperwork {
    layouts: u32,
    /// The page called `close()` in the meantime.
    closing: bool,
}

/// What happens to the file once it is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Destination {
    Printer,
    User,
}

impl Page {
    pub(crate) fn print(self: &Arc<Self>) {
        match self.shared.tray.next() {
            Ok(path) => self.write_pdf(path, Destination::Printer),
            Err(error) => tracing::error!(%error, "nowhere to prepare the page for the printer"),
        }
    }

    pub(crate) fn save_pdf(self: &Arc<Self>, path: PathBuf) {
        self.write_pdf(path, Destination::User);
    }

    fn write_pdf(self: &Arc<Self>, path: PathBuf, destination: Destination) {
        let Some(host) = self.host() else { return };
        lock(&self.paperwork).layouts += 1;
        let (paper_width, paper_height) = self.shared.paper.inches();
        let settings = PdfPrintSettings {
            // Ink is for paper; a file shows the page as it is.
            print_background: int(destination == Destination::User),
            scale: 1.0,
            paper_width,
            paper_height,
            prefer_css_page_size: 1,
            generate_tagged_pdf: 1,
            ..PdfPrintSettings::default()
        };
        let target = CefString::from(path.to_string_lossy().as_ref());
        let mut written = Written::new(Arc::clone(self), path, destination);
        host.print_to_pdf(Some(&target), Some(&settings), Some(&mut written));
    }

    /// The page called `print()`. One layout at a time: it may call as often as it likes.
    pub(crate) fn asks_for_paper(self: &Arc<Self>) {
        if self.takes_up_paperwork() {
            self.print();
            self.layout_done();
        }
    }

    /// Whether nothing is being laid out for this page yet. If so, something is from now on.
    pub(super) fn takes_up_paperwork(&self) -> bool {
        let mut paperwork = lock(&self.paperwork);
        let free = paperwork.layouts == 0;
        if free {
            paperwork.layouts = 1;
        }
        free
    }

    /// The page called `close()`. It lives on until the application closes it, but the application
    /// only hears of it once the page is on paper: some are opened to be printed, no more.
    pub(crate) fn asks_to_close(self: &Arc<Self>) {
        // A call to `print()` just before takes another way and may still be coming. It is here
        // by the time the page answers.
        let last = Command::new("Runtime.evaluate", json!({ "expression": "0" }));
        self.ask(&Session::Page, &last, |page, _| {
            lock(&page.paperwork).closing = true;
            page.closes_once_printed();
        });
    }

    fn closes_once_printed(&self) {
        let mut paperwork = lock(&self.paperwork);
        let closing = paperwork.layouts == 0 && std::mem::take(&mut paperwork.closing);
        drop(paperwork);
        if closing {
            self.report(|tab| EngineEvent::ClosedByPage { tab });
        }
    }

    pub(super) fn layout_done(&self) {
        let mut paperwork = lock(&self.paperwork);
        paperwork.layouts = paperwork.layouts.saturating_sub(1);
        drop(paperwork);
        self.closes_once_printed();
    }
}

wrap_pdf_print_callback! {
    struct Written {
        page: Arc<Page>,
        path: PathBuf,
        destination: Destination,
    }

    impl PdfPrintCallback {
        fn on_pdf_print_finished(&self, _path: Option<&CefString>, ok: c_int) {
            let (path, succeeded) = (self.path.clone(), ok == 1);
            // A leaflet is for the tab it comes from.
            let page = self.page.leaflet.get().map_or(&self.page, Leaflet::sender);
            match self.destination {
                Destination::User => {
                    page.report(move |tab| EngineEvent::PdfSaved { tab, path, succeeded });
                }
                Destination::Printer if succeeded => {
                    page.report(|tab| EngineEvent::PrintReady { tab, path });
                }
                Destination::Printer => tracing::error!("the page could not be laid out for paper"),
            }
            self.page.layout_done();
            self.page.delivers_leaflet();
        }
    }
}

/// Private directory for pages on their way to the printer.
#[derive(Debug)]
pub(crate) struct Tray {
    directory: PathBuf,
    last: AtomicU64,
}

impl Tray {
    /// Also removes what a previous run left there.
    pub(crate) fn new(data_directory: &Path) -> Self {
        let directory = data_directory.join("printing");
        match std::fs::remove_dir_all(&directory) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                tracing::warn!(%error, "old printed pages could not be removed");
            }
            _ => {}
        }
        Self {
            directory,
            last: AtomicU64::new(0),
        }
    }

    fn next(&self) -> std::io::Result<PathBuf> {
        std::fs::create_dir_all(&self.directory)?;
        let number = self.last.fetch_add(1, Ordering::Relaxed);
        Ok(self.directory.join(format!("page-{number}.pdf")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_printed_page_has_its_own_file_and_old_ones_are_removed() {
        let data = tempfile::tempdir().unwrap();
        let tray = Tray::new(data.path());
        let (one, two) = (tray.next().unwrap(), tray.next().unwrap());
        assert_ne!(one, two);
        std::fs::write(&one, "old").unwrap();
        let _later = Tray::new(data.path());
        assert!(!one.exists());
    }
}
