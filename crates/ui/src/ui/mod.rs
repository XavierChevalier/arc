//! The state behind a view: what was drawn last, what the user is doing with it.

mod access;
mod adjust;
mod arrows;
mod carry;
mod dresser;
mod expiry;
mod field;
mod focus;
mod form;
mod frame;
mod glide;
mod hover;
mod interaction;
mod keyboard;
mod linger;
mod mood;
mod past;
mod popups;
mod press;
mod response;
mod scroll;
mod tooltip;
mod values;

pub use carry::Lift;
pub use focus::FocusMove;
pub use response::{
    Buttons, ClipboardRequest, Frame, Passthrough, Response, Stats, SurfaceEvent, SurfacePlacement,
    TextInputArea,
};

use crate::element::{ElementId, ElementKey};
use crate::geometry::{Point, Viewport};
use crate::input::{Input, Platform};
use crate::memory::Memory;
use crate::text::Fonts;
use crate::time::{Time, Wake};
use crate::tree::Tree;
use carry::{Carrying, Landing};
use interaction::Interaction;
use popups::Popups;
use response::Outcome;
use scroll::{BarDrag, Reveal, Swiping, WheelLatch};
use std::fmt;
use tooltip::{TooltipState, TooltipView};
use values::Values;

/// Turns views into scenes, and input into messages. One per window.
///
/// The shell calls [`frame`](Self::frame) with a fresh view when something changed, and
/// [`handle`](Self::handle) for each input. Input is understood against the last view given.
pub struct Ui<M> {
    fonts: Fonts,
    tree: Tree<M>,
    interaction: Interaction,
    memory: Memory,
    tooltip: TooltipState,
    tooltip_view: TooltipView<M>,
    /// The last frame has a tooltip.
    tooltip_shown: bool,
    values: Values,
    /// Elements to scroll into view at the next frame.
    reveals: Vec<Reveal>,
    latch: Option<WheelLatch>,
    swiping: Option<Swiping<M>>,
    /// When the momentum of a swipe that is over was last felt.
    coasting: Option<Time>,
    bar_drag: Option<BarDrag>,
    /// The element whose scrollbar is under the pointer.
    bar_hover: Option<ElementId>,
    popups: Popups,
    carrying: Option<Carrying<M>>,
    landing: Option<Landing>,
    lift: Lift,
    reduced_motion: bool,
    platform: Platform,
    /// The last frame will soon be out of date on its own.
    moving: bool,
    /// When the last frame will be out of date, even if nothing moves.
    scheduled: Wake,
    viewport: Viewport,
    now: Time,
    stats: Stats,
}

