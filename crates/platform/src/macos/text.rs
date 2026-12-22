//! Text that no key typed: a character of the palette of the system, or words it heard.
//!
//! winit only listens to the text that ends a composition, and drops any other.

use super::application::{add, report};
use objc2::encode::{Encoding, RefEncode};
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{ClassType, msg_send, sel};
use objc2_app_kit::{NSEvent, NSView};
use objc2_foundation::{NSArray, NSAttributedString, NSRange, NSString};
use solstice_application::ports::system::{SystemError, SystemEvent};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

type Interpret = extern "C-unwind" fn(&NSView, Sel, &NSArray<NSEvent>);
type Insert = extern "C-unwind" fn(&NSView, Sel, &AnyObject, NSRange);

/// A key is being read: the text it gives is reported with it.
static READING_A_KEY: AtomicBool = AtomicBool::new(false);
/// What winit does of a text.
static INSERT: OnceLock<Insert> = OnceLock::new();

pub(super) fn teach(class: &AnyClass) -> Result<(), SystemError> {
    let name = sel!(insertText:replacementRange:);
    let method = class
        .instance_method(name)
        .ok_or_else(|| SystemError::Failed(format!("the view has no {name}")))?;
    let anything = <AnyObject as RefEncode>::ENCODING_REF;
    // SAFETY: the type erased here is the one described to the runtime just below.
    let interpret: Imp = unsafe { std::mem::transmute(interpret_key_events as Interpret) };
    let reading = sel!(interpretKeyEvents:);
    add(class, reading, interpret, &Encoding::Void, &[&anything])?;
    // SAFETY: the old and the new method have the signature that AppKit gives to this name, and
    // nothing calls them meanwhile: we are on the main thread, as AppKit is.
    unsafe {
        let former = method.set_implementation(std::mem::transmute::<Insert, Imp>(insert_text));
        INSERT.get_or_init(|| std::mem::transmute::<Imp, Insert>(former));
    }
    Ok(())
}

extern "C-unwind" fn interpret_key_events(view: &NSView, _: Sel, events: &NSArray<NSEvent>) {
    READING_A_KEY.store(true, Ordering::Relaxed);
    // SAFETY: this is the method of the parent that ours stands for, with its own arguments.
    let () = unsafe { msg_send![super(view, NSView::class()), interpretKeyEvents: events] };
    READING_A_KEY.store(false, Ordering::Relaxed);
}

extern "C-unwind" fn insert_text(view: &NSView, name: Sel, text: &AnyObject, range: NSRange) {
    // SAFETY: the view takes text, which this question belongs to.
    let composing: bool = unsafe { msg_send![view, hasMarkedText] };
    if !composing && !READING_A_KEY.load(Ordering::Relaxed) {
        report(SystemEvent::TextChosen(plain(text)));
    } else if let Some(former) = INSERT.get() {
        former(view, name, text, range);
    }
}

/// `AppKit` gives a text with or without its style.
fn plain(text: &AnyObject) -> String {
    if let Some(styled) = text.downcast_ref::<NSAttributedString>() {
        return styled.string().to_string();
    }
    let text = text.downcast_ref::<NSString>();
    text.map(ToString::to_string).unwrap_or_default()
}
