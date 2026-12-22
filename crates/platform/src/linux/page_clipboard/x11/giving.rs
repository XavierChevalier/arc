//! Answers to those who paste what we own.

use super::{Clipboard, Result};
use x11rb::NONE;
use x11rb::connection::Connection as _;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, EventMask, PropMode, Property,
    SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent,
};
use x11rb::wrapper::ConnectionExt as _;

/// Requests of X11 are limited in size. What is longer goes in several pieces.
const PIECE: usize = 128 * 1024;

/// What an application gets from us.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in super::super) enum Answer {
    Types(Vec<String>),
    Content(Vec<u8>),
    Nothing,
}

impl Clipboard {
    /// The name of what is asked; `None` for the list of what there is.
    pub(in super::super) fn wanted(
        &self,
        request: &SelectionRequestEvent,
    ) -> Result<Option<String>> {
        if request.target == self.atoms.TARGETS {
            return Ok(None);
        }
        let name = self.connection.get_atom_name(request.target)?.reply()?.name;
        Ok(Some(String::from_utf8_lossy(&name).into_owned()))
    }

    pub(in super::super) fn answer(
        &mut self,
        request: &SelectionRequestEvent,
        answer: Answer,
    ) -> Result<()> {
        let window = request.requestor;
        // Very old applications leave it to us.
        let property = match request.property {
            NONE => request.target,
            property => property,
        };
        let target = request.target;
        let replace = PropMode::REPLACE;
        match answer {
            Answer::Nothing => self.notify(request, NONE)?,
            Answer::Types(types) => {
                let mut atoms = vec![self.atoms.TARGETS];
                for name in types {
                    atoms.push(self.atom(&name)?);
                }
                self.connection.change_property32(
                    replace,
                    window,
                    property,
                    AtomEnum::ATOM,
                    &atoms,
                )?;
                self.notify(request, property)?;
            }
            Answer::Content(content) if content.len() <= PIECE => {
                self.connection
                    .change_property8(replace, window, property, target, &content)?;
                self.notify(request, property)?;
            }
            Answer::Content(content) => self.give_in_pieces(request, property, &content)?,
        }
        self.connection.flush()?;
        Ok(())
    }

    /// The next piece goes when the previous one was taken away. An empty one is the last.
    fn give_in_pieces(
        &mut self,
        request: &SelectionRequestEvent,
        property: Atom,
        content: &[u8],
    ) -> Result<()> {
        let (window, replace) = (request.requestor, PropMode::REPLACE);
        let changes = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        self.connection.change_window_attributes(window, &changes)?;
        let length = [u32::try_from(content.len()).unwrap_or(u32::MAX)];
        let incr = self.atoms.INCR;
        self.connection
            .change_property32(replace, window, property, incr, &length)?;
        self.notify(request, property)?;
        for piece in content.chunks(PIECE).chain([&[][..]]) {
            self.wait_for(|event| match event {
                Event::PropertyNotify(it) if it.window == window && it.atom == property => {
                    (it.state == Property::DELETE).then_some(())
                }
                _ => None,
            })?;
            self.connection
                .change_property8(replace, window, property, request.target, piece)?;
        }
        Ok(())
    }

    fn notify(&self, request: &SelectionRequestEvent, property: Atom) -> Result<()> {
        let event = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property,
        };
        self.connection
            .send_event(false, request.requestor, EventMask::NO_EVENT, event)?;
        Ok(())
    }
}