impl<M: Clone + 'static> Ui<M> {
    pub fn new(fonts: Fonts) -> Self {
        Self {
            fonts,
            tree: Tree::default(),
            interaction: Interaction::default(),
            memory: Memory::default(),
            tooltip: TooltipState::default(),
            tooltip_view: Box::new(tooltip::default_view),
            tooltip_shown: false,
            values: Values::default(),
            reveals: Vec::new(),
            latch: None,
            swiping: None,
            coasting: None,
            bar_drag: None,
            bar_hover: None,
            popups: Popups::default(),
            carrying: None,
            landing: None,
            lift: Lift::default(),
            reduced_motion: false,
            platform: Platform::CURRENT,
            moving: false,
            scheduled: Wake::Idle,
            viewport: Viewport::new(0.0, 0.0, 1.0),
            now: Time::ZERO,
            stats: Stats::default(),
        }
    }

    /// For people who asked their system for less motion: everything is at its place at once, and
    /// only opacity still changes, for a short time.
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    /// Follows the keyboard conventions of a system: by default, the one the program runs on.
    pub fn set_platform(&mut self, platform: Platform) {
        self.platform = platform;
    }

    /// Reacts to an input.
    pub fn handle(&mut self, input: Input, now: Time) -> Response<M> {
        self.now = now;
        self.respond(|ui, out| ui.dispatch(input, now, out))
    }

    fn dispatch(&mut self, input: Input, now: Time, out: &mut Outcome<M>) {
        match input {
            Input::PointerMoved(position) => self.pointer_moved(position, out),
            Input::PointerPressed(button) => self.pointer_pressed(button, now, out),
            Input::PointerReleased(button) => self.pointer_released(button, out),
            Input::PointerLeft => self.pointer_left(out),
            Input::Wheel(delta) => self.wheel(delta, out),
            Input::FingersResting(resting) => self.fingers_resting(resting, out),
            Input::Pinch(growth) => self.pinch(growth, out),
            Input::ModifiersChanged(modifiers) => self.interaction.modifiers = modifiers,
            Input::KeyDown(input) => self.key_down(input, out),
            Input::KeyUp(input) => self.key_up(input, out),
            Input::ImePreedit { text, cursor } => {
                if !self.compose(text.clone(), cursor, out) {
                    self.ime(SurfaceEvent::ImePreedit { text, cursor }, out);
                }
            }
            Input::ImeCommit(text) => {
                if !self.commit(&text, out) {
                    self.ime(SurfaceEvent::ImeCommit(text), out);
                }
            }
            Input::Paste(text) => self.paste(&text, out),
            Input::WindowFocused(focused) => self.window_focused(focused, out),
            Input::FilesDropped(paths) => self.files_dropped(paths, out),
        }
    }

    fn respond(&mut self, act: impl FnOnce(&mut Self, &mut Outcome<M>)) -> Response<M> {
        let mut out = Outcome::default();
        act(self, &mut out);
        self.follow_up(&mut out);
        Response {
            messages: out.messages,
            passthrough: out.passthrough,
            clipboard: out.clipboard,
            cursor: self.cursor(),
            wake: self.wake(out.redraw),
            consumed: out.consumed,
        }
    }

    /// Brings what depends on the hover and on the focus up to date.
    fn follow_up(&mut self, out: &mut Outcome<M>) {
        self.sync_surface_hover(out);
        self.sync_surface_focus(out);
        self.sync_tooltip(out);
        self.sync_lingering(out);
    }

    fn window_focused(&mut self, focused: bool, out: &mut Outcome<M>) {
        self.interaction.window_focused = focused;
        // Its caret and its selection show only in the window in use.
        out.redraw |= self.focused_field().is_some();
        if !focused {
            self.cancel_press(None, out);
            self.dismiss_tooltip(out);
            self.close_all(out);
            self.interaction.buttons = Buttons::default();
            self.bar_drag = None;
            self.interaction.captured = None;
        }
    }

    /// Gives the focus to the element with this key, now or in the next view that has one.
    pub fn request_focus(&mut self, key: impl Into<ElementKey>) {
        self.interaction.focus.requested = Some(key.into());
    }

    /// Gives the focus at once to an element of the last view, unless a dialog is open above it.
    /// Unlike a request, it leaves nothing behind that could take the focus from a newcomer.
    pub fn focus(&mut self, key: impl Into<ElementKey>) -> Response<M> {
        let key = key.into();
        self.respond(|ui, out| {
            let scope = ui.trap();
            let id = ui.find_key(&key).filter(|id| ui.in_scope(*id, scope));
            if id.is_some() {
                ui.set_focus(id, out);
            }
        })
    }

    /// Takes the keyboard, in sight of the user, to a part of the last view: where Tab stops first
    /// inside the element with this key. Nothing happens when a dialog is open above it.
    pub fn enter(&mut self, key: impl Into<ElementKey>) -> Response<M> {
        let key = key.into();
        self.respond(|ui, out| {
            if let Some(id) = ui.first_stop_in(&key) {
                ui.show_focus(out);
                ui.set_focus(Some(id), out);
                ui.reveals.push(Reveal::Id(id));
                out.redraw |= !ui.scrollers_around(id).is_empty();
                out.consumed = true;
            }
        })
    }

    /// Whether the focus is in a part of the view: the element with this key.
    pub fn holds_focus(&self, key: impl Into<ElementKey>) -> bool {
        let key = key.into();
        self.interaction.focus.current.is_some_and(|id| {
            let mut around = self.tree.path_of(id);
            around.any(|node| node.key.as_ref() == Some(&key))
        })
    }

    /// Moves the focus as Tab does. Works even when a page keeps the Tab key for itself.
    pub fn move_focus(&mut self, step: FocusMove) -> Response<M> {
        self.respond(|ui, out| ui.step_focus(step, out))
    }

    /// Takes the focus away from whatever has it.
    pub fn clear_focus(&mut self) -> Response<M> {
        self.respond(|ui, out| ui.set_focus(None, out))
    }

    /// Whether an element or a page has the keyboard focus. When nothing has it, the shell may
    /// give it to something useful.
    pub fn has_focus(&self) -> bool {
        self.interaction.focus.current.is_some()
    }

    /// The page that has the keyboard focus.
    pub fn focused_surface(&self) -> Option<u64> {
        self.interaction.surface_focused
    }

    /// The page under the pointer: the one that chooses the cursor.
    pub fn hovered_surface(&self) -> Option<u64> {
        self.interaction.surface_hovered
    }

    /// The work done by the last frame.
    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// Keys given to several children of the same parent in the last view. Their state would jump
    /// from one to the other.
    pub fn duplicate_keys(&self) -> &[String] {
        &self.tree.duplicate_keys
    }

    pub(crate) fn tree(&self) -> &Tree<M> {
        &self.tree
    }

    pub(crate) fn focused_id(&self) -> Option<ElementId> {
        self.interaction.focus.current
    }

    pub(crate) fn is_hovered(&self, id: ElementId) -> bool {
        self.interaction.hovered.contains(&id)
    }

    pub(crate) fn pointer(&self) -> Option<Point> {
        self.interaction.pointer
    }

    /// Whether the pointer would touch the element, and not something in front of it.
    pub(crate) fn reaches(&self, id: ElementId, point: Point) -> bool {
        let target = hover::hit(&self.tree, point);
        target.is_some_and(|target| self.tree.is_within(self.tree.nodes[target].id, id))
    }

    /// What the pointer would touch, for error messages.
    pub(crate) fn name_at(&self, point: Point) -> String {
        hover::hit(&self.tree, point).map_or_else(
            || "nothing that reacts".to_owned(),
            |target| format!("{:?}", self.tree.nodes[target].content),
        )
    }
}

impl<M> fmt::Debug for Ui<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ui")
            .field("elements", &self.tree.nodes.len())
            .field("interaction", &self.interaction)
            .field("memory", &self.memory)
            .finish_non_exhaustive()
    }
}
