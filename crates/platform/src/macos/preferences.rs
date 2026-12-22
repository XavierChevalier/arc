//! Appearance, motion and language, from the settings of the system.

use crate::preferences::CurrentPreferences;
use crate::reporter::Reporter;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSEvent, NSWorkspace,
    NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
};
use objc2_foundation::{
    NSArray, NSDictionary, NSKeyValueObservingOptions, NSLocale, NSNotification, NSObject,
    NSObjectNSKeyValueObserverRegistration, NSObjectProtocol, NSString, ns_string,
};
use solstice_application::ports::system::{Preferences, SystemPreferences};
use std::ffi::c_void;
use std::ptr;

define_class!(
    // SAFETY: `NSObject` has no requirement for its subclasses, and this one has no destructor.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SolsticePreferencesObserver"]
    #[ivars = CurrentPreferences]
    #[derive(Debug)]
    struct Observer;

    // SAFETY: `NSObjectProtocol` has no requirement.
    unsafe impl NSObjectProtocol for Observer {}

    /// The signatures are those the two notification mechanisms call.
    impl Observer {
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn appearance_changed(
            &self,
            _key: Option<&NSString>,
            _object: Option<&AnyObject>,
            _change: Option<&NSDictionary>,
            _context: *mut c_void,
        ) {
            self.refresh();
        }

        #[unsafe(method(displayOptionsChanged:))]
        fn display_options_changed(&self, _notification: &NSNotification) {
            self.refresh();
        }
    }
);

impl Observer {
    fn refresh(&self) {
        let thread = self.mtm();
        self.ivars().update(|preferences| {
            preferences.dark = is_dark(thread);
            preferences.reduced_motion = wants_less_motion();
        });
    }
}

/// Knows the preferences of the system, and reports when they change.
#[derive(Debug)]
pub struct PreferencesWatcher {
    current: CurrentPreferences,
    /// Absent when created outside of the main thread: the preferences are then never updated.
    observer: Option<Retained<Observer>>,
}

impl PreferencesWatcher {
    /// Call it after the event loop was built.
    pub fn new(reporter: Reporter) -> Self {
        let thread = MainThreadMarker::new();
        let initial = SystemPreferences {
            dark: thread.is_some_and(is_dark),
            reduced_motion: wants_less_motion(),
            locale: NSLocale::preferredLanguages()
                .firstObject()
                .map_or_else(|| "en-US".into(), |language| language.to_string()),
        };
        let current = CurrentPreferences::new(initial, reporter);
        let observer = thread.map(|thread| observe(thread, current.clone()));
        Self { current, observer }
    }
}

impl Preferences for PreferencesWatcher {
    fn preferences(&self) -> SystemPreferences {
        self.current.get()
    }
}

impl Drop for PreferencesWatcher {
    fn drop(&mut self) {
        let Some(observer) = &self.observer else {
            return;
        };
        let application = NSApplication::sharedApplication(observer.mtm());
        // SAFETY: `observe` registered this observer, once, for this key.
        unsafe {
            application.removeObserver_forKeyPath(observer, ns_string!("effectiveAppearance"));
        }
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        // SAFETY: any object can be removed.
        unsafe { center.removeObserver(observer) };
    }
}

fn observe(thread: MainThreadMarker, current: CurrentPreferences) -> Retained<Observer> {
    let observer = Observer::alloc(thread).set_ivars(current);
    // SAFETY: `init` of `NSObject` takes nothing and returns the object.
    let observer: Retained<Observer> = unsafe { msg_send![super(observer), init] };
    // SAFETY: the observer implements the method called for changes, does not use the context, and
    // is removed before it goes away.
    unsafe {
        NSApplication::sharedApplication(thread).addObserver_forKeyPath_options_context(
            &observer,
            ns_string!("effectiveAppearance"),
            NSKeyValueObservingOptions::empty(),
            ptr::null_mut(),
        );
    }
    // SAFETY: the method exists and takes a notification.
    unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserver_selector_name_object(
                &observer,
                sel!(displayOptionsChanged:),
                Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification),
                None,
            );
    }
    observer
}

fn is_dark(thread: MainThreadMarker) -> bool {
    // SAFETY: constants of the framework, set before any code runs.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    NSApplication::sharedApplication(thread)
        .effectiveAppearance()
        .bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[light, dark]))
        .is_some_and(|best| &*best == dark)
}

fn wants_less_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// "Swipe between pages" with two fingers, in the settings of the touchpad.
pub(crate) fn swipes_turn_pages() -> bool {
    NSEvent::isSwipeTrackingFromScrollEventsEnabled()
}
