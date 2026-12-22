//! Notifications, in the notification center.

use crate::reporter::Reporter;
use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSError, NSObject, NSObjectProtocol, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
    UNNotificationDefaultActionIdentifier, UNNotificationPresentationOptions,
    UNNotificationRequest, UNNotificationResponse, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use solstice_application::ports::system::{AskId, Notification, Notifier, SystemEvent};

define_class!(
    // SAFETY: `NSObject` has no requirement for its subclasses, and this one has no destructor.
    #[unsafe(super(NSObject))]
    #[name = "SolsticeNotificationDelegate"]
    #[ivars = Reporter]
    #[derive(Debug)]
    struct Delegate;

    // SAFETY: `NSObjectProtocol` has no requirement.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the signatures are those of the protocol, and each handler is called once.
    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// Without this, nothing shows while the browser is in front.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            completion
                .call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion: &DynBlock<dyn Fn()>,
        ) {
            // SAFETY: a constant of the framework, set before any code runs.
            let click = unsafe { UNNotificationDefaultActionIdentifier };
            let identifier = response.notification().request().identifier();
            if &*response.actionIdentifier() == click
                && let Ok(id) = identifier.to_string().parse()
            {
                self.ivars()
                    .report(SystemEvent::NotificationClicked(AskId(id)));
            }
            completion.call(());
        }
    }
);

#[derive(Debug)]
pub struct SystemNotifier {
    /// The center does not keep its delegate alive. Absent outside of an application bundle,
    /// where the framework refuses to work.
    delegate: Option<Retained<Delegate>>,
}

impl SystemNotifier {
    pub fn new(reporter: Reporter) -> Self {
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            tracing::warn!("notifications need an application bundle");
            return Self { delegate: None };
        }
        let delegate = Delegate::alloc().set_ivars(reporter);
        // SAFETY: `init` of `NSObject` takes nothing and returns the object.
        let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
        UNUserNotificationCenter::currentNotificationCenter()
            .setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        Self {
            delegate: Some(delegate),
        }
    }
}

impl Notifier for SystemNotifier {
    fn notify(&mut self, ask: AskId, notification: Notification) {
        if self.delegate.is_none() {
            return;
        }
        // The user is asked the first time only; later calls answer at once.
        let answered = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
            if granted.as_bool() {
                deliver(ask, &notification);
            }
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert,
                &answered,
            );
    }

    fn withdraw(&mut self, ask: AskId) {
        if self.delegate.is_some() {
            UNUserNotificationCenter::currentNotificationCenter()
                .removeDeliveredNotificationsWithIdentifiers(&NSArray::from_retained_slice(&[
                    identifier(ask),
                ]));
        }
    }
}

/// Replaces the notification that has the same identifier.
fn deliver(ask: AskId, notification: &Notification) {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&notification.title));
    content.setBody(&NSString::from_str(&notification.body));
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &identifier(ask),
        &content,
        None,
    );
    UNUserNotificationCenter::currentNotificationCenter()
        .addNotificationRequest_withCompletionHandler(&request, None);
}

fn identifier(ask: AskId) -> Retained<NSString> {
    NSString::from_str(&ask.0.to_string())
}
