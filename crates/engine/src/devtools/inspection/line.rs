//! What the developer tools and the page they inspect say to each other.

use super::super::pointing::Wanted;
use serde::Deserialize;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// The sessions that belong to the developer tools.
#[derive(Debug, Default)]
pub(super) struct Line {
    /// Their session with the page itself. The front end does not know that it has a name.
    pub(super) main: Option<String>,
    /// Those they opened with its frames and workers, and which one each is with.
    others: HashMap<String, String>,
    /// Those over which they wait for an element to show.
    attentive: HashSet<Option<String>>,
    /// Messages sent before the session was open.
    pub(super) early: Vec<String>,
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
    #[serde(default)]
    target_info: TargetInfo,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TargetInfo {
    target_id: String,
}

impl Line {
    /// A message of the front end, addressed to its session. It cannot speak for another one.
    pub(super) fn outgoing(&mut self, message: String) -> Option<Vec<u8>> {
        let Some(main) = &self.main else {
            self.early.push(message);
            return None;
        };
        let Ok(Value::Object(mut fields)) = serde_json::from_str(&message) else {
            return None;
        };
        let named = match fields.get("sessionId") {
            None => None,
            Some(Value::String(session)) if self.others.contains_key(session) => {
                Some(session.clone())
            }
            Some(_) => return None,
        };
        if named.is_none() {
            fields.insert("sessionId".to_owned(), json!(main));
        }
        match fields.get("method").and_then(Value::as_str) {
            Some("Overlay.enable") => {
                self.attentive.insert(named);
            }
            Some("Overlay.disable") => {
                self.attentive.remove(&named);
            }
            _ => {}
        }
        Some(Value::Object(fields).to_string().into_bytes())
    }

    /// A message from Chromium as the front end expects it, if it is for the front end.
    pub(super) fn incoming(&mut self, message: &[u8]) -> Option<String> {
        let main = self.main.as_deref()?;
        let envelope: Envelope<'_> = serde_json::from_slice(message).ok()?;
        let session = envelope.session_id?;
        if session != main && !self.others.contains_key(&*session) {
            return None;
        }
        let about = |message| serde_json::from_slice::<Target>(message).ok();
        match envelope.method.as_deref() {
            Some("Target.attachedToTarget") => {
                let opened = about(message).map(|target| target.params);
                let opened = opened.map(|it| (it.session_id, it.target_info.target_id));
                self.others.extend(opened);
            }
            Some("Target.detachedFromTarget") => {
                if let Some(target) = about(message) {
                    let session = target.params.session_id;
                    self.others.remove(&session);
                    self.attentive.remove(&Some(session));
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

    /// Asks the front end to show an element, if it is there to hear it. Sent before, it is lost.
    pub(super) fn show(&self, element: &Wanted) -> Option<String> {
        let session = match &element.frame {
            None => None,
            Some(frame) => {
                let mut others = self.others.iter();
                let (session, _) = others.find(|(_, target)| *target == frame)?;
                Some(session.clone())
            }
        };
        if !self.attentive.contains(&session) {
            return None;
        }
        let mut message = json!({
            "method": "Overlay.inspectNodeRequested",
            "params": { "backendNodeId": element.node },
        });
        if let Some(session) = session {
            message["sessionId"] = json!(session);
        }
        Some(message.to_string())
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

    fn element(frame: Option<&str>) -> Wanted {
        let frame = frame.map(str::to_owned);
        Wanted { frame, node: 7 }
    }

    fn shown(line: &Line, frame: Option<&str>) -> Option<Value> {
        let message = line.show(&element(frame))?;
        Some(serde_json::from_str(&message).unwrap())
    }

    #[test]
    fn an_element_is_shown_once_the_front_end_waits_for_one() {
        let mut line = line();
        assert_eq!(shown(&line, None), None);
        sent(&mut line, r#"{"id":1,"method":"Overlay.enable"}"#);
        let request = json!({
            "method": "Overlay.inspectNodeRequested",
            "params": { "backendNodeId": 7 },
        });
        assert_eq!(shown(&line, None), Some(request));
        sent(&mut line, r#"{"id":2,"method":"Overlay.disable"}"#);
        assert_eq!(shown(&line, None), None);
    }

    #[test]
    fn an_element_of_a_frame_is_shown_over_the_session_of_that_frame() {
        let mut line = line();
        let opened = br#"{"method":"Target.attachedToTarget","params":{"sessionId":"F",
            "targetInfo":{"targetId":"frame"}},"sessionId":"M"}"#;
        assert!(line.incoming(opened).is_some());
        sent(&mut line, r#"{"id":1,"method":"Overlay.enable"}"#);
        assert_eq!(shown(&line, Some("frame")), None);
        let enable = r#"{"id":2,"method":"Overlay.enable","sessionId":"F"}"#;
        sent(&mut line, enable);
        let request = shown(&line, Some("frame")).unwrap();
        assert_eq!(request["sessionId"], "F");
        let closed =
            br#"{"method":"Target.detachedFromTarget","params":{"sessionId":"F"},"sessionId":"M"}"#;
        assert!(line.incoming(closed).is_some());
        assert_eq!(shown(&line, Some("frame")), None);
    }

    #[test]
    fn messages_wait_until_the_session_is_open() {
        let mut line = Line::default();
        assert_eq!(sent(&mut line, r#"{"id":1}"#), None);
        assert_eq!(line.early, [r#"{"id":1}"#]);
    }
}
