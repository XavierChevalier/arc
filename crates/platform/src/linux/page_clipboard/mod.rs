//! What pages copy and paste, on its way between Chromium and everybody else.
//!
//! Chromium speaks to a display of X11, even in a Wayland session: Wayland gives the clipboard to
//! the window that has the keyboard, and pages have no window. Two things are left to do.
//!
//! - **On Wayland** most desktops share the clipboard with applications of X11 only while one of
//!   those has the keyboard. We do it for the pages, through the protocol of clipboard managers:
//!   what a page copies is given to the desktop, and what the desktop has is given to pages that
//!   ask for it. GNOME does not have this protocol, and does not need it: it shares everything.
//!   Where a desktop does it by itself it is left alone: two at it would undo each other's work.
//! - **Our own interface** cannot ask Chromium for what a page copied: both live on the same
//!   thread, and each would wait for the other. It is read here in advance.

mod desk;
#[cfg(test)]
mod tests;
mod x11;

use desk::{Desk, WaylandDesk};
use std::process;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use x11::{Answer, Caller, Clipboard, Failure, News, Owner};
use x11rb::protocol::xproto::Window;

/// Forms, and the content in each of them.
type Content = Vec<(String, Vec<u8>)>;

/// Names for the same thing, text in UTF-8, by order of preference. Applications know some of them.
const TEXT: [&str; 5] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "TEXT",
    "STRING",
];

/// The form of pictures that every application gives and takes.
const PICTURE: &str = "image/png";

/// Among what we offer to X11, so that we know it when it comes back to us.
const OURS: &str = "application/x-solstice-clipboard";

/// How long a desktop has to share the clipboard with X11 by itself.
const GRACE: Duration = Duration::from_millis(200);

/// Where the content of the clipboard is, for our interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Copied {
    /// In a page, and here if it had the time to come.
    InPage(Option<Content>),
    /// Where the clipboard of the system can be asked for it.
    Elsewhere,
}

#[derive(Debug, Default)]
struct Shared {
    /// The window under which our own interface copies.
    interface: Option<Window>,
    /// What the window of Chromium has.
    page: Option<(Window, Content)>,
    /// The desktop has what pages copy, and can be asked for it.
    is_given: bool,
}

/// Lives as long as the application.
pub(crate) struct PageClipboard {
    caller: Caller,
    /// The same clipboard, for questions of the thread of the interface.
    questions: Clipboard,
    shared: Arc<Mutex<Shared>>,
}

impl std::fmt::Debug for PageClipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PageClipboard").finish_non_exhaustive()
    }
}

impl PageClipboard {
    /// `None` without a display of X11.
    pub(crate) fn open() -> Option<Self> {
        Self::on(None, process::id(), |caller| {
            WaylandDesk::open(move || caller.call())
                .inspect_err(|error| tracing::debug!(%error, "pages use the clipboard of X11"))
                .ok()
        })
        .inspect_err(|error| tracing::info!(%error, "pages have a clipboard of their own"))
        .ok()
    }

    fn on<D: Desk>(
        display: Option<&str>,
        process: u32,
        desk: impl FnOnce(Caller) -> Option<D> + Send + 'static,
    ) -> Result<Self, Failure> {
        let clipboard = Clipboard::connect(display, process)?;
        clipboard.follow()?;
        let questions = Clipboard::connect(display, process)?;
        let caller = clipboard.caller();
        let shared = Arc::default();
        let (theirs, called) = (Arc::clone(&shared), caller.clone());
        thread::Builder::new()
            .name("page-clipboard".into())
            .spawn(move || {
                let desk = desk(called);
                lock(&theirs).is_given = desk.is_some();
                let mut carrier = Carrier {
                    clipboard,
                    desk,
                    shared: theirs,
                    looks_at: None,
                    is_desktop_newer: false,
                };
                if let Err(error) = carrier.work() {
                    tracing::warn!(%error, "pages keep their clipboard for themselves");
                }
            })?;
        Ok(Self {
            caller,
            questions,
            shared,
        })
    }

