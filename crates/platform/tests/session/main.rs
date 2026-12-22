//! The adapters that need a desktop session, in one made for the occasion.
#![cfg(target_os = "linux")]
#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a helper that fails fails its test"
)]

mod clipboard;
mod dialogs;
mod private;
mod windows;

use private::Server;

#[test]
fn the_clipboard_and_the_windows_work_on_a_real_display() {
    let Some(display) = Server::display() else {
        return;
    };
    display.run("clipboard::what_is_copied_can_be_pasted");
    display.run("windows::a_window_appears_where_it_was_and_hears_the_system");
}

#[test]
fn file_dialogs_answer_through_the_portal() {
    let Some(bus) = Server::bus() else {
        return;
    };
    let _portal = dialogs::serve_portal(&bus.address);
    bus.run("dialogs::chosen_files_come_back_without_waiting_for_them");
}
