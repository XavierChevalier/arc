use solstice_domain::geometry::Point;
use std::path::PathBuf;

/// Input forwarded to a page, in page coordinates (logical pixels).
#[derive(Clone, Debug, PartialEq)]
pub enum PageInput {
    PointerMoved {
        position: Point,
        modifiers: Modifiers,
        buttons: Buttons,
    },
    PointerLeft,
    PointerPressed {
        position: Point,
        button: Button,
        clicks: u8,
        modifiers: Modifiers,
    },
    PointerReleased {
        position: Point,
        button: Button,
        clicks: u8,
        modifiers: Modifiers,
    },
    Wheel {
        position: Point,
        /// Logical pixels; positive values move the content down and to the right.
        delta: Point,
        precise: bool,
        modifiers: Modifiers,
    },
    /// Fingers rest on the touchpad, or have left it. If they went sideways in between and the
    /// page had no use for it, they turn back or forward.
    FingersResting(bool),
    Key(KeyInput),
    /// Files dropped on the page from another application.
    DropFiles {
        position: Point,
        paths: Vec<PathBuf>,
    },
    /// Text being composed with an input method.
    Compose {
        text: String,
        cursor: Option<(usize, usize)>,
    },
    Commit {
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyInput {
    pub pressed: bool,
    pub repeat: bool,
    /// Windows virtual key code, the vocabulary Chromium speaks on every platform.
    pub virtual_key: u16,
    /// XKB key code on Linux, virtual key code on macOS; zero when unknown.
    pub native_key: u32,
    /// Text produced by the key, if any.
    pub text: Option<String>,
    /// What is written on the key, with Shift and `AltGr`. A shortcut and a release have it too.
    pub written: Option<String>,
    pub modifiers: Modifiers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Left,
    Middle,
    Right,
    Back,
    Forward,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each modifier is held or not"
)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    /// Command on macOS, Super elsewhere.
    pub meta: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Buttons {
    pub left: bool,
    pub middle: bool,
    pub right: bool,
}

/// Pointer shape requested by a page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cursor {
    #[default]
    Default,
    Pointer,
    Text,
    Move,
    Grab,
    Grabbing,
    NotAllowed,
    Crosshair,
    Wait,
    Progress,
    Help,
    ResizeHorizontal,
    ResizeVertical,
    ResizeDiagonalDown,
    ResizeDiagonalUp,
    ZoomIn,
    ZoomOut,
    Hidden,
}
