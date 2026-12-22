//! Tests a view the way a person uses it: without a window, by role and by name.
//!
//! ```
//! use solstice_ui::prelude::*;
//! use solstice_ui::testing::{Harness, button};
//!
//! let mut screen = Harness::new(0, |count: &i32| {
//!     row()
//!         .child(text(format!("Count: {count}")))
//!         .child(row().child(text("Add")).on_click(1))
//! })
//! .on_message(|count, step| *count += step);
//!
//! screen.click(button("Add"));
//! assert!(screen.exists("Count: 1"));
//! ```
//!
//! Every method that looks for one element fails the test, with a picture of the screen in words,
//! when there is none or several.

#![expect(
    clippy::panic,
    reason = "a harness reports what is wrong by failing the test"
)]

mod actions;
mod dump;
mod query;

pub use query::{Found, Query, button, key, label, role};

use crate::element::Element;
use crate::geometry::Viewport;
use crate::input::{Cursor, Platform};
use crate::scene::{Rect, Scene};
use crate::text::Fonts;
use crate::time::{Time, Wake};
use crate::ui::{Frame, Passthrough, Stats, Ui};
use std::fmt;

type View<S, M> = Box<dyn Fn(&S) -> Element<M>>;
type Update<S, M> = Box<dyn FnMut(&mut S, M)>;

/// A view, the state it shows and a person in front of it.
///
/// The clock only moves with [`advance`](Self::advance) and [`settle`](Self::settle).
pub struct Harness<S, M> {
    ui: Ui<M>,
    state: S,
    view: View<S, M>,
    update: Option<Update<S, M>>,
    viewport: Viewport,
    now: Time,
    frame: Frame<M>,
    messages: Vec<M>,
    passthrough: Vec<Passthrough>,
    clipboard: String,
}

impl<M: Clone + 'static> Harness<(), M> {
    /// A view that shows no state.
    pub fn of(view: impl Fn() -> Element<M> + 'static) -> Self {
        Self::new((), move |()| view())
    }
}

