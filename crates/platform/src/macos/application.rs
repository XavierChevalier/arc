//! What the system asks of the application itself.

use crate::addresses::received;
use crate::reporter::Reporter;
use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, ProtocolObject, Sel};
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSApplication, NSApplicationDelegate};
use objc2_foundation::{NSArray, NSURL};
use solstice_application::ports::system::{SystemError, SystemEvent};
use std::ffi::CString;
use std::sync::{Mutex, PoisonError};

/// Methods have no other way to reach what does not belong to their object.
static REPORTER: Mutex<Option<Reporter>> = Mutex::new(None);

/// Reports the addresses that the system gives to the default browser, until dropped.
#[derive(Debug)]
pub struct AddressReceiver {
    /// Only [`Self::new`] makes one.
    _seal: (),
}

impl AddressReceiver {
    /// Call it after the event loop was built, and before it runs: the addresses that launched
    /// the application come first.
    pub fn new(reporter: Reporter) -> Result<Self, SystemError> {
        let failed = |reason: &str| SystemError::Failed(reason.into());
        let thread = MainThreadMarker::new().ok_or_else(|| failed("not on the main thread"))?;
        let application = NSApplication::sharedApplication(thread);
        let delegate = application
            .delegate()
            .ok_or_else(|| failed("the event loop has to be built first"))?;
        teach(&delegate)?;
        listen_with(Some(reporter));
        // The system asks a delegate what it answers to when it is set, not later.
        application.setDelegate(None);
        application.setDelegate(Some(&delegate));
        Ok(Self { _seal: () })
    }
}

impl Drop for AddressReceiver {
    fn drop(&mut self) {
        listen_with(None);
    }
}

fn listen_with(reporter: Option<Reporter>) {
    *REPORTER.lock().unwrap_or_else(PoisonError::into_inner) = reporter;
}

fn report(addresses: Vec<String>) {
    let reporter = REPORTER.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(reporter) = &*reporter {
        reporter.report(SystemEvent::AddressesReceived(addresses));
    }
}

/// Adds methods to the delegate of the event loop. Replacing the delegate by one of ours is not
/// an option: winit stops the program when it no longer finds its own.
fn teach(delegate: &ProtocolObject<dyn NSApplicationDelegate>) -> Result<(), SystemError> {
    type OpenUrls = extern "C-unwind" fn(&AnyObject, Sel, &NSApplication, &NSArray<NSURL>);
    type Reopen = extern "C-unwind" fn(&AnyObject, Sel, &NSApplication, Bool) -> Bool;
    let object: &AnyObject = delegate.as_ref();
    let class = object.class();
    let anything = <AnyObject as RefEncode>::ENCODING_REF;
    // SAFETY: the type erased here is the one described to the runtime just below.
    let open: Imp = unsafe { std::mem::transmute(open_urls as OpenUrls) };
    add(
        class,
        sel!(application:openURLs:),
        open,
        &Encoding::Void,
        &[&anything, &anything],
    )?;
    // SAFETY: as above.
    let reopen: Imp = unsafe { std::mem::transmute(reopen as Reopen) };
    add(
        class,
        sel!(applicationShouldHandleReopen:hasVisibleWindows:),
        reopen,
        &Bool::ENCODING,
        &[&anything, &Bool::ENCODING],
    )
}

fn add(
    class: &AnyClass,
    name: Sel,
    method: Imp,
    answer: &Encoding,
    arguments: &[&Encoding],
) -> Result<(), SystemError> {
    let failed = || SystemError::Failed(format!("{name} cannot be added to the application"));
    let mut types = format!("{answer}@:");
    types.extend(arguments.iter().map(ToString::to_string));
    let types = CString::new(types).map_err(|_| failed())?;
    // SAFETY: the class is alive, `method` has the signature described by `types`, and the runtime
    // copies the description. A class that already has the method is left as it is.
    let added = unsafe {
        class_addMethod(
            std::ptr::from_ref(class).cast_mut(),
            name,
            method,
            types.as_ptr(),
        )
    };
    added.as_bool().then_some(()).ok_or_else(failed)
}

/// Addresses clicked in other applications, and files dropped on our icon.
extern "C-unwind" fn open_urls(_: &AnyObject, _: Sel, _: &NSApplication, urls: &NSArray<NSURL>) {
    let addresses = urls
        .iter()
        .filter_map(|url| received(&url.absoluteString()?.to_string()))
        .collect();
    report(addresses);
}

/// A click on our icon in the Dock.
extern "C-unwind" fn reopen(
    _: &AnyObject,
    _: Sel,
    _: &NSApplication,
    has_visible_windows: Bool,
) -> Bool {
    if !has_visible_windows.as_bool() {
        report(Vec::new());
    }
    // The system may bring back minimized windows.
    Bool::YES
}
