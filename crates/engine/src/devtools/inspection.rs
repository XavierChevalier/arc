//! The developer tools of a page, shown in a page of their own.
//!
//! CEF only knows how to open them in a window of the system. Their front end is made of ordinary
//! web files, however: we show it like any page, and carry its messages to the inspected page over
//! a session apart from ours, so that neither disturbs the other.

mod line;

use super::pointing::Wanted;
use super::protocol::Command;
use super::worlds::{Document, Session};
use crate::locks::lock;
use crate::page::Page;
use line::Line;
use serde_json::json;
use std::sync::{Arc, Weak};

pub(crate) const FRONT_END: &str = "devtools://devtools/bundled/devtools_app.html";
pub(crate) const FRONT_END_ORIGIN: &str = "devtools://devtools";
/// First word of the front end each time it starts.
const READY: &str = "ready";

/// What the inspected page knows about its developer tools.
#[derive(Default)]
pub(super) struct Inspection {
    tools: Weak<Page>,
    line: Line,
    /// What they have yet to show. They may not be there yet.
    pub(super) wanted: Option<Wanted>,
}

/// What the page of the developer tools knows.
#[derive(Default)]
pub(super) struct Tools {
    subject: Weak<Page>,
    front_end: Option<Document>,
}

impl Page {
    /// Makes this page the developer tools of `subject`.
    pub(crate) fn inspect(self: &Arc<Self>, subject: &Arc<Self>) {
        lock(&self.tools.state).tools.subject = Arc::downgrade(subject);
        let mut state = lock(&subject.tools.state);
        state.inspection.tools = Arc::downgrade(self);
        state.inspection.line = Line::default();
    }

    /// The developer tools of this page, if they are open.
    pub(crate) fn inspector(&self) -> Option<Arc<Self>> {
        lock(&self.tools.state).inspection.tools.upgrade()
    }

    pub(crate) fn subject(&self) -> Option<Arc<Self>> {
        lock(&self.tools.state).tools.subject.upgrade()
    }

    /// The developer tools closed: Chromium stops working for them.
    pub(crate) fn stop_inspecting(self: &Arc<Self>) {
        if let Some(subject) = self.subject() {
            subject.hang_up();
            lock(&subject.tools.state).inspection = Inspection::default();
        }
    }

    /// The front end speaks. It is the only thing the page of the developer tools ever shows.
    pub(super) fn from_front_end(self: &Arc<Self>, speaker: Document, message: String) {
        let Some(subject) = self.subject() else {
            return;
        };
        if message == READY {
            // It starts from nothing, even when it was only reloaded.
            lock(&self.tools.state).tools.front_end = Some(speaker);
            subject.hang_up();
            subject.pick_up();
            return;
        }
        let known = lock(&self.tools.state).tools.front_end.as_ref() == Some(&speaker);
        if known {
            subject.pass_on(message);
        }
    }

    fn pick_up(self: &Arc<Self>) {
        let which = Command::new("Target.getTargetInfo", json!({}));
        self.ask(&Session::Page, &which, |page, reply| {
            let target = reply.map(|reply| reply["targetInfo"]["targetId"].clone());
            let Ok(target) = target else { return };
            let parameters = json!({ "targetId": target, "flatten": true });
            let attach = Command::new("Target.attachToTarget", parameters);
            page.ask(&Session::Page, &attach, |page, reply| {
                let session = reply.map(|reply| reply["sessionId"].as_str().map(str::to_owned));
                match session {
                    Ok(Some(session)) => page.connected(session),
                    Ok(None) => {}
                    Err(error) => tracing::warn!(error, "the page cannot be inspected"),
                }
            });
        });
    }

    fn connected(&self, session: String) {
        let early = {
            let inspection = &mut lock(&self.tools.state).inspection;
            if inspection.tools.strong_count() == 0 {
                return;
            }
            inspection.line.main = Some(session);
            std::mem::take(&mut inspection.line.early)
        };
        for message in early {
            self.pass_on(message);
        }
    }

    fn hang_up(self: &Arc<Self>) {
        let line = std::mem::take(&mut lock(&self.tools.state).inspection.line);
        if let Some(session) = line.main {
            let detach = json!({ "sessionId": session });
            self.tell(
                &Session::Page,
                &Command::new("Target.detachFromTarget", detach),
            );
        }
    }

    fn pass_on(&self, message: String) {
        let message = lock(&self.tools.state).inspection.line.outgoing(message);
        if let Some(message) = message {
            self.transmit(&message);
            self.show_wanted();
        }
    }

    /// Has the developer tools show the element that was pointed at, if they are ready to.
    pub(super) fn show_wanted(&self) {
        let (tools, message) = {
            let inspection = &mut lock(&self.tools.state).inspection;
            let wanted = inspection.wanted.as_ref();
            let Some(message) = wanted.and_then(|element| inspection.line.show(element)) else {
                return;
            };
            inspection.wanted = None;
            (inspection.tools.upgrade(), message)
        };
        if let Some(tools) = tools {
            tools.tell_front_end(&message);
        }
    }

    /// Hands a message of the protocol over to the front end this page shows.
    fn tell_front_end(self: &Arc<Self>, message: &str) {
        let front_end = lock(&self.tools.state).tools.front_end.clone();
        if let Some(front_end) = front_end {
            let call = format!("InspectorFrontendAPI.dispatchMessage({})", json!(message));
            self.run(&front_end, &call);
        }
    }

    /// Hands a message over to the developer tools. Tells whether it was for them.
    pub(super) fn heard_for_tools(&self, message: &[u8]) -> bool {
        let (tools, message) = {
            let inspection = &mut lock(&self.tools.state).inspection;
            let Some(message) = inspection.line.incoming(message) else {
                return false;
            };
            (inspection.tools.upgrade(), message)
        };
        if let Some(tools) = tools {
            tools.tell_front_end(&message);
        }
        true
    }
}
