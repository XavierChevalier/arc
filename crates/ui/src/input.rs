//! What the shell feeds to the toolkit. The types belong to the toolkit: any windowing library can
//! be translated to them.

use crate::geometry::Point;
use std::fmt;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    PointerMoved(Point),
    PointerPressed(PointerButton),
    PointerReleased(PointerButton),
    /// The pointer left the window.
    PointerLeft,
    Wheel(WheelDelta),
    /// Fingers rest on the touchpad, or have left it. Not every system tells. Some go on scrolling
    /// by themselves after that, with ordinary [`Self::Wheel`]s, and tell again when it is over.
    FingersResting(bool),
    /// Two fingers move apart: by how much what is under them grows, as a share of its size.
    Pinch(f32),
    ModifiersChanged(Modifiers),
    KeyDown(KeyInput),
    KeyUp(KeyInput),
    /// Text being composed with an input method, and the selected range within it, in bytes.
    ImePreedit {
        text: String,
        cursor: Option<(usize, usize)>,
    },
    ImeCommit(String),
    /// The text of the clipboard, in answer to [`ClipboardRequest::Read`](crate::ClipboardRequest).
    Paste(String),
    WindowFocused(bool),
    /// Files dropped from another application, where the pointer is.
    FilesDropped(Vec<PathBuf>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerButton {
    Primary,
    Middle,
    Secondary,
    Back,
    Forward,
}

/// Positive values reveal what is above or on the left, like the finger that moves the content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelDelta {
    /// Notches of a mouse wheel.
    Lines { x: f32, y: f32 },
    /// Logical pixels of a touchpad.
    Pixels { x: f32, y: f32 },
}

impl WheelDelta {
    const LINE: f32 = 40.0;

    pub fn pixels(self) -> Point {
        match self {
            Self::Lines { x, y } => Point::new(x * Self::LINE, y * Self::LINE),
            Self::Pixels { x, y } => Point::new(x, y),
        }
    }

    /// Whether the device reports fine movements: no smoothing should be added.
    pub fn is_precise(self) -> bool {
        matches!(self, Self::Pixels { .. })
    }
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

impl Modifiers {
    pub const NONE: Self = Self {
        shift: false,
        control: false,
        alt: false,
        meta: false,
    };
    pub const SHIFT: Self = Self {
        shift: true,
        ..Self::NONE
    };
    pub const CONTROL: Self = Self {
        control: true,
        ..Self::NONE
    };
    pub const ALT: Self = Self {
        alt: true,
        ..Self::NONE
    };
    pub const META: Self = Self {
        meta: true,
        ..Self::NONE
    };
}

/// The meaning of a key once the layout and the modifiers are applied.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Character(String),
    Enter,
    Tab,
    Space,
    Escape,
    Backspace,
    Delete,
    Insert,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    PageUp,
    PageDown,
    Function(u8),
    /// Opens the menu of what has the focus.
    ContextMenu,
    /// A key the toolkit has no use for.
    Other,
}

impl From<char> for Key {
    fn from(character: char) -> Self {
        Self::Character(character.to_string())
    }
}

/// A key and the modifiers held with it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub key: Key,
    pub modifiers: Modifiers,
}

impl From<Key> for Chord {
    fn from(key: Key) -> Self {
        Self {
            key,
            modifiers: Modifiers::NONE,
        }
    }
}

impl From<char> for Chord {
    fn from(character: char) -> Self {
        Key::from(character).into()
    }
}

impl From<(Modifiers, Key)> for Chord {
    fn from((modifiers, key): (Modifiers, Key)) -> Self {
        Self { key, modifiers }
    }
}

/// Codes for page surfaces, where they travel untouched. The toolkit only reads them to know a key
/// whose layout has no Latin letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NativeKey {
    pub virtual_key: u16,
    pub scan_code: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyInput {
    pub key: Key,
    /// What the key types, if anything.
    pub text: Option<String>,
    pub modifiers: Modifiers,
    pub repeat: bool,
    pub native: NativeKey,
}

impl KeyInput {
    pub fn new(chord: impl Into<Chord>) -> Self {
        let Chord { key, modifiers } = chord.into();
        Self {
            text: typed_text(&key, modifiers),
            key,
            modifiers,
            repeat: false,
            native: NativeKey::default(),
        }
    }

    /// Whether both come from the same key of the keyboard: its meaning may change between the time
    /// it goes down and up, when Shift is released first.
    pub(crate) fn is_same_key(&self, other: &Self) -> bool {
        if self.native == NativeKey::default() {
            self.key == other.key
        } else {
            self.native.scan_code == other.native.scan_code
        }
    }

    /// The character of the key, for shortcuts such as Ctrl and C: the one it types or else, for a
    /// letter of another alphabet, the Latin letter of the same key on other keyboards.
    pub(crate) fn shortcut_character(&self) -> Option<char> {
        let Key::Character(text) = &self.key else {
            return None;
        };
        let typed = text.chars().next()?;
        Some(self.latin_letter().unwrap_or(typed).to_ascii_lowercase())
    }

    fn latin_letter(&self) -> Option<char> {
        let Key::Character(text) = &self.key else {
            return None;
        };
        let is_foreign = |typed: char| typed.is_alphabetic() && !typed.is_ascii();
        let position = u8::try_from(self.native.virtual_key).ok()?;
        let letter = char::from(position);
        let concerned = text.chars().next().is_some_and(is_foreign) && letter.is_ascii_uppercase();
        concerned.then(|| letter.to_ascii_lowercase())
    }

    pub(crate) fn matches(&self, chord: &Chord) -> bool {
        let latin = || self.latin_letter().map(Key::from);
        let is_key = self.key == chord.key || latin().is_some_and(|key| key == chord.key);
        is_key && self.modifiers == chord.modifiers
    }
}

fn typed_text(key: &Key, modifiers: Modifiers) -> Option<String> {
    if modifiers.control || modifiers.meta {
        return None;
    }
    match key {
        Key::Character(text) => Some(text.clone()),
        Key::Space => Some(" ".into()),
        _ => None,
    }
}

/// The conventions the user is used to: which keys copy, select a word, and so on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Platform {
    MacOs,
    Linux,
}

impl Platform {
    /// The system the program runs on.
    pub const CURRENT: Self = if cfg!(target_os = "macos") {
        Self::MacOs
    } else {
        Self::Linux
    };
}

/// The shape of the pointer.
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

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Character(text) => f.write_str(text),
            Self::Function(number) => write!(f, "F{number}"),
            other => write!(f, "{other:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_held_with_control_types_nothing() {
        let copy = KeyInput::new((Modifiers::CONTROL, Key::from('c')));
        assert_eq!(copy.text, None);
        assert_eq!(KeyInput::new(Key::from('c')).text.as_deref(), Some("c"));
    }

    #[test]
    fn a_notch_of_the_wheel_is_worth_several_pixels() {
        let notch = WheelDelta::Lines { x: 0.0, y: 1.0 };
        let touch = WheelDelta::Pixels { x: 0.0, y: 1.0 };
        assert!(notch.pixels().y > touch.pixels().y);
        assert!(touch.is_precise() && !notch.is_precise());
    }
}
