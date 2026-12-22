use crate::asks::{AskId, Purpose};
use crate::command::Command;
use crate::effect::{Effect, SystemRequest};
use crate::features::toasts::{self, Message, Problem};
use crate::ports::engine::EngineRequest;
use crate::ports::system::ClipboardContent;
use crate::ports::vocabulary::{Text, Vocabulary};
use crate::state::{Confirmation, Overlay, Question, State, Window, WindowKind};
use solstice_domain::ids::{IdSequence, WindowId};
use solstice_domain::time::Timestamp;
use solstice_domain::workspace::{Workspace, WorkspaceError};

/// What a feature works with while it handles one event.
pub(crate) struct Context<'a> {
    pub(crate) state: &'a mut State,
    pub(crate) words: &'a dyn Vocabulary,
    pub(crate) now: Timestamp,
    /// The window the event is about, or the one used last.
    pub(crate) window: WindowId,
    pub(super) effects: &'a mut Vec<Effect>,
}

impl Context<'_> {
    pub(crate) fn effect(&mut self, effect: Effect) {
        self.effects.push(effect);
    }

    /// For orders. What can be deduced from the state (which pages are open, visible, their size,
    /// zoom and sound, injections and network policy) is sent by the core itself.
    pub(crate) fn engine(&mut self, request: EngineRequest) {
        self.effect(Effect::Engine(request));
    }

    pub(crate) fn system(&mut self, request: SystemRequest) {
        self.effect(Effect::System(request));
    }

    pub(crate) fn copy(&mut self, text: impl Into<String>) {
        self.system(SystemRequest::Copy(ClipboardContent::Text(text.into())));
    }

    /// Announces a question to the outside world. Send the returned id with it.
    pub(crate) fn ask(&mut self, purpose: Purpose) -> AskId {
        self.state.asks.remember(purpose)
    }

    pub(crate) fn window(&self) -> Option<&Window> {
        self.state.windows.get(&self.window)
    }

    pub(crate) fn window_mut(&mut self) -> Option<&mut Window> {
        self.state.windows.get_mut(&self.window)
    }

    /// The tabs of the current window.
    pub(crate) fn workspace(&self) -> &Workspace {
        self.window().map_or(&*self.state.workspace, |window| {
            self.state.workspace_of(window)
        })
    }

    pub(crate) fn workspace_mut(&mut self) -> &mut Workspace {
        let is_private = self
            .window()
            .is_some_and(|window| window.kind == WindowKind::Private);
        match &mut self.state.private {
            Some(private) if is_private => private,
            _ => &mut self.state.workspace,
        }
    }

    /// For the operations of the workspace that create something.
    pub(crate) fn workspace_and_ids(&mut self) -> (&mut Workspace, &mut IdSequence) {
        let is_private = self
            .window()
            .is_some_and(|window| window.kind == WindowKind::Private);
        let state = &mut *self.state;
        match &mut state.private {
            Some(private) if is_private => (private, &mut state.ids),
            _ => (&mut state.workspace, &mut state.ids),
        }
    }

    pub(crate) fn text(&self, text: &Text) -> String {
        self.words.text(self.state.language(), text)
    }

    pub(crate) fn say(&mut self, message: Message) {
        toasts::show(self, message, None);
    }

    /// Tells the user why the workspace refused. Refusals that mean "it is already gone" say
    /// nothing: they come from a click on something that just left.
    pub(crate) fn explain(&mut self, error: &WorkspaceError) {
        let problem = match error {
            WorkspaceError::FavoritesFull => Problem::FavoritesFull,
            WorkspaceError::FolderTooDeep => Problem::FolderTooDeep,
            WorkspaceError::SplitFull => Problem::SplitFull,
            WorkspaceError::LastSpace => Problem::LastSpace,
            WorkspaceError::ProfileInUse(_) => Problem::ProfileInUse,
            WorkspaceError::BlankName => Problem::BlankName,
            _ => return,
        };
        self.say(Message::Problem(problem));
    }

    /// Asks before doing something that cannot be undone.
    pub(crate) fn confirm(&mut self, question: Question, command: impl Into<Command>) {
        let command = command.into();
        if let Some(window) = self.window_mut() {
            window.overlay = Some(Overlay::Confirm(Box::new(Confirmation {
                question,
                command,
            })));
        }
    }

    /// Runs another command in the same window.
    pub(crate) fn run(&mut self, command: impl Into<Command>) {
        super::dispatch::command(self, command.into());
    }
}
