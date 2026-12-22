//! The state machine.
//!
//! An event goes to the features concerned, which change the state and ask for effects. Then the
//! core compares the state with what the outside world was last told, and asks for the difference:
//! pages to open, resize or close, windows, settings of the engine, documents to save. A feature
//! that opens a tab only has to say so in the state.

mod boot;
mod context;
mod dispatch;
mod persist;
mod reconcile;

pub use boot::{Boot, Documents};
pub(crate) use context::Context;
pub(crate) use reconcile::storage_kind;

use crate::effect::Effect;
use crate::event::Event;
use crate::ports::engine::EngineRequest;
use crate::ports::vocabulary::Vocabulary;
use crate::state::State;
use reconcile::{Heard, Mirror};
use solstice_domain::ids::WindowId;
use solstice_domain::time::Timestamp;

pub struct Core {
    state: State,
    mirror: Mirror,
    words: Box<dyn Vocabulary>,
}

impl std::fmt::Debug for Core {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Core")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl Core {
    /// Starts from what was saved. The effects open the windows of the last session.
    pub fn new(boot: Boot, words: Box<dyn Vocabulary>, now: Timestamp) -> (Self, Vec<Effect>) {
        let mut core = Self {
            state: boot::state(&boot, &*words),
            mirror: Mirror::default(),
            words,
        };
        let effects = core.step(None, now, |ctx| dispatch::started(ctx, boot));
        (core, effects)
    }

    pub const fn state(&self) -> &State {
        &self.state
    }

    /// Puts the state in a situation that would take many events to reach, for tests of what is
    /// built on the core.
    #[doc(hidden)]
    pub fn arrange(&mut self, now: Timestamp, change: impl FnOnce(&mut State)) -> Vec<Effect> {
        self.step(None, now, |ctx| change(ctx.state))
    }

    /// Takes one event into account and says what to do about it, in order.
    pub fn handle(&mut self, event: Event, now: Timestamp) -> Vec<Effect> {
        if let Event::Engine(fact) = &event {
            match self.mirror.hear(fact, &self.state) {
                Heard::News => {}
                Heard::Previous => {
                    return self.step(None, now, |ctx| dispatch::previous_page_closed(ctx, fact));
                }
                Heard::Answered(answer) => return vec![Effect::Engine(answer)],
            }
        }
        let window = match &event {
            Event::Command(window, _) | Event::Window(window, _) => Some(*window),
            _ => None,
        };
        self.step(window, now, |ctx| dispatch::event(ctx, event))
    }

    fn step(
        &mut self,
        window: Option<WindowId>,
        now: Timestamp,
        change: impl FnOnce(&mut Context<'_>),
    ) -> Vec<Effect> {
        let mut effects = Vec::new();
        let window = window
            .or_else(|| self.state.front_window())
            .unwrap_or(WindowId(0));
        change(&mut Context {
            state: &mut self.state,
            words: &*self.words,
            now,
            window,
            effects: &mut effects,
        });
        // What the state implies goes first: an order may be about a page opened by the same event.
        let mut all = self.mirror.catch_up(&mut self.state, now);
        all.append(&mut effects);
        all.extend(persist::changes(&mut self.state));
        all.sort_by_key(|effect| match effect {
            Effect::Quit => 2,
            // An order may also be about a page that closes, such as to keep the file it brought.
            Effect::ForgetPrevious(_) | Effect::Engine(EngineRequest::Close { .. }) => 1,
            _ => 0,
        });
        all
    }
}
