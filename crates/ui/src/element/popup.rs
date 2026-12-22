//! Menus and popovers: content that opens from an element and closes on its own.

use super::Element;
use std::fmt;

/// What opens a popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opening {
    /// The primary button, or Enter.
    Press,
    /// The secondary button, or Shift and F10.
    Context,
    /// The pointer resting on an item of a menu, or the right arrow.
    Submenu,
}

pub(crate) struct Popup<M> {
    pub opening: Opening,
    pub build: Box<dyn Fn() -> Element<M>>,
}

impl<M> fmt::Debug for Popup<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Popup").field(&self.opening).finish()
    }
}

/// Popups need no state in the application: the toolkit opens them, keeps the focus inside, and
/// closes them when the user presses elsewhere, hits Escape, leaves the window or activates an
/// element marked with [`Element::dismisses`]. `content` is called while the popup is open.
///
/// The content hangs under the element unless it says otherwise with
/// [`anchored`](crate::PaintStyle::anchored). It inherits its text style from the view, not from
/// the element. Give it a [`presence`](Element::presence) to animate it.
impl<M> Element<M> {
    /// Opens `content` when pressed: a menu, a popover.
    pub fn popup(self, content: impl Fn() -> Self + 'static) -> Self {
        self.with_popup(Opening::Press, content)
    }

    /// Opens `content` under the pointer when pressed with the secondary button.
    pub fn context_menu(self, content: impl Fn() -> Self + 'static) -> Self {
        self.with_popup(Opening::Context, content)
    }

    /// Opens `content` beside this item of a menu when the pointer rests on it.
    pub fn submenu(self, content: impl Fn() -> Self + 'static) -> Self {
        self.with_popup(Opening::Submenu, content)
    }

    fn with_popup(mut self, opening: Opening, content: impl Fn() -> Self + 'static) -> Self {
        self.popups.retain(|popup| popup.opening != opening);
        self.popups.push(Popup {
            opening,
            build: Box::new(content),
        });
        self
    }

    /// Closes the popups around when activated: for the items of a menu.
    pub fn dismisses(mut self) -> Self {
        self.flags.dismisses = true;
        self
    }

    /// Takes the focus when the pointer comes over it, as the items of a menu do.
    pub fn focus_on_hover(mut self) -> Self {
        self.flags.focus_on_hover = true;
        self
    }

    /// Lets the arrow keys move the focus between the elements inside.
    pub fn arrow_keys(mut self, arrows: ArrowKeys) -> Self {
        self.flags.arrows = Some(arrows);
        self
    }
}

/// How the arrow keys move the focus inside an element. Home and End go to the first and to the
/// last one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrowKeys {
    pub(crate) axis: ArrowAxis,
    pub(crate) chooses: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArrowAxis {
    Vertical,
    Horizontal,
    Grid,
}

impl ArrowKeys {
    /// Up and down, in the order of the view.
    pub const VERTICAL: Self = Self::along(ArrowAxis::Vertical);
    /// Left and right, in the order of the view.
    pub const HORIZONTAL: Self = Self::along(ArrowAxis::Horizontal);
    /// Every arrow, to the closest element that way.
    pub const GRID: Self = Self::along(ArrowAxis::Grid);

    const fn along(axis: ArrowAxis) -> Self {
        Self {
            axis,
            chooses: false,
        }
    }

    /// Also activates the element reached, as in a group of exclusive choices.
    #[must_use]
    pub const fn choosing(self) -> Self {
        Self {
            chooses: true,
            ..self
        }
    }
}
