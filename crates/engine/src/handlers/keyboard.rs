use crate::engine::requests::edit;
use cef::sys::cef_event_flags_t as Flag;
use cef::{
    Browser, ImplBrowser, ImplKeyboardHandler, KeyEvent, KeyEventType, KeyboardHandler,
    WrapKeyboardHandler, rc::Rc, wrap_keyboard_handler,
};
use solstice_application::ports::engine::EditCommand;
use std::os::raw::c_int;

wrap_keyboard_handler! {
    // On macOS editing shortcuts belong to the menu bar, which does not know pages painted off
    // screen. They are applied here once the page declined them.
    pub(crate) struct Keyboard;

    impl KeyboardHandler {
        fn on_key_event(
            &self,
            browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: *mut u8,
        ) -> c_int {
            let command = event.and_then(command);
            let frame = browser.and_then(|browser| browser.focused_frame());
            let (Some(command), Some(frame)) = (command, frame) else { return 0 };
            edit(&frame, command);
            1
        }
    }
}

fn command(event: &KeyEvent) -> Option<EditCommand> {
    let held = |flag: Flag| event.modifiers & flag.0 != 0;
    if event.type_ != KeyEventType::RAWKEYDOWN || !held(Flag::EVENTFLAG_COMMAND_DOWN) {
        return None;
    }
    let shift = held(Flag::EVENTFLAG_SHIFT_DOWN);
    match u8::try_from(event.windows_key_code).ok()? {
        b'Z' if shift => Some(EditCommand::Redo),
        b'Z' => Some(EditCommand::Undo),
        b'X' => Some(EditCommand::Cut),
        b'C' => Some(EditCommand::Copy),
        b'V' if shift => Some(EditCommand::PasteAsPlainText),
        b'V' => Some(EditCommand::Paste),
        b'A' => Some(EditCommand::SelectAll),
        _ => None,
    }
}
