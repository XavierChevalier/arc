use super::inspection::{Inspection, Tools};
use super::media::Playback;
use super::protocol::{Command, Event, Incoming, inject, read};
use super::scripts;
use super::theatre::Theatre;
use super::worlds::{Session, Worlds};
use crate::engine::printing::INTERCEPTED_PRINTING;
use crate::locks::lock;
use crate::page::{Page, Role};
use crate::tasks::on_ui_thread;
use cef::{
    Browser, CefString, DevToolsMessageObserver, ImplBrowserHost, ImplDevToolsMessageObserver,
    Registration, WrapDevToolsMessageObserver, rc::Rc, wrap_dev_tools_message_observer,
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::os::raw::c_int;
use std::sync::{Arc, Mutex};

type Continuation = Box<dyn FnOnce(&Arc<Page>, Result<Value, String>) + Send>;

/// The conversation with one page and with its frames that live in other processes.
pub(crate) struct DevTools {
    pub(super) state: Mutex<State>,
}

pub(super) struct State {
    /// The page is being destroyed. Chromium aborts the program when spoken to about it.
    over: bool,
    registration: Option<Registration>,
    last: i32,
    waiting: HashMap<i32, Continuation>,
    pub(super) worlds: Worlds,
    pub(super) playback: Playback,
    pub(super) theatre: Theatre,
    /// The site the page is kept on.
    pub(super) site: Option<String>,
    /// The colour scheme the page was told.
    pub(super) dark: bool,
    /// Selectors each document is exempted from, by unique identifier of the document.
    pub(super) kept: HashMap<String, Vec<String>>,
    sessions: Vec<Session>,
    installed: HashMap<(Session, Slot), Installed>,
    /// Sessions whose console holds on to objects of the page for us.
    noisy: HashSet<Session>,
    pub(super) inspection: Option<Inspection>,
    pub(super) tools: Tools,
}

/// Scripts that can be replaced while pages are open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Slot {
    Tweaks,
    PrivacySignal,
}

#[derive(Debug, Default)]
struct Installed {
    /// Grows with each replacement, to recognise late answers.
    version: u32,
    identifier: Option<String>,
}

impl State {
    pub(super) fn sessions(&self) -> impl Iterator<Item = &Session> {
        self.sessions.iter()
    }
}

impl DevTools {
    pub(crate) fn new(worlds: Worlds) -> Self {
        Self {
            state: Mutex::new(State {
                over: false,
                registration: None,
                last: 0,
                waiting: HashMap::new(),
                worlds,
                playback: Playback::default(),
                theatre: Theatre::default(),
                site: None,
                dark: false,
                kept: HashMap::new(),
                sessions: Vec::new(),
                installed: HashMap::new(),
                noisy: HashSet::new(),
                inspection: None,
                tools: Tools::default(),
            }),
        }
    }

    /// Ends the conversation for good.
    pub(crate) fn disconnect(&self) {
        let (registration, waiting) = {
            let mut state = lock(&self.state);
            state.over = true;
            state.sessions.clear();
            (
                state.registration.take(),
                std::mem::take(&mut state.waiting),
            )
        };
        drop((registration, waiting));
    }
}

impl Page {
    /// Starts the conversation. Called before the first navigation, so that our scripts are in
    /// place when the first document is created.
    pub(crate) fn connect_tools(self: &Arc<Self>) {
        let Some(host) = self.host() else { return };
        let mut observer = Observer::new(Arc::clone(self));
        let registration = host.add_dev_tools_message_observer(Some(&mut observer));
        let dark = lock(&self.view).dark;
        {
            let mut state = lock(&self.tools.state);
            state.registration = registration;
            state.dark = dark;
        }
        match self.role {
            Role::Content => {
                self.tell_color_scheme();
                self.set_up(&Session::Page);
            }
            Role::DevTools => self.set_up_tools(),
            Role::Errand => {}
        }
    }

    /// The page of the developer tools only needs a line to the page it inspects.
    fn set_up_tools(self: &Arc<Self>) {
        self.tell_color_scheme();
        let binding = &self.shared.names.binding;
        for command in [
            Command::new("Page.enable", json!({})),
            Command::new("Runtime.enable", json!({})),
            Command::new("Runtime.addBinding", json!({ "name": binding })),
            inject(&scripts::tools(binding), None),
        ] {
            self.tell(&Session::Page, &command);
        }
        self.intercept_files(&Session::Page);
    }

