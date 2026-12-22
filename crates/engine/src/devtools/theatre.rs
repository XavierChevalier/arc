//! The main video of a page alone on the whole of it, for the mini player.
//!
//! The agent makes the video fill its document. When that document is a frame, the frame has to
//! fill the one around it, and so on up to the page. Frames may live in other processes, which
//! cannot reach one another: the steps from one to the next are made here.

use super::protocol::{Command, evaluate};
use super::scripts;
use super::worlds::{Document, Session};
use crate::locks::lock;
use crate::page::Page;
use serde_json::{Value, json};
use std::sync::Arc;

/// Objects of pages we hold on to for the time of a call.
const GROUP: &str = "theatre";

#[derive(Debug, Default)]
pub(super) struct Theatre {
    isolated: bool,
    /// Document whose video fills the page.
    document: Option<String>,
    /// Grows with each change, to recognise steps that come too late.
    version: u32,
}

impl Theatre {
    /// Whether another document is to be shown than the one that is.
    fn change(&mut self, playing: Option<&str>) -> Option<u32> {
        let wanted = playing.filter(|_| self.isolated);
        if self.document.as_deref() == wanted {
            return None;
        }
        self.document = wanted.map(str::to_owned);
        self.version += 1;
        Some(self.version)
    }
}

impl Page {
    pub(crate) fn isolate_video(self: &Arc<Self>, isolated: bool) {
        lock(&self.tools.state).theatre.isolated = isolated;
        self.arrange_theatre();
    }

    /// Follows the main video, which may be in another document than a moment ago.
    pub(super) fn arrange_theatre(self: &Arc<Self>) {
        let (version, documents, chosen) = {
            let state = &mut *lock(&self.tools.state);
            let playing = state.playback.video_document();
            let Some(version) = state.theatre.change(playing) else {
                return;
            };
            let documents: Vec<Document> = state.worlds.all().cloned().collect();
            let wanted = state.theatre.document.as_ref();
            let chosen = documents
                .iter()
                .find(|document| Some(&document.unique_id) == wanted)
                .cloned();
            (version, documents, chosen)
        };
        for document in &documents {
            self.run(document, &scripts::ask("release", &[]));
        }
        if let Some(document) = chosen {
            let isolate = evaluate(&document.unique_id, &scripts::ask("isolate", &[]), false);
            self.ask(&document.session.clone(), &isolate, move |page, reply| {
                page.go_up(document, version, reply);
            });
        }
    }

    /// `document` is filled, and `reply` tells whether it is the whole page. If it is a frame,
    /// looks for the element that holds it.
    fn go_up(self: &Arc<Self>, document: Document, version: u32, reply: Result<Value, String>) {
        let is_frame = reply.is_ok_and(|reply| reply["result"]["value"] == Value::Bool(false));
        if !is_frame || !self.is_current(version) {
            return;
        }
        let sessions = {
            let state = lock(&self.tools.state);
            let mut sessions: Vec<Session> = vec![document.session.clone()];
            sessions.extend(
                state
                    .sessions()
                    .filter(|it| **it != document.session)
                    .cloned(),
            );
            sessions
        };
        self.find_holder(document, sessions, version);
    }

    /// Only the process of the document around knows which element holds a frame.
    fn find_holder(self: &Arc<Self>, frame: Document, mut sessions: Vec<Session>, version: u32) {
        if sessions.is_empty() {
            return;
        }
        let session = sessions.remove(0);
        let command = Command::new("DOM.getFrameOwner", json!({ "frameId": frame.frame }));
        self.ask(&session.clone(), &command, move |page, reply| {
            let holder = reply.ok().and_then(|reply| reply["backendNodeId"].as_i64());
            let Some(holder) = holder else {
                page.find_holder(frame, sessions, version);
                return;
            };
            let candidates = {
                let state = lock(&page.tools.state);
                let neighbours = state.worlds.all();
                let around = |it: &&Document| it.session == session && it.frame != frame.frame;
                neighbours.filter(around).cloned().collect()
            };
            page.enlarge(holder, candidates, version);
        });
    }

    /// Fills the document `holder` is part of with it: the one of `candidates` that knows it.
    fn enlarge(self: &Arc<Self>, holder: i64, mut candidates: Vec<Document>, version: u32) {
        if candidates.is_empty() || !self.is_current(version) {
            return;
        }
        let document = candidates.remove(0);
        let resolve = Command::new(
            "DOM.resolveNode",
            json!({
                "backendNodeId": holder,
                "executionContextId": document.id,
                "objectGroup": GROUP,
            }),
        );
        self.ask(&document.session.clone(), &resolve, move |page, reply| {
            let object = reply
                .ok()
                .and_then(|reply| Some(reply["object"]["objectId"].as_str()?.to_owned()));
            let Some(object) = object else {
                page.enlarge(holder, candidates, version);
                return;
            };
            let session = document.session.clone();
            page.ask(&session, &call(&object), move |page, reply| {
                let is_elsewhere = reply
                    .as_ref()
                    .is_ok_and(|reply| !reply["result"]["value"].is_boolean());
                if is_elsewhere {
                    page.enlarge(holder, candidates, version);
                } else {
                    page.go_up(document, version, reply);
                }
            });
            let release = json!({ "objectGroup": GROUP });
            page.tell(
                &session,
                &Command::new("Runtime.releaseObjectGroup", release),
            );
        });
    }

    fn is_current(&self, version: u32) -> bool {
        lock(&self.tools.state).theatre.version == version
    }
}

fn call(object: &str) -> Command {
    let enlarge = "function() {
        return this.ownerDocument === document ? globalThis.agent?.enlarge(this) : null }";
    Command::new(
        "Runtime.callFunctionOn",
        json!({
            "objectId": object,
            "functionDeclaration": enlarge,
            "returnByValue": true,
            "silent": true,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theatre_follows_what_plays_only_while_it_is_open() {
        let mut theatre = Theatre::default();
        assert_eq!(theatre.change(Some("a")), None);
        theatre.isolated = true;
        assert_eq!(theatre.change(Some("a")), Some(1));
        assert_eq!(theatre.change(Some("a")), None, "already there");
        assert_eq!(theatre.change(Some("b")), Some(2));
        theatre.isolated = false;
        assert_eq!(theatre.change(Some("b")), Some(3));
        assert_eq!(theatre.change(None), None);
    }
}
