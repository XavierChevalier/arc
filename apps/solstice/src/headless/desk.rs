//! An operating system that writes down what it is asked, and answers what a test wants.

use crate::host::{Printer, System};
use solstice_application::AskId;
use solstice_application::ports::system::{
    Clipboard, ClipboardContent, Desktop, FetchRequest, Fetcher, FileDialog, FileDialogs,
    Notification, Notifier, SystemError, SystemEvent,
};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};

/// Something the system was asked to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Errand {
    ShowDialog(AskId, FileDialog),
    Fetch(AskId, FetchRequest),
    CancelFetch(AskId),
    OpenAddress(String),
    OpenFile(PathBuf),
    RevealFile(PathBuf),
    CheckDefaultBrowser,
    BecomeDefaultBrowser,
    Notify(AskId, Notification),
    Print(PathBuf),
}

#[derive(Debug)]
struct Drawer {
    errands: Vec<Errand>,
    clipboard: Option<ClipboardContent>,
    events: Sender<SystemEvent>,
}

/// Clones share the same content.
#[derive(Clone, Debug)]
pub struct Desk(Rc<RefCell<Drawer>>);

impl Desk {
    /// The system to give to a host, and the desk to look at what it does.
    pub fn new() -> (System, Self) {
        let (sender, events) = mpsc::channel();
        let desk = Self(Rc::new(RefCell::new(Drawer {
            errands: Vec::new(),
            clipboard: None,
            events: sender,
        })));
        let system = System {
            clipboard: Box::new(desk.clone()),
            dialogs: Box::new(desk.clone()),
            fetcher: Box::new(desk.clone()),
            desktop: Box::new(desk.clone()),
            notifier: Box::new(desk.clone()),
            printer: Box::new(desk.clone()),
            menu_bar: None,
            events,
        };
        (system, desk)
    }

    /// Everything asked since the last call.
    pub fn take_errands(&self) -> Vec<Errand> {
        std::mem::take(&mut self.0.borrow_mut().errands)
    }

    /// Takes the errands `wanted` recognises, and leaves the others.
    pub fn take<T>(&self, wanted: impl Fn(&Errand) -> Option<T>) -> Vec<T> {
        let mut drawer = self.0.borrow_mut();
        let mut found = Vec::new();
        drawer.errands.retain(|errand| match wanted(errand) {
            Some(value) => {
                found.push(value);
                false
            }
            None => true,
        });
        found
    }

    /// The system reports something: an answer, or a fact of its own.
    pub fn report(&self, event: SystemEvent) {
        // Without a host any more, nobody is there to listen.
        let _ = self.0.borrow().events.send(event);
    }

    pub fn clipboard(&self) -> Option<ClipboardContent> {
        self.0.borrow().clipboard.clone()
    }

    pub fn copy(&self, content: ClipboardContent) {
        self.0.borrow_mut().clipboard = Some(content);
    }

    fn note(&self, errand: Errand) {
        self.0.borrow_mut().errands.push(errand);
    }
}

impl Clipboard for Desk {
    fn read_text(&mut self) -> Result<Option<String>, SystemError> {
        Ok(match self.clipboard() {
            Some(ClipboardContent::Text(text) | ClipboardContent::Html { text, .. }) => Some(text),
            _ => None,
        })
    }

    fn read_html(&mut self) -> Result<Option<String>, SystemError> {
        Ok(match self.clipboard() {
            Some(ClipboardContent::Html { html, .. }) => Some(html),
            _ => None,
        })
    }

    fn read_image(&mut self) -> Result<Option<Vec<u8>>, SystemError> {
        Ok(match self.clipboard() {
            Some(ClipboardContent::Image(png)) => Some(png),
            _ => None,
        })
    }

    fn write(&mut self, content: ClipboardContent) -> Result<(), SystemError> {
        self.copy(content);
        Ok(())
    }

    fn write_secret(&mut self, text: &str) -> Result<(), SystemError> {
        self.copy(ClipboardContent::Text(text.into()));
        Ok(())
    }
}

impl FileDialogs for Desk {
    fn show(&mut self, ask: AskId, dialog: FileDialog) {
        self.note(Errand::ShowDialog(ask, dialog));
    }
}

impl Fetcher for Desk {
    fn fetch(&mut self, ask: AskId, request: FetchRequest) {
        self.note(Errand::Fetch(ask, request));
    }

    fn cancel(&mut self, ask: AskId) {
        self.note(Errand::CancelFetch(ask));
    }
}

impl Desktop for Desk {
    fn open_address(&self, url: &str) -> Result<(), SystemError> {
        self.note(Errand::OpenAddress(url.into()));
        Ok(())
    }

    fn open_file(&self, path: &Path) -> Result<(), SystemError> {
        self.note(Errand::OpenFile(path.into()));
        Ok(())
    }

    fn reveal_file(&self, path: &Path) -> Result<(), SystemError> {
        self.note(Errand::RevealFile(path.into()));
        Ok(())
    }

    fn check_default_browser(&self) {
        self.note(Errand::CheckDefaultBrowser);
    }

    fn become_default_browser(&self) {
        self.note(Errand::BecomeDefaultBrowser);
    }
}

impl Notifier for Desk {
    fn notify(&mut self, ask: AskId, notification: Notification) {
        self.note(Errand::Notify(ask, notification));
    }

    fn withdraw(&mut self, _ask: AskId) {}
}

impl Printer for Desk {
    fn print(&mut self, file: PathBuf) {
        self.note(Errand::Print(file));
    }
}
