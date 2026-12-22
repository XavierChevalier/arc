//! What the shell gets back.

use crate::geometry::Point;
use crate::input::{Cursor, KeyInput, Modifiers, PointerButton};
use crate::scene::{Rect, Scene};
use crate::time::Wake;
use std::path::PathBuf;

/// The outcome of [`Ui::frame`](crate::Ui::frame).
#[derive(Debug)]
pub struct Frame<M> {
    pub scene: Scene,
    pub cursor: Cursor,
    /// When to draw again if nothing happens.
    pub wake: Wake,
    /// Drawing may send messages too: an element that vanishes under the pointer is left.
    pub messages: Vec<M>,
    pub passthrough: Vec<Passthrough>,
    /// Where the pages are, to give them the right size.
    pub surfaces: Vec<SurfacePlacement>,
    /// For input methods: where the user is typing, or `None` to turn them off. Pages take care of
    /// themselves.
    pub text_input: Option<TextInputArea>,
}

/// The text field that has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextInputArea {
    /// The caret in window coordinates: the list of candidates opens next to it.
    pub caret: Rect,
    /// Must not be learned nor suggested by anyone.
    pub password: bool,
}

/// What a text field asks of the clipboard. The shell owns it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardRequest {
    Write(String),
    /// To be answered with [`Input::Paste`](crate::Input::Paste).
    Read,
}

/// The outcome of [`Ui::handle`](crate::Ui::handle).
#[derive(Debug)]
pub struct Response<M> {
    pub messages: Vec<M>,
    pub passthrough: Vec<Passthrough>,
    /// To be done in order.
    pub clipboard: Vec<ClipboardRequest>,
    pub cursor: Cursor,
    /// When to draw, not counting what the messages will change.
    pub wake: Wake,
    /// Someone made use of the input. Otherwise the shell is free to, for instance as a shortcut.
    pub consumed: bool,
}

impl<M> Response<M> {
    /// Whether the picture on screen is out of date.
    pub fn needs_redraw(&self) -> bool {
        self.wake == Wake::Now
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfacePlacement {
    pub surface: u64,
    /// In window coordinates, before any animated scale: the size the page must have.
    pub rect: Rect,
    pub visible: bool,
}

/// An input for a page surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Passthrough {
    pub surface: u64,
    pub event: SurfaceEvent,
}

/// Positions are relative to the top left corner of the surface, in its own logical pixels. They
/// may be outside while a button is held.
#[derive(Clone, Debug, PartialEq)]
pub enum SurfaceEvent {
    PointerMoved {
        position: Point,
        modifiers: Modifiers,
        buttons: Buttons,
    },
    PointerLeft,
    PointerPressed {
        position: Point,
        button: PointerButton,
        clicks: u8,
        modifiers: Modifiers,
    },
    PointerReleased {
        position: Point,
        button: PointerButton,
        clicks: u8,
        modifiers: Modifiers,
    },
    Wheel {
        position: Point,
        /// In logical pixels.
        delta: Point,
        precise: bool,
        modifiers: Modifiers,
    },
    /// Fingers rest on the touchpad, or have left it.
    FingersResting(bool),
    KeyDown(KeyInput),
    KeyUp(KeyInput),
    ImePreedit {
        text: String,
        cursor: Option<(usize, usize)>,
    },
    ImeCommit(String),
    /// The surface got or lost the keyboard focus, or the window did.
    Focused(bool),
    FilesDropped {
        paths: Vec<PathBuf>,
        position: Point,
    },
}

/// Pointer buttons held down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons {
    pub primary: bool,
    pub middle: bool,
    pub secondary: bool,
}

impl Buttons {
    pub(super) fn set(&mut self, button: PointerButton, held: bool) {
        match button {
            PointerButton::Primary => self.primary = held,
            PointerButton::Middle => self.middle = held,
            PointerButton::Secondary => self.secondary = held,
            PointerButton::Back | PointerButton::Forward => {}
        }
    }

    pub(super) fn any(self) -> bool {
        self.primary || self.middle || self.secondary
    }
}

/// How much work the last frame took. Counted rather than timed, so that tests can rely on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub elements: usize,
    /// Size computations that no cache could avoid.
    pub measured: u64,
    /// Texts whose glyphs had to be found.
    pub shaped: u64,
    /// How long these texts were together, in bytes.
    pub shaped_bytes: u64,
    /// Texts broken into lines again at another width.
    pub wrapped: u64,
}

/// Collects the consequences of an input or of a new view.
pub(super) struct Outcome<M> {
    pub messages: Vec<M>,
    pub passthrough: Vec<Passthrough>,
    pub clipboard: Vec<ClipboardRequest>,
    pub redraw: bool,
    pub consumed: bool,
}

impl<M> Default for Outcome<M> {
    fn default() -> Self {
        Self {
            messages: Vec::new(),
            passthrough: Vec::new(),
            clipboard: Vec::new(),
            redraw: false,
            consumed: false,
        }
    }
}

impl<M> Outcome<M> {
    pub(super) fn pass(&mut self, surface: u64, event: SurfaceEvent) {
        self.passthrough.push(Passthrough { surface, event });
        self.consumed = true;
    }

    pub(super) fn send(&mut self, message: Option<M>) {
        if let Some(message) = message {
            self.messages.push(message);
            self.consumed = true;
        }
    }
}
