//! The print panel, for a page that was laid out as a document.

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_app_kit::{NSApplication, NSPrintInfo, NSPrintOperation};
use objc2_foundation::{NSData, NSString};
use solstice_application::ports::system::SystemError;
use std::fs;
use std::path::{Path, PathBuf};

/// `kPDFPrintPageScaleDownToFit`: a page made for another paper is not cut.
const DOWN_TO_FIT: isize = 2;

// Knows how to print documents. Only its classes are needed.
#[link(name = "PDFKit", kind = "framework")]
unsafe extern "C" {}

/// Prints PDF files.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemPrinter {}

impl SystemPrinter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows the print panel over the window in use, then deletes the file, printed or not.
    pub fn print(&self, path: PathBuf, title: &str) {
        if let Err(error) = show(&path, title) {
            tracing::error!(%error, "a page cannot be printed");
        }
        // The panel has a copy.
        if let Err(error) = fs::remove_file(path) {
            tracing::warn!(%error, "a printed page was not removed");
        }
    }
}

fn show(path: &Path, title: &str) -> Result<(), SystemError> {
    let failed = |reason: &str| SystemError::Failed(reason.into());
    let thread = MainThreadMarker::new().ok_or_else(|| failed("not on the main thread"))?;
    let content = fs::read(path).map_err(|error| failed(&error.to_string()))?;
    let document = document(&content).ok_or_else(|| failed("the document is unreadable"))?;
    let settings = NSPrintInfo::sharedPrintInfo();
    // SAFETY: the method belongs to `PDFDocument`, takes these three and may give nothing.
    let operation: Option<Retained<NSPrintOperation>> = unsafe {
        msg_send![
            &*document,
            printOperationForPrintInfo: &*settings,
            scalingMode: DOWN_TO_FIT,
            autoRotate: true,
        ]
    };
    let operation = operation.ok_or_else(|| failed("the document cannot be printed"))?;
    operation.setJobTitle(Some(&NSString::from_str(title)));
    let application = NSApplication::sharedApplication(thread);
    let window = application.keyWindow().or_else(|| application.mainWindow());
    let window = window.ok_or_else(|| failed("no window to ask over"))?;
    // Waiting for the answer here would hold the loop of events, which must not be entered twice.
    // SAFETY: nobody is told of the end, so there is no method nor context to get wrong.
    unsafe {
        operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
            &window,
            None,
            None,
            std::ptr::null_mut(),
        );
    }
    Ok(())
}

fn document(content: &[u8]) -> Option<Retained<AnyObject>> {
    let class = AnyClass::get(c"PDFDocument")?;
    let content = NSData::with_bytes(content);
    // SAFETY: the usual way to make an object; this one is made of the content of a file, which it
    // keeps, and may be refused.
    unsafe {
        let document: Allocated<AnyObject> = msg_send![class, alloc];
        msg_send![document, initWithData: &*content]
    }
}
