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
mod storage;

pub use boot::{Boot, Documents};
pub(crate) use context::Context;
pub(crate) use reconcile::storage_kind;

use crate::effect::Effect;
use crate::event::Event;
use crate::ports::engine::EngineEvent;
use crate::ports::vocabulary::Vocabulary;
use crate::state::State;
use reconcile::Mirror;
use solstice_domain::ids::WindowId;
use solstice_domain::time::Timestamp;
use storage::StorageWatch;

pub struct Core {
    state: State,
    storage: StorageWatch,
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
            storage: StorageWatch::default(),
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
        let window = match &event {
            Event::Command(window, _) | Event::Window(window, _) => Some(*window),
            _ => None,
        };
        if let Event::Engine(EngineEvent::Closed { tab }) = &event
            && self.mirror.closed(*tab)
            && self.state.pages.contains_key(tab)
        {
            // Another page was waiting for this one to leave. For the features, nothing closed.
            return self.step(None, now, |_| {});
        }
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
        self.storage.follow_profiles(&mut self.state, now);
        // What the state implies goes first: an order may be about a page opened by the same event.
        let mut all = self.mirror.catch_up(&mut self.state, now);
        all.append(&mut effects);
        all.extend(persist::changes(&mut self.state));
        all.sort_by_key(|effect| matches!(effect, Effect::Quit));
        all
    }
}