    /// To call when our interface has copied something.
    pub(crate) fn interface_copied(&self) {
        if let Ok(Owner::Neighbour(window)) = self.questions.owner() {
            let mut shared = lock(&self.shared);
            shared.interface = Some(window);
            // Read before we knew. It may be a password.
            shared.page.take_if(|(owner, _)| *owner == window);
        }
    }

    pub(crate) fn copied(&self) -> Copied {
        let shared = lock(&self.shared);
        if shared.is_given {
            return Copied::Elsewhere;
        }
        match self.questions.owner() {
            Ok(Owner::Neighbour(window)) if shared.interface != Some(window) => {
                let page = shared.page.as_ref().filter(|(owner, _)| *owner == window);
                Copied::InPage(page.map(|(_, content)| content.clone()))
            }
            _ => Copied::Elsewhere,
        }
    }
}

impl Drop for PageClipboard {
    fn drop(&mut self) {
        // Not waited for: it may itself be waiting for an application that hangs.
        self.caller.dismiss();
    }
}

/// The text of a content, when it has one.
pub(crate) fn text(content: &Content) -> Option<String> {
    let bytes = TEXT.iter().find_map(|name| form(content, name))?;
    String::from_utf8(bytes.to_vec()).ok()
}

/// The picture of a content, when it has one, as a PNG file.
pub(crate) fn picture(content: &Content) -> Option<&[u8]> {
    form(content, PICTURE)
}

fn form<'a>(content: &'a Content, name: &str) -> Option<&'a [u8]> {
    let mut forms = content.iter();
    let (_, bytes) = forms.find(|(other, _)| other == name)?;
    Some(bytes)
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Does the work, on its own thread.
struct Carrier<D> {
    clipboard: Clipboard,
    desk: Option<D>,
    shared: Arc<Mutex<Shared>>,
    /// When to see whether pages can paste what the desktop has.
    looks_at: Option<Instant>,
    /// The desktop is the last one where something was copied.
    is_desktop_newer: bool,
}

impl<D: Desk> Carrier<D> {
    /// Until dismissed.
    fn work(&mut self) -> Result<(), Failure> {
        // Something may have been copied before we were listening.
        self.follow_pages()?;
        loop {
            let done = match self.clipboard.next(self.looks_at)? {
                Some(News::Dismissed) => return Ok(()),
                Some(news) => self.handle(&news),
                None => {
                    self.looks_at = None;
                    self.look()
                }
            };
            match done {
                Err(Failure::Gone(error)) => return Err(error.into()),
                Err(error) => tracing::info!(%error, "the clipboard was not carried"),
                Ok(()) => {}
            }
        }
    }

    fn handle(&mut self, news: &News) -> Result<(), Failure> {
        match news {
            News::Asked(request) => {
                let wanted = self.clipboard.wanted(request)?;
                let answer = self.answer(wanted.as_deref());
                return self.clipboard.answer(request, answer);
            }
            News::Changed => {
                self.is_desktop_newer = false;
                self.follow_pages()?;
            }
            News::Called => self.is_desktop_newer = true,
            News::Dismissed => return Ok(()),
        }
        self.looks_at = self.desk.is_some().then(|| Instant::now() + GRACE);
        Ok(())
    }

