//! The clipboard of a Wayland desktop, through the protocol made for clipboard managers. The usual
//! one only speaks to the window that has the keyboard, and only listens to it.

use super::super::pipes::read_all;
use super::Content;
use std::thread;
use std::time::Duration;
use wl_clipboard_rs::copy::{self, MimeSource, Options, Source};
use wl_clipboard_rs::{paste, watch};

/// For each piece: an application that hangs must not take the clipboard down with it.
const PATIENCE: Duration = Duration::from_secs(2);

/// What the desktop does with the clipboard.
pub(super) trait Desk {
    /// Empty when nothing was copied.
    fn types(&mut self) -> Vec<String>;
    fn read(&mut self, form: &str) -> Option<Vec<u8>>;
    fn write(&mut self, content: Content);
}

#[derive(Debug)]
pub(super) struct WaylandDesk;

impl WaylandDesk {
    /// `on_change` is called on another thread, a first time at once, until the end of the
    /// session. Fails where there is no Wayland, or where it keeps the clipboard for windows.
    pub(super) fn open(on_change: impl Fn() + Send + 'static) -> Result<Self, paste::Error> {
        let mut watcher =
            watch::Watcher::new(watch::ClipboardType::Regular, paste::Seat::Unspecified)?;
        let started = thread::Builder::new()
            .name("clipboard-news".into())
            .spawn(move || {
                while let Ok(Some(_)) = watcher.next_event() {
                    on_change();
                }
            });
        if let Err(error) = started {
            tracing::error!(%error, "cannot start a thread");
        }
        Ok(Self)
    }
}

impl Desk for WaylandDesk {
    fn types(&mut self) -> Vec<String> {
        let regular = paste::ClipboardType::Regular;
        paste::get_mime_types_ordered(regular, paste::Seat::Unspecified).unwrap_or_default()
    }

    fn read(&mut self, form: &str) -> Option<Vec<u8>> {
        let (regular, seat) = (paste::ClipboardType::Regular, paste::Seat::Unspecified);
        let (pipe, _) = paste::get_contents(regular, seat, paste::MimeType::Specific(form)).ok()?;
        read_all(pipe, PATIENCE, super::x11::MOST)
            .inspect_err(|error| tracing::info!(%error, "the clipboard was not read"))
            .ok()
    }

    fn write(&mut self, content: Content) {
        let sources = content.into_iter().map(|(form, bytes)| MimeSource {
            source: Source::Bytes(bytes.into()),
            mime_type: copy::MimeType::Specific(form),
        });
        // Served by a thread of the library until somebody else copies something.
        if let Err(error) = Options::new().copy_multi(sources.collect()) {
            tracing::warn!(%error, "what was copied in a page stays there");
        }
    }
}
