//! The developer tools of a page, shown in a page of their own.
//!
//! CEF only knows how to open them in a window of the system. Their front end is made of ordinary
//! web files, however: we show it like any page, and carry its messages to the inspected page over
//! a session apart from ours, so that neither disturbs the other.

use super::protocol::{Command, evaluate};
use super::worlds::{Document, Session};
use crate::locks::lock;
use crate::page::Page;
use serde::Deserialize;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::{Arc, Weak};

pub(crate) const FRONT_END: &str = "devtools://devtools/bundled/devtools_app.html";
pub(crate) const FRONT_END_ORIGIN: &str = "devtools://devtools";
/// First word of the front end each time it starts.
const READY: &str = "ready";

/// What the inspected page knows about its developer tools.
pub(super) struct Inspection {
    tools: Weak<Page>,
    line: Line,
}

/// What the page of the developer tools knows.
#[derive(Default)]
pub(super) struct Tools {
    subject: Weak<Page>,
    front_end: Option<Document>,
}

/// The sessions that belong to the developer tools.
#[derive(Debug, Default)]
struct Line {
    /// Their session with the page itself. The front end does not know that it has a name.
    main: Option<String>,
    /// Those they opened with its frames and workers.
    others: HashSet<String>,
    /// Messages sent before the session was open.
    early: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope<'a> {
    #[serde(borrow)]
    session_id: Option<Cow<'a, str>>,
    #[serde(borrow)]
    method: Option<Cow<'a, str>>,
}

#[derive(Deserialize)]
struct Target {
    params: Attached,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attached {
    session_id: String,
}

impl Line {
    /// A message of the front end, addressed to its session. It cannot speak for another one.
    fn outgoing(&mut self, message: String) -> Option<Vec<u8>> {
        let Some(main) = &self.main else {
            self.early.push(message);
            return None;
        };
        let Ok(Value::Object(mut fields)) = serde_json::from_str(&message) else {
            return None;
        };
        match fields.get("sessionId") {
            None => {
                fields.insert("sessionId".to_owned(), json!(main));
            }
            Some(Value::String(session)) if self.others.contains(session) => {}
            Some(_) => return None,
        }
        Some(Value::Object(fields).to_string().into_bytes())
    }

    /// A message from Chromium as the front end expects it, if it is for the front end.
    fn incoming(&mut self, message: &[u8]) -> Option<String> {
        let main = self.main.as_deref()?;
        let envelope: Envelope<'_> = serde_json::from_slice(message).ok()?;
        let session = envelope.session_id?;
        if session != main && !self.others.contains(&*session) {
            return None;
        }
        let about = |message| serde_json::from_slice::<Target>(message).ok();
        match envelope.method.as_deref() {
            Some("Target.attachedToTarget") => {
                self.others
                    .extend(about(message).map(|target| target.params.session_id));
            }
            Some("Target.detachedFromTarget") => {
                if let Some(target) = about(message) {
                    self.others.remove(&target.params.session_id);
                }
            }
            _ => {}
        }
        if session == main {
            anonymous(message, &session)
        } else {
            text(message)
        }
    }
}

fn text(message: &[u8]) -> Option<String> {
    std::str::from_utf8(message).ok().map(str::to_owned)
}

/// The message without the name of its session, which Chromium writes last.
fn anonymous(message: &[u8], session: &str) -> Option<String> {
    let text = std::str::from_utf8(message).ok()?;
    let ending = format!(",\"sessionId\":\"{session}\"}}");
    if let Some(start) = text.trim_end().strip_suffix(&ending) {
        return Some(format!("{start}}}"));
    }
    let mut fields: serde_json::Map<String, Value> = serde_json::from_str(text).ok()?;
    fields.remove("sessionId");
    Some(Value::Object(fields).to_string())
}

impl Page {
    /// Makes this page the developer tools of `subject`.
    pub(crate) fn inspect(self: &Arc<Self>, subject: &Arc<Self>) {
        lock(&self.tools.state).tools.subject = Arc::downgrade(subject);
        let inspection = Inspection {
            tools: Arc::downgrade(self),
            line: Line::default(),
        };
        lock(&subject.tools.state).inspection = Some(inspection);
    }

    /// The developer tools of this page, if they are open.
    pub(crate) fn inspector(&self) -> Option<Arc<Self>> {
        lock(&self.tools.state).inspection.as_ref()?.tools.upgrade()
    }

    pub(crate) fn subject(&self) -> Option<Arc<Self>> {
        lock(&self.tools.state).tools.subject.upgrade()
    }