    /// Reads what a page has just copied.
    fn follow_pages(&mut self) -> Result<(), Failure> {
        lock(&self.shared).page = None;
        let Owner::Neighbour(window) = self.clipboard.owner()? else {
            return Ok(());
        };
        if lock(&self.shared).interface == Some(window) {
            return Ok(());
        }
        let mut content = Content::new();
        for name in self.clipboard.types()? {
            // The others are questions of the protocol, or older names for the same text.
            let is_content = name.contains('/') || name == TEXT[1];
            // Our interface has no use for more.
            let is_wanted = self.desk.is_some() || name == PICTURE || TEXT.contains(&name.as_str());
            if is_content
                && is_wanted
                && let Ok(bytes) = self.clipboard.read(&name)
            {
                content.push((name, bytes));
            }
        }
        if self.clipboard.has_changed()? {
            return Ok(());
        }
        if let Some(desk) = &mut self.desk {
            if !content.is_empty() {
                desk.write(content);
            }
            return Ok(());
        }
        let mut shared = lock(&self.shared);
        if shared.interface != Some(window) {
            shared.page = Some((window, content));
        }
        Ok(())
    }

    /// Offers to pages what the desktop has, when they cannot have it otherwise. They then ask us,
    /// and we ask the desktop: what we offer is up to date by itself.
    fn look(&mut self) -> Result<(), Failure> {
        let offered = self.desk.as_mut().map(Desk::types).unwrap_or_default();
        let owner = self.clipboard.owner()?;
        if owner == Owner::Us {
            if offered.iter().any(|name| name == OURS) {
                return self.give_up();
            }
            return Ok(());
        }
        // A page may have copied something in the meantime, which the desktop is about to get.
        if offered.is_empty()
            || !self.is_missing(owner, &offered)?
            || self.clipboard.has_changed()?
        {
            return Ok(());
        }
        self.clipboard.take()
    }

    /// The desktop believes that we copied what we only offer. Its clipboard would then have
    /// nothing any more: it asks us for the content, and we ask it.
    fn give_up(&mut self) -> Result<(), Failure> {
        tracing::warn!("this desktop shares the clipboard in one direction: pages cannot paste");
        self.desk = None;
        lock(&self.shared).is_given = false;
        self.clipboard.leave()
    }

    /// Whether applications of X11 cannot paste what the desktop has.
    fn is_missing(&mut self, owner: Owner, offered: &[String]) -> Result<bool, Failure> {
        if owner == Owner::Nobody {
            return Ok(true);
        }
        let present = match self.clipboard.types() {
            Ok(present) => present,
            // The desktop owns it, for windows of X11 that have the keyboard. Pages never do.
            Err(Failure::Nothing) => return Ok(true),
            Err(Failure::Gone(error)) => return Err(error.into()),
            Err(_) => return Ok(self.is_desktop_newer),
        };
        Ok(self.is_desktop_newer && !self.is_same(offered, &present))
    }

    /// Whether X11 has what the desktop has: the desktop has brought it, or it comes from there.
    fn is_same(&mut self, offered: &[String], present: &[String]) -> bool {
        // Texts are the shortest to compare.
        let mut common = offered.iter().filter(|name| present.contains(name));
        let Some(name) = common.clone().find(|name| is_text(name)).or(common.next()) else {
            return false;
        };
        let theirs = self.clipboard.read(name).ok();
        theirs.is_some() && theirs == self.desk.as_mut().and_then(|desk| desk.read(name))
    }

    /// What the desktop has, for a page that pastes.
    fn answer(&mut self, wanted: Option<&str>) -> Answer {
        let Some(desk) = &mut self.desk else {
            return Answer::Nothing;
        };
        let mut types = desk.types();
        let text = TEXT.iter().find(|name| types.iter().any(|it| it == *name));
        let Some(wanted) = wanted else {
            if text.is_some() {
                let missing = TEXT
                    .iter()
                    .filter(|name| !types.iter().any(|it| it == *name));
                let missing: Vec<_> = missing.map(|name| (*name).to_owned()).collect();
                types.extend(missing);
            }
            types.push(OURS.to_owned());
            return Answer::Types(types);
        };
        let form = match text {
            Some(text) if TEXT.contains(&wanted) => text,
            _ => wanted,
        };
        desk.read(form).map_or(Answer::Nothing, Answer::Content)
    }
}

fn is_text(name: &str) -> bool {
    name.starts_with("text/") || TEXT.contains(&name)
}
