//! On macOS Chromium asks the application object whether an event is being dispatched: a menu or a
//! drag it starts then waits for the end of that event. A plain `NSApplication` does not know the
//! question, and the program ends there.
//!
//! The event loop is winit's, which takes the application object as it finds it and wraps its
//! `sendEvent:`. So ours is created first; winit then calls it.

use super::StartError;
use cef::application_mac::{CefAppProtocol, CrAppControlProtocol, CrAppProtocol};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObjectProtocol};
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSEvent, NSResponder};
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether an event is being dispatched. There is one application per process, and it is created by
/// the system, which would leave a field of ours without a value.
static HANDLING: AtomicBool = AtomicBool::new(false);

define_class!(
    // SAFETY: `NSApplication` may have subclasses. This one has no field and no destructor.
    #[unsafe(super(NSApplication, NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[name = "SolsticeApplication"]
    #[derive(Debug)]
    struct Application;

    // SAFETY: `NSObjectProtocol` has no requirement.
    unsafe impl NSObjectProtocol for Application {}

    // SAFETY: the signature is the one of the protocol.
    unsafe impl CrAppProtocol for Application {
        #[unsafe(method(isHandlingSendEvent))]
        fn is_handling_send_event(&self) -> Bool {
            Bool::new(HANDLING.load(Ordering::Relaxed))
        }
    }

    // SAFETY: the signature is the one of the protocol.
    unsafe impl CrAppControlProtocol for Application {
        #[unsafe(method(setHandlingSendEvent:))]
        fn set_handling_send_event(&self, handling: Bool) {
            HANDLING.store(handling.as_bool(), Ordering::Relaxed);
        }
    }

    // SAFETY: the protocol only gathers the two others.
    unsafe impl CefAppProtocol for Application {}

    /// The signature is the one of `NSApplication`.
    impl Application {
        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &NSEvent) {
            // An event can be sent while another one is: a menu runs its own loop.
            let outer = HANDLING.swap(true, Ordering::Relaxed);
            #[expect(unsafe_code, reason = "a message to the parent class is not checked")]
            // SAFETY: the method exists in `NSApplication`, takes an event and returns nothing.
            let () = unsafe { msg_send![super(self), sendEvent: event] };
            HANDLING.store(outer, Ordering::Relaxed);
        }
    }
);

/// Makes this program an application Chromium can live in. Comes after
/// [`run_subprocess_if_needed`](crate::run_subprocess_if_needed), which loads Chromium, and before
/// the event loop is built or anything else touches the interface of the system.
///
/// # Errors
/// When it is called from another thread than the main one, or when another kind of application
/// object was created before: there is only one in the life of a process.
pub fn prepare_application() -> Result<(), StartError> {
    if MainThreadMarker::new().is_none() {
        return Err(StartError::NotOnMainThread);
    }
    #[expect(unsafe_code, reason = "the binding would create a plain application")]
    // SAFETY: the class method exists in `NSApplication`, takes nothing and returns the application
    // object. The first call creates it, as an instance of the class it is sent to. This is the
    // main thread.
    let application: Retained<AnyObject> =
        unsafe { msg_send![Application::class(), sharedApplication] };
    application
        .downcast::<Application>()
        .map(drop)
        .map_err(|_| StartError::ApplicationTaken)
}
