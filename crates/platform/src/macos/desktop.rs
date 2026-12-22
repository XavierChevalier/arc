//! Opening things in other applications, and being the default browser.

use crate::addresses::{existing, external};
use crate::reporter::Reporter;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSArray, NSBundle, NSError, NSString, NSURL, ns_string};
use solstice_application::ports::system::{DefaultBrowser, Desktop, SystemError, SystemEvent};
use std::path::Path;

/// Usable from any thread.
#[derive(Clone, Debug)]
pub struct SystemDesktop {
    reporter: Reporter,
}

impl SystemDesktop {
    pub fn new(reporter: Reporter) -> Self {
        Self { reporter }
    }
}

impl Desktop for SystemDesktop {
    fn open_address(&self, url: &str) -> Result<(), SystemError> {
        let address = external(url)?;
        let url = NSURL::URLWithString(&NSString::from_str(&address))
            .ok_or(SystemError::Refused(address))?;
        open(&url)
    }

    fn open_file(&self, path: &Path) -> Result<(), SystemError> {
        open(&file_url(existing(path)?))
    }

    fn reveal_file(&self, path: &Path) -> Result<(), SystemError> {
        let url = file_url(existing(path)?);
        NSWorkspace::sharedWorkspace()
            .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
        Ok(())
    }

    fn check_default_browser(&self) {
        report_default_browser(&self.reporter);
    }

    /// The system asks the user to confirm.
    fn become_default_browser(&self) {
        let reporter = self.reporter.clone();
        open_with_us(ns_string!("http"), move || {
            let reporter = reporter.clone();
            open_with_us(ns_string!("https"), move || {
                report_default_browser(&reporter);
            });
        });
    }
}

fn open(url: &NSURL) -> Result<(), SystemError> {
    if NSWorkspace::sharedWorkspace().openURL(url) {
        Ok(())
    } else {
        Err(SystemError::Failed("no application opens this".into()))
    }
}

fn file_url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

/// Registers this application for a scheme. `then` runs on any thread, whatever the answer.
fn open_with_us(scheme: &NSString, then: impl Fn() + 'static) {
    let answered = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: the system passes a valid error, or nothing.
        if let Some(error) = unsafe { error.as_ref() } {
            tracing::warn!(%error, "cannot become the default browser");
        }
        then();
    });
    NSWorkspace::sharedWorkspace()
        .setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
            &NSBundle::mainBundle().bundleURL(),
            scheme,
            Some(&answered),
        );
}

fn report_default_browser(reporter: &Reporter) {
    let ours = NSBundle::mainBundle().bundleURL().path();
    let current = NSURL::URLWithString(ns_string!("https://example.com/"))
        .and_then(|page| NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&page))
        .and_then(|application| application.path());
    let status = match (current, ours) {
        (Some(current), Some(ours)) if current == ours => DefaultBrowser::Yes,
        (Some(_), Some(_)) => DefaultBrowser::No,
        _ => DefaultBrowser::Unknown,
    };
    reporter.report(SystemEvent::DefaultBrowserChecked(status));
}
