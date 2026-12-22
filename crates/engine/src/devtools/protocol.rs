//! The part of the `DevTools` protocol we speak, as plain data.

use super::worlds::{Announcement, Session};
use serde::Deserialize;
use serde_json::{Value, json};
use std::borrow::Cow;

/// A command, ready to be sent.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Command {
    pub(crate) method: &'static str,
    pub(crate) params: Value,
}

impl Command {
    pub(crate) fn new(method: &'static str, params: Value) -> Self {
        Self { method, params }
    }

    pub(crate) fn encode(&self, id: i32, session: &Session) -> Vec<u8> {
        let mut message = json!({ "id": id, "method": self.method, "params": self.params });
        if let Session::Frame(session) = session {
            message["sessionId"] = json!(session);
        }
        message.to_string().into_bytes()
    }
}

/// A message from Chromium. Most are of no interest, so only the envelope is read at first.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope<'a> {
    id: Option<i32>,
    #[serde(borrow)]
    method: Option<Cow<'a, str>>,
    #[serde(borrow)]
    session_id: Option<Cow<'a, str>>,
}

#[derive(Debug, Deserialize)]
struct Parameters<T> {
    params: T,
}

#[derive(Debug, Deserialize)]
struct Outcome {
    result: Option<Value>,
    error: Option<Value>,
}

#[derive(Debug)]
pub(crate) enum Incoming {
    Reply {
        id: i32,
        /// The error is only good for the log.
        outcome: Result<Value, String>,
    },
    Event {
        session: Session,
        event: Event,
    },
}

#[derive(Debug)]
pub(crate) enum Event {
    DocumentCreated(Announcement),
    DocumentDestroyed(i64),
    DocumentsCleared,
    Message {
        document: i64,
        binding: String,
        payload: String,
    },
    /// A form field wants files.
    FileChooser(Chooser),
    /// The page wrote to its console. Chromium keeps the objects alive for us until told not to.
    ConsoleUsed,
    FrameAttached {
        session: String,
    },
    FrameDetached {
        session: String,
    },
}

#[derive(Debug, Deserialize)]
struct Created {
    context: Announcement,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Destroyed {
    execution_context_id: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Called {
    name: String,
    payload: String,
    execution_context_id: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attached {
    session_id: String,
    target_info: TargetInfo,
}

#[derive(Debug, Deserialize)]
struct TargetInfo {
    r#type: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detached {
    session_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Chooser {
    pub(crate) mode: String,
    /// Absent when a script asks without a form.
    #[serde(default)]
    pub(crate) backend_node_id: i64,
}

/// Reads a message; `None` for the ones that do not concern us.
pub(crate) fn read(message: &[u8]) -> Option<Incoming> {
    let envelope: Envelope<'_> = serde_json::from_slice(message).ok()?;
    if let Some(id) = envelope.id {
        let outcome: Outcome = serde_json::from_slice(message).ok()?;
        let outcome = match (outcome.result, outcome.error) {
            (Some(result), None) => Ok(result),
            (_, Some(error)) => Err(error.to_string()),
            (None, None) => Err("no result".to_owned()),
        };
        return Some(Incoming::Reply { id, outcome });
    }
    let session = envelope.session_id.map_or(Session::Page, |session| {
        Session::Frame(session.into_owned())
    });
    let event = match envelope.method.as_deref()? {
        "Runtime.executionContextCreated" => {
            Event::DocumentCreated(params::<Created>(message)?.context)
        }
        "Runtime.executionContextDestroyed" => {
            Event::DocumentDestroyed(params::<Destroyed>(message)?.execution_context_id)
        }
        "Runtime.executionContextsCleared" => Event::DocumentsCleared,
        "Runtime.bindingCalled" => {
            let called: Called = params(message)?;
            Event::Message {
                document: called.execution_context_id,
                binding: called.name,
                payload: called.payload,
            }
        }
        "Page.fileChooserOpened" => Event::FileChooser(params(message)?),
        "Runtime.consoleAPICalled" => Event::ConsoleUsed,
        "Target.attachedToTarget" => {
            let attached: Attached = params(message)?;
            // Our own developer tools attach to the page itself.
            if attached.target_info.r#type != "iframe" {
                return None;
            }
            Event::FrameAttached {
                session: attached.session_id,
            }
        }
        "Target.detachedFromTarget" => Event::FrameDetached {
            session: params::<Detached>(message)?.session_id,
        },
        _ => return None,
    };
    Some(Incoming::Event { session, event })
}

fn params<'de, T: Deserialize<'de>>(message: &'de [u8]) -> Option<T> {
    serde_json::from_slice::<Parameters<T>>(message)
        .ok()
        .map(|message| message.params)
}

/// Runs `expression` in one document of our world, and nowhere else.
pub(crate) fn evaluate(document: &str, expression: &str, as_user: bool) -> Command {
    Command::new(
        "Runtime.evaluate",
        json!({
            "expression": expression,
            "uniqueContextId": document,
            "returnByValue": true,
            "silent": true,
            "userGesture": as_user,
        }),
    )
}

pub(crate) fn inject(script: &str, world: Option<&str>) -> Command {
    let mut params = json!({ "source": script, "runImmediately": true });
    if let Some(world) = world {
        params["worldName"] = json!(world);
    }
    Command::new("Page.addScriptToEvaluateOnNewDocument", params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_command_for_a_frame_names_its_session() {
        let command = Command::new("Page.enable", json!({}));
        let decode = |bytes: Vec<u8>| serde_json::from_slice::<Value>(&bytes).unwrap();
        assert_eq!(
            decode(command.encode(7, &Session::Frame("S".into()))),
            json!({ "id": 7, "method": "Page.enable", "params": {}, "sessionId": "S" })
        );
        assert_eq!(
            decode(command.encode(7, &Session::Page)).get("sessionId"),
            None
        );
    }

    #[test]
    fn a_reply_carries_a_result_or_an_error() {
        let Some(Incoming::Reply {
            id: 4,
            outcome: Ok(value),
        }) = read(br#"{"id":4,"result":{"data":"x"}}"#)
        else {
            panic!("the reply was not understood");
        };
        assert_eq!(value["data"], "x");
        let failed = read(br#"{"id":5,"error":{"code":-32000,"message":"no"}}"#);
        assert!(matches!(
            failed,
            Some(Incoming::Reply {
                id: 5,
                outcome: Err(_)
            })
        ));
    }

    #[test]
    fn a_message_of_a_frame_keeps_its_session() {
        let message = json!({
            "method": "Runtime.bindingCalled",
            "params": { "name": "b", "payload": "{}", "executionContextId": 9 },
            "sessionId": "S",
        });
        let Some(Incoming::Event {
            session,
            event: Event::Message { document, .. },
        }) = read(message.to_string().as_bytes())
        else {
            panic!("the message was not understood");
        };
        assert_eq!((session, document), (Session::Frame("S".into()), 9));
    }

    #[test]
    fn events_we_do_not_use_are_ignored() {
        assert!(read(br#"{"method":"Page.frameResized","params":{}}"#).is_none());
        assert!(read(b"not json").is_none());
    }

    proptest! {
        #[test]
        fn no_message_makes_the_reader_panic(message in proptest::collection::vec(any::<u8>(), 0..200)) {
            let _ = read(&message);
        }
    }
}