    fn set_up(self: &Arc<Self>, session: &Session) {
        let names = &self.shared.names;
        lock(&self.tools.state).sessions.push(session.clone());
        let commands = [
            Command::new("Page.enable", json!({})),
            Command::new("Runtime.enable", json!({})),
            Command::new(
                "Runtime.addBinding",
                json!({ "name": names.binding, "executionContextName": names.world }),
            ),
            inject(&scripts::agent(names), Some(&names.world)),
            // Frames of other sites live in other processes. They wait for our scripts to start.
            Command::new(
                "Target.setAutoAttach",
                json!({
                    "autoAttach": true,
                    "waitForDebuggerOnStart": true,
                    "flatten": true,
                    "filter": [{ "type": "iframe" }],
                }),
            ),
        ];
        for command in commands {
            self.tell(session, &command);
        }
        if INTERCEPTED_PRINTING {
            self.tell(session, &inject(&scripts::paper(names), None));
        }
        self.intercept_files(session);
        for slot in [Slot::Tweaks, Slot::PrivacySignal] {
            self.install(session, slot);
        }
        if *session != Session::Page {
            self.tell(
                session,
                &Command::new("Runtime.runIfWaitingForDebugger", json!({})),
            );
        }
    }

    /// A page opened by another one may keep its globals when it leaves its first, empty document.
    /// Chromium then does not run our scripts again. They notice, but only once the document is
    /// complete, which would show.
    pub(crate) fn move_scripts_in(self: &Arc<Self>) {
        let documents: Vec<_> = lock(&self.tools.state).worlds.all().cloned().collect();
        for document in documents {
            self.run(&document, &scripts::ask("moveIn", &[]));
        }
        self.refresh_script(Slot::Tweaks);
    }

    /// Replaces a script everywhere in the page after it changed.
    pub(crate) fn refresh_script(self: &Arc<Self>, slot: Slot) {
        let sessions = lock(&self.tools.state).sessions.clone();
        for session in sessions {
            self.install(&session, slot);
        }
    }

    fn install(self: &Arc<Self>, session: &Session, slot: Slot) {
        let key = (session.clone(), slot);
        let (previous, version) = {
            let mut state = lock(&self.tools.state);
            let installed = state.installed.entry(key.clone()).or_default();
            installed.version += 1;
            (installed.identifier.take(), installed.version)
        };
        if let Some(identifier) = previous {
            self.tell(session, &remove(&identifier));
        }
        let command = match slot {
            Slot::Tweaks => match self.shared.tweaks() {
                Some(script) => inject(&script, Some(&self.shared.names.tweaks)),
                // Open documents still have to forget the tweaks they had.
                None if version > 1 => {
                    let nothing = scripts::no_tweaks();
                    inject(&nothing, Some(&self.shared.names.tweaks))
                }
                None => return,
            },
            Slot::PrivacySignal => {
                if !self.shared.policy().wishes.global_privacy_control {
                    return;
                }
                inject(scripts::PRIVACY_SIGNAL, None)
            }
        };
        let session = session.clone();
        self.ask(&session.clone(), &command, move |page, reply| {
            let Some(identifier) = reply
                .ok()
                .and_then(|reply| Some(reply.get("identifier")?.as_str()?.to_owned()))
            else {
                return;
            };
            let outdated = {
                let mut state = lock(&page.tools.state);
                let installed = state.installed.entry(key).or_default();
                let outdated = installed.version != version;
                if !outdated {
                    installed.identifier = Some(identifier.clone());
                }
                outdated
            };
            if outdated {
                page.tell(&session, &remove(&identifier));
            }
        });
    }

    /// Who answers for a frame, once its document is there.
    pub(crate) fn session_of(&self, frame: &str) -> Option<Session> {
        let state = lock(&self.tools.state);
        let mut documents = state
            .worlds
            .all()
            .filter(|document| document.frame == frame);
        documents
            .next_back()
            .map(|document| document.session.clone())
    }

