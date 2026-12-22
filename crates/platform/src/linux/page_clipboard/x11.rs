//! The clipboard of X11. It belongs to whoever copied last, who gives its content on request.

mod giving;

use super::super::pipes::is_readable;
use std::collections::VecDeque;
use std::io;
use std::os::fd::AsFd;
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;
use x11rb::connection::Connection;
use x11rb::errors::{ConnectError, ConnectionError, ReplyError, ReplyOrIdError};
use x11rb::protocol::Event;
use x11rb::protocol::res::{ClientIdMask, ClientIdSpec, ConnectionExt as _};
use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask,
    GetPropertyReply, Property, SelectionRequestEvent, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{CURRENT_TIME, NONE};

/// For each answer: an application that hangs must not take the clipboard down with it.
const PATIENCE: Duration = Duration::from_secs(2);
/// Of one content.
pub(super) const MOST: usize = 256 * 1024 * 1024;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        CLIPBOARD,
        INCR,
        TARGETS,
        SOLSTICE_CALL,
        SOLSTICE_TRANSFER,
    }
}

#[derive(Debug, Error)]
pub(super) enum Failure {
    #[error("there is no display: {0}")]
    NoDisplay(#[from] ConnectError),
    #[error("the display is gone: {0}")]
    Gone(#[from] ConnectionError),
    #[error("the display refused: {0}")]
    Refused(#[from] ReplyError),
    #[error("the display refused: {0}")]
    RefusedWindow(#[from] ReplyOrIdError),
    #[error("the display cannot be waited for: {0}")]
    Waiting(#[from] io::Error),
    #[error("the owner of the clipboard does not answer")]
    Silence,
    #[error("the owner of the clipboard does not have that")]
    Nothing,
    #[error("the content is too long")]
    TooLong,
}

pub(super) use giving::Answer;

type Result<T> = std::result::Result<T, Failure>;

/// Who gives the content of the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    Nobody,
    /// This very object.
    Us,
    /// Something else in this process, by its window.
    Neighbour(Window),
    Stranger,
}

/// What there is to do.
#[derive(Debug)]
pub(super) enum News {
    /// The clipboard changed hands, or its owner changed the content.
    Changed,
    /// Somebody wants what we own.
    Asked(SelectionRequestEvent),
    /// [`Caller::call`] was called.
    Called,
    /// [`Caller::dismiss`] was called.
    Dismissed,
}

/// Reaches, from another thread, the one that waits for news.
#[derive(Clone)]
pub(super) struct Caller {
    connection: Arc<RustConnection>,
    window: Window,
    call: Atom,
}

impl Caller {
    pub(super) fn call(&self) {
        self.send(0);
    }

    pub(super) fn dismiss(&self) {
        self.send(1);
    }

    fn send(&self, word: u32) {
        let message = ClientMessageEvent::new(32, self.window, self.call, [word, 0, 0, 0, 0]);
        let sent = self
            .connection
            .send_event(false, self.window, EventMask::NO_EVENT, message)
            .map(|_| self.connection.flush());
        if let Err(error) = sent {
            tracing::debug!(%error, "the display is gone");
        }
    }
}

pub(super) struct Clipboard {
    connection: Arc<RustConnection>,
    window: Window,
    atoms: Atoms,
    /// The process whose windows are neighbours.
    process: u32,
    /// What came while we were waiting for something else.
    news: VecDeque<News>,
}

impl Clipboard {
    /// `display` is a name such as `:0`, or the one of the environment.
    pub(super) fn connect(display: Option<&str>, process: u32) -> Result<Self> {
        let (connection, screen) = RustConnection::connect(display)?;
        let atoms = Atoms::new(&connection)?.reply()?;
        let window = connection.generate_id()?;
        let root = connection.setup().roots[screen].root;
        // Never shown: it only stands for us.
        connection.create_window(
            0,
            window,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )?;
        connection.res_query_version(1, 2)?.reply()?;
        Ok(Self {
            connection: Arc::new(connection),
            window,
            atoms,
            process,
            news: VecDeque::new(),
        })
    }

    /// Asks for [`News::Changed`].
    pub(super) fn follow(&self) -> Result<()> {
        self.connection.xfixes_query_version(5, 0)?.reply()?;
        self.connection.xfixes_select_selection_input(
            self.window,
            self.atoms.CLIPBOARD,
            SelectionEventMask::SET_SELECTION_OWNER
                | SelectionEventMask::SELECTION_WINDOW_DESTROY
                | SelectionEventMask::SELECTION_CLIENT_CLOSE,
        )?;
        Ok(self.connection.sync()?)
    }

    pub(super) fn caller(&self) -> Caller {
        Caller {
            connection: Arc::clone(&self.connection),
            window: self.window,
            call: self.atoms.SOLSTICE_CALL,
        }
    }

    /// Waits until `deadline` when there is one, and then says that nothing came.
    pub(super) fn next(&mut self, deadline: Option<Instant>) -> Result<Option<News>> {
        loop {
            if let Some(news) = self.news.pop_front() {
                return Ok(Some(news));
            }
            let event = match deadline {
                Some(deadline) => self.event_before(deadline)?,
                None => Some(self.connection.wait_for_event()?),
            };
            match event {
                Some(event) => self.keep(&event),
                None => return Ok(None),
            }
        }
    }

    fn event_before(&self, deadline: Instant) -> Result<Option<Event>> {
        self.connection.flush()?;
        loop {
            if let Some(event) = self.connection.poll_for_event()? {
                return Ok(Some(event));
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            is_readable(self.connection.stream().as_fd(), left)?;
        }
    }

    /// Whether the clipboard changed since the last news.
    pub(super) fn has_changed(&mut self) -> Result<bool> {
        // The answer comes after everything that happened before the question.
        self.connection.sync()?;
        while let Some(event) = self.connection.poll_for_event()? {
            self.keep(&event);
        }
        Ok(self.news.iter().any(|news| matches!(news, News::Changed)))
    }

    fn keep(&mut self, event: &Event) {
        let news = match event {
            Event::XfixesSelectionNotify(_) => News::Changed,
            Event::SelectionRequest(request) => News::Asked(*request),
            Event::ClientMessage(call) if call.type_ == self.atoms.SOLSTICE_CALL => {
                match call.data.as_data32()[0] {
                    0 => News::Called,
                    _ => News::Dismissed,
                }
            }
            _ => return,
        };
        self.news.push_back(news);
    }

    fn wait_for<T>(&mut self, wanted: impl Fn(&Event) -> Option<T>) -> Result<T> {
        let deadline = Instant::now() + PATIENCE;
        while let Some(event) = self.event_before(deadline)? {
            if let Some(found) = wanted(&event) {
                return Ok(found);
            }
            self.keep(&event);
        }
        Err(Failure::Silence)
    }

    pub(super) fn owner(&self) -> Result<Owner> {
        let question = self.connection.get_selection_owner(self.atoms.CLIPBOARD)?;
        let owner = question.reply()?.owner;
        Ok(if owner == NONE {
            Owner::Nobody
        } else if owner == self.window {
            Owner::Us
        } else if self.process_of(owner) == Some(self.process) {
            Owner::Neighbour(owner)
        } else {
            Owner::Stranger
        })
    }

    /// `None` for a window that has just disappeared, or that belongs to another machine.
    fn process_of(&self, window: Window) -> Option<u32> {
        let mask = ClientIdMask::LOCAL_CLIENT_PID;
        let client = window;
        let question = self
            .connection
            .res_query_client_ids(&[ClientIdSpec { client, mask }]);
        let answer = question.ok()?.reply().ok()?;
        answer.ids.first()?.value.first().copied()
    }

    /// From now on, whoever pastes asks us.
    pub(super) fn take(&self) -> Result<()> {
        self.give_to(self.window)
    }

    /// From now on, there is nothing to paste.
    pub(super) fn leave(&self) -> Result<()> {
        self.give_to(NONE)
    }

    fn give_to(&self, owner: Window) -> Result<()> {
        self.connection
            .set_selection_owner(owner, self.atoms.CLIPBOARD, CURRENT_TIME)?;
        self.connection.flush()?;
        Ok(())
    }

    /// The forms in which the owner gives the content, as media types when they have one.
    pub(super) fn types(&mut self) -> Result<Vec<String>> {
        let targets = self.convert(self.atoms.TARGETS)?;
        let atoms = targets.value32().ok_or(Failure::Nothing)?;
        let questions: Vec<_> = atoms
            .map(|atom| self.connection.get_atom_name(atom))
            .collect::<std::result::Result<_, _>>()?;
        let names = questions.into_iter().filter_map(|name| name.reply().ok());
        Ok(names
            .filter_map(|name| String::from_utf8(name.name).ok())
            .collect())
    }

    pub(super) fn read(&mut self, form: &str) -> Result<Vec<u8>> {
        let target = self.atom(form)?;
        let first = self.convert(target)?;
        if first.type_ != self.atoms.INCR {
            return Ok(first.value);
        }
        // The owner writes a piece each time we take the previous one away, then an empty one.
        let mut content = Vec::new();
        let (window, transfer) = (self.window, self.atoms.SOLSTICE_TRANSFER);
        loop {
            self.wait_for(|event| match event {
                Event::PropertyNotify(it) if it.window == window && it.atom == transfer => {
                    (it.state == Property::NEW_VALUE).then_some(())
                }
                _ => None,
            })?;
            let piece = self.take_transfer()?.value;
            if piece.is_empty() {
                return Ok(content);
            }
            content.extend(piece);
            if content.len() > MOST {
                return Err(Failure::TooLong);
            }
        }
    }

    fn convert(&mut self, target: Atom) -> Result<GetPropertyReply> {
        let (window, transfer) = (self.window, self.atoms.SOLSTICE_TRANSFER);
        self.connection.delete_property(window, transfer)?;
        let clipboard = self.atoms.CLIPBOARD;
        self.connection
            .convert_selection(window, clipboard, target, transfer, CURRENT_TIME)?;
        let answer = self.wait_for(|event| match event {
            Event::SelectionNotify(it) if it.requestor == window && it.target == target => {
                Some(it.property)
            }
            _ => None,
        })?;
        if answer == NONE {
            return Err(Failure::Nothing);
        }
        self.take_transfer()
    }

    fn take_transfer(&self) -> Result<GetPropertyReply> {
        let (window, transfer) = (self.window, self.atoms.SOLSTICE_TRANSFER);
        let whole = u32::MAX / 4;
        let question =
            self.connection
                .get_property(true, window, transfer, AtomEnum::ANY, 0, whole)?;
        Ok(question.reply()?)
    }

    fn atom(&self, name: &str) -> Result<Atom> {
        let question = self.connection.intern_atom(false, name.as_bytes())?;
        Ok(question.reply()?.atom)
    }
}