impl<S, M: Clone + 'static> Harness<S, M> {
    /// Draws the view in a window of 800 by 600.
    pub fn new(state: S, view: impl Fn(&S) -> Element<M> + 'static) -> Self {
        Self::with_fonts(Fonts::embedded(), state, view)
    }

    /// Uses the fonts of a renderer, so that it can draw the scenes.
    pub fn with_fonts(fonts: Fonts, state: S, view: impl Fn(&S) -> Element<M> + 'static) -> Self {
        let mut ui = Ui::new(fonts);
        // The same keys do the same thing wherever the tests run.
        ui.set_platform(Platform::Linux);
        let viewport = Viewport::new(800.0, 600.0, 1.0);
        let now = Time::from_millis(1000.0);
        let frame = ui.frame(view(&state), viewport, now);
        let mut harness = Self {
            ui,
            state,
            view: Box::new(view),
            update: None,
            viewport,
            now,
            frame,
            messages: Vec::new(),
            passthrough: Vec::new(),
            clipboard: String::new(),
        };
        harness.collect_frame();
        harness
    }

    /// Changes the size of the window, in logical pixels.
    #[must_use]
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.resize(width, height);
        self
    }

    /// Changes the number of physical pixels per logical pixel.
    #[must_use]
    pub fn scale(mut self, scale: f32) -> Self {
        self.viewport.scale = scale;
        self.refresh();
        self
    }

    /// Changes the state when a message arrives, as the application would. Without it, messages
    /// are only recorded.
    #[must_use]
    pub fn on_message(mut self, update: impl FnMut(&mut S, M) + 'static) -> Self {
        self.update = Some(Box::new(update));
        self
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.viewport = Viewport::new(width, height, self.viewport.scale);
        self.refresh();
    }

    pub fn state(&self) -> &S {
        &self.state
    }

    /// Changes the state behind the view, then draws.
    pub fn set(&mut self, change: impl FnOnce(&mut S)) {
        change(&mut self.state);
        self.refresh();
    }

    /// Every message sent so far, or since [`take_messages`](Self::take_messages).
    pub fn messages(&self) -> &[M] {
        &self.messages
    }

    pub fn take_messages(&mut self) -> Vec<M> {
        std::mem::take(&mut self.messages)
    }

    /// The events received by page surfaces since the last call.
    pub fn take_passthrough(&mut self) -> Vec<Passthrough> {
        std::mem::take(&mut self.passthrough)
    }

    /// The text on the clipboard.
    pub fn clipboard(&self) -> &str {
        &self.clipboard
    }

    /// Copies a text as another application would.
    pub fn set_clipboard(&mut self, text: impl Into<String>) {
        self.clipboard = text.into();
    }

    /// The drawing commands on screen.
    pub fn scene(&self) -> &Scene {
        &self.frame.scene
    }

    /// What the shell would receive with the picture on screen.
    pub fn frame(&self) -> &Frame<M> {
        &self.frame
    }

    pub fn cursor(&self) -> Cursor {
        self.frame.cursor
    }

    pub fn tooltip(&self) -> Option<&str> {
        self.ui.visible_tooltip()
    }

    /// The work done by the last frame.
    pub fn stats(&self) -> Stats {
        self.ui.stats()
    }

    /// Whether the interface is still, waiting for the user.
    pub fn is_idle(&self) -> bool {
        self.frame.wake == Wake::Idle
    }

    /// The toolkit itself, for what the harness does not cover.
    pub fn ui(&mut self) -> &mut Ui<M> {
        &mut self.ui
    }

    /// Lets time pass. Frames are drawn only when the toolkit asks for them, as in the shell.
    pub fn advance(&mut self, millis: f64) {
        const FRAME: f64 = 1000.0 / 60.0;
        let end = self.now + millis;
        while self.now < end {
            let due = match self.frame.wake {
                Wake::At(time) if time > end => break,
                Wake::At(time) if time > self.now => time,
                Wake::At(_) | Wake::Now => self.now + FRAME,
                Wake::Idle => break,
            };
            // The last frame may come early: what is on screen is always up to date.
            self.now = if due < end { due } else { end };
            if self.draw() {
                self.refresh();
            }
        }
        self.now = end;
    }

    /// Lets time pass until nothing moves any more.
    pub fn settle(&mut self) {
        const PATIENCE: f64 = 10_000.0;
        let start = self.now;
        while !self.is_idle() {
            self.advance(50.0);
            assert!(
                self.now.since(start) < PATIENCE,
                "the interface never comes to rest"
            );
        }
    }

    /// Draws until nothing more can change without time passing.
    pub fn refresh(&mut self) {
        const ROUNDS: usize = 4;
        for _ in 0..ROUNDS {
            let changed = self.draw();
            if !changed && self.frame.wake != Wake::Now {
                break;
            }
        }
    }

    /// Draws once. Returns whether that changed the state.
    fn draw(&mut self) -> bool {
        let view = (self.view)(&self.state);
        self.frame = self.ui.frame(view, self.viewport, self.now);
        self.collect_frame()
    }

    fn collect_frame(&mut self) -> bool {
        self.passthrough.append(&mut self.frame.passthrough);
        let messages = std::mem::take(&mut self.frame.messages);
        self.deliver(messages)
    }

    fn deliver(&mut self, messages: Vec<M>) -> bool {
        let any = !messages.is_empty();
        for message in messages {
            self.messages.push(message.clone());
            if let Some(update) = &mut self.update {
                update(&mut self.state, message);
            }
        }
        any
    }

    /// The only element that matches.
    pub fn find(&self, query: impl Into<Query>) -> Found {
        let query = query.into();
        let mut found = self.find_all(query.clone());
        if found.len() == 1 {
            return found.remove(0);
        }
        let problem = if found.is_empty() {
            "nothing matches".to_owned()
        } else {
            format!("{} elements match", found.len())
        };
        panic!("{problem} {query} in:\n{}", self.dump());
    }

    /// Every element that matches, in reading order.
    pub fn find_all(&self, query: impl Into<Query>) -> Vec<Found> {
        query::search(&self.ui, &query.into())
    }

    pub fn exists(&self, query: impl Into<Query>) -> bool {
        !self.find_all(query).is_empty()
    }

    /// Where the element is, in window coordinates.
    pub fn bounds(&self, query: impl Into<Query>) -> Rect {
        self.find(query).bounds
    }

    pub fn is_focused(&self, query: impl Into<Query>) -> bool {
        self.find(query).focused
    }

    /// The element that has the keyboard focus.
    pub fn focused(&self) -> Option<Found> {
        query::focused(&self.ui)
    }

    /// The screen as an assistive technology presents it. Suited to snapshots: positions are left
    /// out.
    pub fn dump(&self) -> String {
        dump::semantic(&self.ui)
    }

    /// Every element with its bounds, for debugging a layout.
    pub fn dump_layout(&self) -> String {
        dump::layout(&self.ui)
    }
}

impl<S: fmt::Debug, M> fmt::Debug for Harness<S, M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Harness")
            .field("state", &self.state)
            .field("viewport", &self.viewport)
            .field("now", &self.now)
            .finish_non_exhaustive()
    }
}