    /// The developer tools closed: Chromium stops working for them.
    pub(crate) fn stop_inspecting(self: &Arc<Self>) {
        if let Some(subject) = self.subject() {
            subject.hang_up();
            lock(&subject.tools.state).inspection = None;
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
            let mut state = lock(&self.tools.state);
            let Some(inspection) = state.inspection.as_mut() else {
                return;
            };
            inspection.line.main = Some(session);
            std::mem::take(&mut inspection.line.early)
        };
        for message in early {
            self.pass_on(message);
        }
    }

    fn hang_up(self: &Arc<Self>) {
        let main = {
            let mut state = lock(&self.tools.state);
            let line = state
                .inspection
                .as_mut()
                .map(|inspection| &mut inspection.line);
            line.and_then(|line| std::mem::take(line).main)
        };
        if let Some(session) = main {
            let detach = json!({ "sessionId": session });
            self.tell(
                &Session::Page,
                &Command::new("Target.detachFromTarget", detach),
            );
        }
    }

    fn pass_on(&self, message: String) {
        let message = {
            let mut state = lock(&self.tools.state);
            state
                .inspection
                .as_mut()
                .and_then(|inspection| inspection.line.outgoing(message))
        };
        if let Some(message) = message {
            self.transmit(&message);
        }
    }

    /// Hands a message over to the developer tools. Tells whether it was for them.
    pub(super) fn heard_for_tools(&self, message: &[u8]) -> bool {
        let (tools, message) = {
            let mut state = lock(&self.tools.state);
            let Some(inspection) = state.inspection.as_mut() else {
                return false;
            };
            let Some(message) = inspection.line.incoming(message) else {
                return false;
            };
            (inspection.tools.upgrade(), message)
        };
        if let Some(tools) = tools {
            let front_end = lock(&tools.tools.state).tools.front_end.clone();
            if let Some(front_end) = front_end {
                let call = format!("InspectorFrontendAPI.dispatchMessage({})", json!(message));
                tools.tell(
                    &Session::Page,
                    &evaluate(&front_end.unique_id, &call, false),
                );
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line() -> Line {
        Line {
            main: Some("M".into()),
            ..Line::default()
        }
    }

    fn sent(line: &mut Line, message: &str) -> Option<Value> {
        let message = line.outgoing(message.to_owned())?;
        Some(serde_json::from_slice(&message).unwrap())
    }

    #[test]
    fn the_front_end_speaks_over_its_own_session() {
        let message = sent(&mut line(), r#"{"id":1,"method":"DOM.enable"}"#).unwrap();
        assert_eq!(
            message,
            json!({ "id": 1, "method": "DOM.enable", "sessionId": "M" })
        );
    }

    #[test]
    fn the_front_end_cannot_use_a_session_it_did_not_open() {
        let mut line = line();
        let foreign = r#"{"id":1,"method":"DOM.enable","sessionId":"F"}"#;
        assert_eq!(sent(&mut line, foreign), None);
        let opened =
            br#"{"method":"Target.attachedToTarget","params":{"sessionId":"F"},"sessionId":"M"}"#;
        assert!(line.incoming(opened).is_some());
        assert!(sent(&mut line, foreign).is_some());
        let closed =
            br#"{"method":"Target.detachedFromTarget","params":{"sessionId":"F"},"sessionId":"M"}"#;
        assert!(line.incoming(closed).is_some());
        assert_eq!(sent(&mut line, foreign), None);
        assert_eq!(sent(&mut line, "nonsense"), None);
    }

    #[test]
    fn the_front_end_only_hears_its_own_sessions() {
        let mut line = line();
        assert_eq!(line.incoming(br#"{"id":1,"result":{}}"#), None);
        assert_eq!(
            line.incoming(br#"{"id":1,"result":{},"sessionId":"ours"}"#),
            None
        );
        let answer = br#"{"id":1,"result":{"a":"b"},"sessionId":"M"}"#;
        assert_eq!(
            line.incoming(answer).unwrap(),
            r#"{"id":1,"result":{"a":"b"}}"#
        );
        let elsewhere = br#"{"sessionId":"M","id":2,"result":{}}"#;
        assert_eq!(line.incoming(elsewhere).unwrap(), r#"{"id":2,"result":{}}"#);
    }

    #[test]
    fn messages_wait_until_the_session_is_open() {
        let mut line = Line::default();
        assert_eq!(sent(&mut line, r#"{"id":1}"#), None);
        assert_eq!(line.early, [r#"{"id":1}"#]);
    }
}
