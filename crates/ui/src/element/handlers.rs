use super::events::{Click, Drag, FileDrop, Swipe, Wheel};
use super::{Adjust, Send, Transfer};
use crate::input::Chord;
use std::fmt;
use std::rc::Rc;

/// A message ready to send, or a way to make one from the details of the interaction.
pub(crate) enum Reaction<M, E> {
    Send(M),
    Make(Rc<dyn Fn(E) -> M>),
}

impl<M: Clone, E> Clone for Reaction<M, E> {
    fn clone(&self) -> Self {
        match self {
            Self::Send(message) => Self::Send(message.clone()),
            Self::Make(make) => Self::Make(make.clone()),
        }
    }
}

impl<M: Clone, E> Reaction<M, E> {
    pub(crate) fn message(&self, event: E) -> M {
        match self {
            Self::Send(message) => message.clone(),
            Self::Make(make) => make(event),
        }
    }
}

/// Sent when the user comes to an element and when they are done with it.
#[derive(Clone)]
pub(crate) struct Linger<M> {
    pub come: M,
    pub go: M,
}

/// Every message an element may send.
pub(crate) struct Handlers<M> {
    pub click: Option<Reaction<M, Click>>,
    pub double_click: Option<Reaction<M, Click>>,
    pub middle_click: Option<Reaction<M, Click>>,
    pub secondary_click: Option<Reaction<M, Click>>,
    pub press: Option<Reaction<M, Click>>,
    pub press_outside: Option<M>,
    pub enter: Option<M>,
    pub leave: Option<M>,
    pub point: Option<M>,
    pub linger: Option<Linger<M>>,
    pub drag: Option<Reaction<M, Drag>>,
    pub wheel: Option<Reaction<M, Wheel>>,
    pub swipe: Option<Reaction<M, Swipe>>,
    pub files: Option<Reaction<M, FileDrop>>,
    pub transfer: Option<Box<Transfer<M>>>,
    pub adjust: Option<Adjust<M>>,
    /// Sent after some milliseconds.
    pub expiry: Option<(f64, M)>,
    pub keys: Vec<(Chord, M)>,
    pub escape: Option<M>,
    pub focus: Option<M>,
    pub blur: Option<M>,
    /// The element is a form.
    pub send: Option<Send<M>>,
    /// Sends the form around.
    pub sends: bool,
}

impl<M> Default for Handlers<M> {
    fn default() -> Self {
        Self {
            click: None,
            double_click: None,
            middle_click: None,
            secondary_click: None,
            press: None,
            press_outside: None,
            enter: None,
            leave: None,
            point: None,
            linger: None,
            drag: None,
            wheel: None,
            swipe: None,
            files: None,
            transfer: None,
            adjust: None,
            expiry: None,
            keys: Vec::new(),
            escape: None,
            focus: None,
            blur: None,
            send: None,
            sends: false,
        }
    }
}

impl<M> Handlers<M> {
    /// Does something when the primary button goes down or is clicked.
    pub(crate) fn takes_primary(&self) -> bool {
        self.activates()
            || self.double_click.is_some()
            || self.press.is_some()
            || self.adjust.is_some()
            || self.can_be_dragged()
    }

    pub(crate) fn can_be_dragged(&self) -> bool {
        let transfer = self.transfer.as_ref();
        self.drag.is_some() || transfer.is_some_and(|transfer| transfer.payload.is_some())
    }

    /// Needs the pointer: what is below must not react in its place.
    pub(crate) fn takes_pointer(&self) -> bool {
        self.takes_primary()
            || self.middle_click.is_some()
            || self.secondary_click.is_some()
            || self.enter.is_some()
            || self.leave.is_some()
            || self.point.is_some()
            || self.linger.is_some()
            || self.wheel.is_some()
            || self.swipe.is_some()
            || self.expiry.is_some()
            || self.files.is_some()
            || self
                .transfer
                .as_ref()
                .is_some_and(|transfer| transfer.is_target())
    }

    /// The keyboard can do the equivalent of a click.
    pub(crate) fn activates(&self) -> bool {
        self.click.is_some() || self.sends
    }
}

impl<M> fmt::Debug for Handlers<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Handlers")
            .field("takes_pointer", &self.takes_pointer())
            .field("keys", &self.keys.len())
            .finish_non_exhaustive()
    }
}