    /// Sends a command whose answer does not matter.
    pub(crate) fn tell(self: &Arc<Self>, session: &Session, command: &Command) {
        let method = command.method;
        self.ask(session, command, move |_, reply| {
            if let Err(error) = reply {
                tracing::debug!(method, error, "a DevTools command failed");
            }
        });
    }

    pub(crate) fn ask(
        self: &Arc<Self>,
        session: &Session,
        command: &Command,
        then: impl FnOnce(&Arc<Self>, Result<Value, String>) + Send + 'static,
    ) {
        let id = {
            let mut state = lock(&self.tools.state);
            state.last = state.last.wrapping_add(1).max(1);
            let id = state.last;
            state.waiting.insert(id, Box::new(then));
            id
        };
        if !self.transmit(&command.encode(id, session)) {
            let refused = lock(&self.tools.state).waiting.remove(&id);
            if let Some(then) = refused {
                then(self, Err("not sent".to_owned()));
            }
        }
    }

    pub(super) fn transmit(&self, message: &[u8]) -> bool {
        let over = lock(&self.tools.state).over;
        let host = self.host().filter(|_| !over);
        host.is_some_and(|host| host.send_dev_tools_message(Some(message)) == 1)
    }

    fn hear(self: &Arc<Self>, message: &[u8]) {
        if lock(&self.tools.state).over || self.heard_for_tools(message) {
            return;
        }
        match read(message) {
            Some(Incoming::Reply { id, outcome }) => {
                let then = lock(&self.tools.state).waiting.remove(&id);
                if let Some(then) = then {
                    then(self, outcome);
                }
            }
            Some(Incoming::Event { session, event }) => self.heed(&session, event),
            None => {}
        }
    }

    fn heed(self: &Arc<Self>, session: &Session, event: Event) {
        match event {
            Event::DocumentCreated(announcement) => self.document_created(session, announcement),
            Event::DocumentDestroyed(id) => {
                lock(&self.tools.state).worlds.destroyed(session, id);
                self.documents_gone();
            }
            Event::DocumentsCleared => {
                lock(&self.tools.state).worlds.cleared(session);
                self.documents_gone();
            }
            Event::Message {
                document,
                binding,
                payload,
            } => {
                if binding == self.shared.names.binding {
                    self.message(session, document, payload);
                }
            }
            Event::FileChooser(chooser) => self.files_wanted(session, &chooser),
            Event::ConsoleUsed => {
                lock(&self.tools.state).noisy.insert(session.clone());
            }
            Event::FrameAttached { session } => self.set_up(&Session::Frame(session)),
            Event::FrameDetached { session } => {
                let frame = Session::Frame(session);
                {
                    let mut state = lock(&self.tools.state);
                    state.worlds.cleared(&frame);
                    state.sessions.retain(|session| *session != frame);
                    state.installed.retain(|(session, _), _| *session != frame);
                }
                self.documents_gone();
            }
        }
    }

    /// Chromium keeps everything a page logs alive as long as we listen; tell it to let go.
    pub(crate) fn release_console(self: &Arc<Self>) {
        let noisy = std::mem::take(&mut lock(&self.tools.state).noisy);
        for session in noisy {
            let command = Command::new(
                "Runtime.releaseObjectGroup",
                json!({ "objectGroup": "console" }),
            );
            self.tell(&session, &command);
        }
    }
}

fn remove(identifier: &str) -> Command {
    Command::new(
        "Page.removeScriptToEvaluateOnNewDocument",
        json!({ "identifier": identifier }),
    )
}

wrap_dev_tools_message_observer! {
    struct Observer {
        page: Arc<Page>,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_message(
            &self,
            _browser: Option<&mut Browser>,
            message: Option<&[u8]>,
        ) -> c_int {
            if let Some(message) = message {
                // Chromium is in the middle of something when it speaks: it loses orders given
                // from here, and does not expect to be made to speak again.
                let (page, message) = (Arc::clone(&self.page), message.to_vec());
                on_ui_thread(move || page.hear(&message));
            }
            // Handled: Chromium need not parse it again for the other callbacks.
            1
        }

        fn on_dev_tools_event(
            &self,
            _browser: Option<&mut Browser>,
            _method: Option<&CefString>,
            _params: Option<&[u8]>,
        ) {
        }
    }
}
