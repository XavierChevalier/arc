//! What the user must know when there is no browser to say it.

use rfd::{MessageDialog, MessageLevel};

/// Shows a message and returns once it was read.
pub fn show_alert(title: &str, text: &str) {
    MessageDialog::new()
        .set_level(MessageLevel::Error)
        .set_title(title)
        .set_description(text)
        .show();
}
