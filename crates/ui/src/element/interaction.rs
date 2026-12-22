//! The methods that connect an element to the pointer and the keyboard.

use super::{Click, Drag, Element, FileDrop, Handlers, Linger, Reaction, Swipe, Wheel};
use crate::input::Chord;
use std::borrow::Cow;
use std::rc::Rc;

impl<M> Element<M> {
    pub(super) fn handlers(&mut self) -> &mut Handlers<M> {
        self.handlers.get_or_insert_default()
    }

    /// Sent by a click, or by Enter and Space when the element has the focus.
    pub fn on_click(mut self, message: M) -> Self {
        self.handlers().click = Some(Reaction::Send(message));
        self
    }

    /// Like [`Self::on_click`], when the message depends on the modifiers or the position.
    pub fn on_click_with(mut self, make: impl Fn(Click) -> M + 'static) -> Self {
        self.handlers().click = Some(Reaction::Make(Rc::new(make)));
        self
    }

    /// Sent instead of the click by the second of two quick clicks.
    pub fn on_double_click(mut self, message: M) -> Self {
        self.handlers().double_click = Some(Reaction::Send(message));
        self
    }

    pub fn on_middle_click(mut self, message: M) -> Self {
        self.handlers().middle_click = Some(Reaction::Send(message));
        self
    }

    /// Sent as soon as the secondary button goes down: the time to open a context menu.
    pub fn on_secondary_click(mut self, make: impl Fn(Click) -> M + 'static) -> Self {
        self.handlers().secondary_click = Some(Reaction::Make(Rc::new(make)));
        self
    }

    /// Sent when the primary button goes down, before the click is certain.
    pub fn on_press(mut self, message: M) -> Self {
        self.handlers().press = Some(Reaction::Send(message));
        self
    }

    /// Like [`Self::on_press`], and tells where: the first step of a gesture that begins before the
    /// pointer has moved.
    pub fn on_press_with(mut self, make: impl Fn(Click) -> M + 'static) -> Self {
        self.handlers().press = Some(Reaction::Make(Rc::new(make)));
        self
    }

    /// Sent when any button goes down anywhere else: the way to close a menu. For an
    /// [`anchored`](crate::PaintStyle::anchored) element, the parent it hangs from is not
    /// elsewhere: it has its own way to close what it opened.
    pub fn on_press_outside(mut self, message: M) -> Self {
        self.handlers().press_outside = Some(message);
        self
    }

    /// Sent when the pointer comes over the element and when it goes away. `leave` is also sent if
    /// the element disappears under the pointer.
    pub fn on_hover(mut self, enter: M, leave: M) -> Self {
        let handlers = self.handlers();
        handlers.enter = Some(enter);
        handlers.leave = Some(leave);
        self
    }

    /// Sent each time the pointer moves over the element. Unlike [`Self::on_hover`], an element
    /// that appears under a still pointer says nothing: the user did not point at it.
    pub fn on_point(mut self, message: M) -> Self {
        self.handlers().point = Some(message);
        self
    }

    /// Like [`Self::on_hover`], for something that goes away with the pointer. The user is still
    /// there while a menu of the element is open, while they carry something over it, and while
    /// they hold a button pressed on it. `go` is not sent if the element disappears.
    pub fn on_linger(mut self, come: M, go: M) -> Self {
        self.handlers().linger = Some(Linger { come, go });
        self
    }

    /// Follows the pointer while the primary button is held. A gesture that became a drag is not a
    /// click.
    pub fn on_drag(mut self, make: impl Fn(Drag) -> M + 'static) -> Self {
        self.handlers().drag = Some(Reaction::Make(Rc::new(make)));
        self
    }

    pub fn on_wheel(mut self, make: impl Fn(Wheel) -> M + 'static) -> Self {
        self.handlers().wheel = Some(Reaction::Make(Rc::new(make)));
        self
    }

    /// Follows two fingers that go sideways on a touchpad, wherever they are over the element, even
    /// over a list that scrolls the other way. The end comes when they stop.
    pub fn on_swipe(mut self, make: impl Fn(Swipe) -> M + 'static) -> Self {
        self.handlers().swipe = Some(Reaction::Make(Rc::new(make)));
        self
    }

    /// Files dropped from another application.
    pub fn on_files_dropped(mut self, make: impl Fn(FileDrop) -> M + 'static) -> Self {
        self.handlers().files = Some(Reaction::Make(Rc::new(make)));
        self
    }

    /// Sent once the element has been on screen for this long, not counting the time during which
    /// the pointer or the focus is on it: to take a passing message away.
    pub fn expires_after(mut self, millis: f64, message: M) -> Self {
        self.handlers().expiry = Some((millis, message));
        self
    }

    /// Sent when a key goes down while the element or a descendant has the focus. The closest
    /// element that knows the key wins.
    pub fn on_key(mut self, chord: impl Into<Chord>, message: M) -> Self {
        self.handlers().keys.push((chord.into(), message));
        self
    }

    /// Sent by Escape: to the closest ancestor of the focus, or else to the topmost element that
    /// listens.
    pub fn on_escape(mut self, message: M) -> Self {
        self.handlers().escape = Some(message);
        self
    }

    /// Sent when the element gets and loses the keyboard focus.
    pub fn on_focus(mut self, gained: M, lost: M) -> Self {
        let handlers = self.handlers();
        handlers.focus = Some(gained);
        handlers.blur = Some(lost);
        self
    }

    /// Ignores the user, along with its descendants. Clicks do not reach what is behind.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.flags.disabled = disabled;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.flags.selected = selected;
        self
    }

    /// Takes the keyboard focus when pressed. Elements with [`Self::on_click`] do not need it to be
    /// reached with Tab; pressing them leaves the focus where it is.
    pub fn focusable(mut self) -> Self {
        self.flags.focusable = true;
        self
    }

    /// Scrolls the element into view when this becomes true: for the selected row of a list.
    pub fn revealed(mut self, revealed: bool) -> Self {
        self.flags.revealed = revealed;
        self
    }

    /// Leaves the element out of the Tab order: arrows reach it, or nothing does.
    pub fn skip_tab(mut self, skip: bool) -> Self {
        self.flags.skip_tab = skip;
        self
    }

    /// Takes the focus when it appears.
    pub fn autofocus(mut self) -> Self {
        self.flags.focusable = true;
        self.flags.autofocus = true;
        self
    }

    /// Keeps the focus inside while the element exists, then gives it back. For dialogs and menus.
    pub fn focus_trap(mut self) -> Self {
        self.flags.focus_trap = true;
        self
    }

    /// Lets the pointer reach what is behind the element and its descendants.
    pub fn ignore_pointer(mut self) -> Self {
        self.flags.ignore_pointer = true;
        self
    }

    /// Makes descendants react to the pointer being over this element; see
    /// [`Self::when_group_hovered`].
    pub fn hover_group(mut self) -> Self {
        self.flags.hover_group = true;
        self
    }

    /// A short explanation shown after the pointer rests on the element.
    pub fn tooltip(mut self, text: impl Into<Cow<'static, str>>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
}
