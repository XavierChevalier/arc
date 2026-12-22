//! What the system asks of the application itself.

use crate::addresses::received;
use crate::reporter::Reporter;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationDelegate};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSURL};
use solstice_application::ports::system::{SystemError, SystemEvent};

define_class!(
    // SAFETY: `NSObject` has no requirement for its subclasses, and this one has no destructor.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SolsticeApplicationDelegate"]
    #[ivars = Reporter]
    #[derive(Debug)]
    struct Delegate;

    // SAFETY: `NSObjectProtocol` has no requirement.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the signatures are those of the protocol.
    unsafe impl NSApplicationDelegate for Delegate {
        /// Addresses clicked in other applications, and files dropped on our icon.
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _application: &NSApplication, urls: &NSArray<NSURL>) {
            let addresses = urls
                .iter()
                .filter_map(|url| received(&url.absoluteString()?.to_string()))
                .collect();
            self.ivars()
                .report(SystemEvent::AddressesReceived(addresses));
        }

        /// A click on our icon in the Dock.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self, _application: &NSApplication, has_visible_windows: bool) -> bool {
            if !has_visible_windows {
                self.ivars()
                    .report(SystemEvent::AddressesReceived(Vec::new()));
            }
            // The system may bring back minimized windows.
            true
        }
    }
);

/// Reports the addresses that the system gives to the default browser, until dropped.
#[derive(Debug)]
pub struct AddressReceiver {
    /// The application does not keep its delegate alive.
    _delegate: Retained<Delegate>,
}

impl AddressReceiver {
    /// Call it after the event loop was built, and before it runs: the addresses that launched
    /// the application come first.
    pub fn new(reporter: Reporter) -> Result<Self, SystemError> {
        let thread = MainThreadMarker::new()
            .ok_or_else(|| SystemError::Failed("not on the main thread".into()))?;
        let delegate = Delegate::alloc(thread).set_ivars(reporter);
        // SAFETY: `init` of `NSObject` takes nothing and returns the object.
        let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
        NSApplication::sharedApplication(thread)
            .setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        Ok(Self {
            _delegate: delegate,
        })
    }
}
