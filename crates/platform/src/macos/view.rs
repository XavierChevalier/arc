//! What the view of a window answers to `AppKit` besides what winit taught it.
//!
//! The view belongs to winit and cannot be replaced by one of ours: its class learns these
//! methods, which it does not have.

use super::application::{add, report};
use super::{menu_bar, text};
use crate::menu_keys::press;
use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::sel;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSView};
use objc2_foundation::{NSDictionary, NSNumber, NSUserDefaults, ns_string};
use solstice_application::ports::engine::EditCommand;
use solstice_application::ports::system::{SystemError, SystemEvent};
use solstice_domain::shortcuts::{KeyPress, Modifiers, ids};
use std::sync::OnceLock;
use winit::keyboard::PhysicalKey;
use winit::platform::scancode::PhysicalKeyExtScancode;

/// Teaches the class of a view, once for all of them.
pub(super) fn teach(view: &NSView) {
    static TAUGHT: OnceLock<()> = OnceLock::new();
    TAUGHT.get_or_init(|| {
        repeat_held_letters();
        let object: &AnyObject = view.as_ref();
        if let Err(error) = teach_class(object.class()) {
            tracing::error!(%error, "a window will not answer to the Edit menu");
        }
        if let Err(error) = text::teach(object.class()) {
            tracing::error!(%error, "the palettes of the system will write nothing");
        }
    });
}

/// Otherwise the system offers accents for a letter held down, in a small window whose choice
/// replaces the letter typed before: winit has no way to report that.
fn repeat_held_letters() {
    let no = NSNumber::new_bool(false);
    let no: &AnyObject = no.as_ref();
    let defaults = NSDictionary::from_slices(&[ns_string!("ApplePressAndHoldEnabled")], &[no]);
    // SAFETY: the names are strings and the values fit in a list of preferences.
    unsafe { NSUserDefaults::standardUserDefaults().registerDefaults(&defaults) };
}

fn teach_class(class: &AnyClass) -> Result<(), SystemError> {
    type Question = extern "C-unwind" fn(&AnyObject, Sel) -> Bool;
    type Keys = extern "C-unwind" fn(&NSView, Sel, &NSEvent) -> Bool;
    type Action = extern "C-unwind" fn(&AnyObject, Sel, Option<&AnyObject>);
    type Swipe = extern "C-unwind" fn(&AnyObject, Sel, &NSEvent);
    let anything = <AnyObject as RefEncode>::ENCODING_REF;
    // SAFETY: the type erased here is the one described to the runtime just below.
    let edit: Imp = unsafe { std::mem::transmute(edit as Action) };
    for (name, _) in editing() {
        add(class, name, edit, &Encoding::Void, &[&anything])?;
    }
    // SAFETY: as above.
    let keys: Imp = unsafe { std::mem::transmute(perform_key_equivalent as Keys) };
    let name = sel!(performKeyEquivalent:);
    add(class, name, keys, &Bool::ENCODING, &[&anything])?;
    // SAFETY: as above.
    let moves: Imp = unsafe { std::mem::transmute(mouse_down_can_move_window as Question) };
    let name = sel!(mouseDownCanMoveWindow);
    add(class, name, moves, &Bool::ENCODING, &[])?;
    // SAFETY: as above.
    let swipe: Imp = unsafe { std::mem::transmute(swipe as Swipe) };
    let name = sel!(swipeWithEvent:);
    add(class, name, swipe, &Encoding::Void, &[&anything])
}

/// The messages that entries of the Edit menu send to whatever has the keyboard.
fn editing() -> [(Sel, EditCommand); 8] {
    [
        (sel!(undo:), EditCommand::Undo),
        (sel!(redo:), EditCommand::Redo),
        (sel!(cut:), EditCommand::Cut),
        (sel!(copy:), EditCommand::Copy),
        (sel!(paste:), EditCommand::Paste),
        (sel!(pasteAsPlainText:), EditCommand::PasteAsPlainText),
        (sel!(delete:), EditCommand::Delete),
        (sel!(selectAll:), EditCommand::SelectAll),
    ]
}

extern "C-unwind" fn edit(_: &AnyObject, name: Sel, _: Option<&AnyObject>) {
    let command = editing().into_iter().find(|(known, _)| *known == name);
    if let Some((_, command)) = command {
        report(SystemEvent::EditChosen(command));
    }
}

/// Asked for each key held with Command or Control, before the menus.
extern "C-unwind" fn perform_key_equivalent(view: &NSView, _: Sel, event: &NSEvent) -> Bool {
    let first = view.window().and_then(|window| window.firstResponder());
    let has_keyboard = first.is_some_and(|first| {
        let (first, view): (&AnyObject, &AnyObject) = (first.as_ref(), view.as_ref());
        std::ptr::eq(first, view)
    });
    let is_ours = has_keyboard && understood(event).is_some_and(menu_bar::shows);
    if is_ours {
        view.keyDown(event);
    }
    Bool::new(is_ours)
}

fn understood(event: &NSEvent) -> Option<KeyPress> {
    let held = event.modifierFlags();
    let modifiers = Modifiers {
        control: held.contains(NSEventModifierFlags::Control),
        alt: held.contains(NSEventModifierFlags::Option),
        shift: held.contains(NSEventModifierFlags::Shift),
        meta: held.contains(NSEventModifierFlags::Command),
    };
    let typed = event.charactersIgnoringModifiers();
    let typed = typed.and_then(|text| text.to_string().chars().next());
    let position = PhysicalKey::from_scancode(event.keyCode().into());
    press(position, typed, modifiers)
}

/// The top of the page and of the sidebar lie under the title bar, which is transparent: without
/// this answer, whatever is dragged there drags the window too.
extern "C-unwind" fn mouse_down_can_move_window(_: &AnyObject, _: Sel) -> Bool {
    Bool::NO
}

/// Three fingers, for those who asked the system to turn pages that way. Fingers that go to the
/// left count as positive, and pull the previous page back.
extern "C-unwind" fn swipe(_: &AnyObject, _: Sel, event: &NSEvent) {
    let way = event.deltaX();
    if way != 0.0 {
        let action = if way > 0.0 { ids::BACK } else { ids::FORWARD };
        report(SystemEvent::MenuChosen(action.into()));
    }
}
