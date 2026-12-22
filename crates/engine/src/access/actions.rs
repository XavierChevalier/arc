//! What assistive technologies do to a page, through the developer tools.

use super::{Access, GROUP, Key};
use crate::devtools::{Command, Session};
use crate::locks::lock;
use crate::page::Page;
use accesskit::{Action, ActionData, ActionRequest, NodeId, ScrollUnit};
use serde_json::{Value, json};
use std::sync::Arc;

/// As a press of the button would: it gives the focus first. A list opens, and one of its choices
/// is taken.
const CLICK: &str = "function() {
    const element = this.nodeType === 1 ? this : this.parentElement;
    if (!element) return;
    const list = element.closest('select');
    if (list && element !== list) {
        list.value = element.value;
        for (const type of ['input', 'change'])
            list.dispatchEvent(new Event(type, { bubbles: true }));
        return;
    }
    element.focus?.();
    if (list) list.showPicker();
    else if (element.click) element.click();
    else element.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
}";

/// Text is typed, so that the page hears of it as usual. Other fields have their value replaced
/// under the feet of the frameworks that watch it.
const SET_VALUE: &str = "function(value) {
    const chosen = ['range', 'color', 'date', 'datetime-local', 'month', 'week', 'time'];
    if (this.isContentEditable || !chosen.includes(this.type)) {
        this.focus();
        if (this.select) this.select();
        else getSelection().selectAllChildren(this);
        this.ownerDocument.execCommand(value ? 'insertText' : 'delete', false, value);
        return;
    }
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(this, value);
    for (const type of ['input', 'change'])
        this.dispatchEvent(new Event(type, { bubbles: true }));
}";

/// Widgets made by hand listen to the arrow keys.
const STEP: &str = "function(up) {
    if (this.localName === 'input') {
        if (up) this.stepUp(); else this.stepDown();
        for (const type of ['input', 'change'])
            this.dispatchEvent(new Event(type, { bubbles: true }));
        return;
    }
    this.focus();
    const key = up ? 'ArrowUp' : 'ArrowDown';
    for (const type of ['keydown', 'keyup'])
        this.dispatchEvent(new KeyboardEvent(type, { key, code: key, bubbles: true, cancelable: true }));
}";

const SCROLL: &str = "function(across, down) {
    const box = this.scrollingElement ?? this;
    box.scrollBy(across * box.clientWidth, down * box.clientHeight);
}";

/// Something done to a node.
#[derive(Clone, Debug, PartialEq)]
enum Deed {
    Focus,
    Show,
    Run {
        script: &'static str,
        arguments: Vec<Value>,
    },
}

impl Deed {
    fn of(request: &ActionRequest) -> Option<Self> {
        let run = |script, arguments| Self::Run { script, arguments };
        let far = match request.data {
            Some(ActionData::ScrollUnit(ScrollUnit::Item)) => 0.1,
            _ => 0.8,
        };
        Some(match (request.action, &request.data) {
            (Action::Focus, _) => Self::Focus,
            (Action::ScrollIntoView, _) => Self::Show,
            (Action::Click, _) => run(CLICK, Vec::new()),
            (Action::SetValue, Some(ActionData::Value(text))) => run(SET_VALUE, vec![json!(text)]),
            (Action::SetValue, Some(ActionData::NumericValue(number))) => {
                run(SET_VALUE, vec![json!(number.to_string())])
            }
            (Action::Increment, _) => run(STEP, vec![json!(true)]),
            (Action::Decrement, _) => run(STEP, vec![json!(false)]),
            (Action::ScrollUp, _) => run(SCROLL, vec![json!(0), json!(-far)]),
            (Action::ScrollDown, _) => run(SCROLL, vec![json!(0), json!(far)]),
            (Action::ScrollLeft, _) => run(SCROLL, vec![json!(-far), json!(0)]),
            (Action::ScrollRight, _) => run(SCROLL, vec![json!(far), json!(0)]),
            _ => return None,
        })
    }
}

impl Access {
    /// The frames to go through to reach a node, the outermost last, then the node.
    fn way_to(&self, id: NodeId) -> Option<(Vec<i64>, i64)> {
        let target = self.told.keys().find(|key| key.id() == id)?;
        let mut frames = Vec::new();
        let mut document = target.document;
        // A document inside itself would be endless.
        while let Some(Key {
            document: around,
            node,
        }) = self.owners.get(&document)
            && frames.len() < self.owners.len()
        {
            frames.push(*node);
            document = *around;
        }
        Some((frames, target.node))
    }
}

impl Page {
    /// Nodes that are gone, and what they do not know how to do, are left alone.
    pub(crate) fn act_on(self: &Arc<Self>, request: &ActionRequest) {
        let way = lock(&self.access).way_to(request.target_node);
        if let (Some((frames, node)), Some(deed)) = (way, Deed::of(request)) {
            self.reach(Session::Page, frames, move |page, session| {
                page.carry_out(session, node, deed);
            });
        }
    }

    /// Finds who to talk to about a document: a frame may live in a process of its own, where the
    /// same numbers name other nodes.
    fn reach(
        self: &Arc<Self>,
        session: Session,
        mut frames: Vec<i64>,
        then: impl FnOnce(&Arc<Self>, &Session) + Send + 'static,
    ) {
        let Some(frame) = frames.pop() else {
            then(self, &session);
            return;
        };
        let describe = Command::new("DOM.describeNode", json!({ "backendNodeId": frame }));
        self.ask(&session.clone(), &describe, move |page, reply| {
            let Ok(reply) = reply else { return };
            let inside = reply["node"]["frameId"]
                .as_str()
                .and_then(|frame| page.session_of(frame));
            page.reach(inside.unwrap_or(session), frames, then);
        });
    }

    pub(crate) fn let_go(self: &Arc<Self>, session: &Session) {
        let group = json!({ "objectGroup": GROUP });
        self.tell(session, &Command::new("Runtime.releaseObjectGroup", group));
    }

    fn carry_out(self: &Arc<Self>, session: &Session, node: i64, deed: Deed) {
        let on = json!({ "backendNodeId": node });
        match deed {
            Deed::Focus => self.tell(session, &Command::new("DOM.focus", on)),
            Deed::Show => {
                self.tell(session, &Command::new("DOM.scrollIntoViewIfNeeded", on));
            }
            Deed::Run { script, arguments } => {
                let find = json!({ "backendNodeId": node, "objectGroup": GROUP });
                let find = Command::new("DOM.resolveNode", find);
                let session = session.clone();
                self.ask(&session.clone(), &find, move |page, reply| {
                    let Ok(reply) = reply else { return };
                    let values = arguments.iter().map(|value| json!({ "value": value }));
                    let call = json!({
                        "objectId": reply["object"]["objectId"],
                        "functionDeclaration": script,
                        "arguments": values.collect::<Vec<_>>(),
                        "userGesture": true,
                        "silent": true,
                    });
                    page.tell(&session, &Command::new("Runtime.callFunctionOn", call));
                    page.let_go(&session);
                });
            }
        }
    }
}
