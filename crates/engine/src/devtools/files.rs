//! Files a page asks for with a form.
//!
//! On Linux, Chromium's own chooser looks for the window of the page and crashes when there is
//! none, as is the case off screen. So it is intercepted inside the page, and the files are
//! handed over to the form field afterwards. The interception also refuses the pickers scripts
//! can open without a form, which are therefore disabled: sites then use a form.

use super::protocol::{Chooser, Command};
use super::worlds::Session;
use crate::mapping::files::accepted;
use crate::page::Page;
use crate::questions::{Question, Topic};
use crate::strings::list;
use cef::{
    CefStringList, FileDialogCallback, ImplFileDialogCallback, get_extensions_for_mime_type,
};
use serde::Deserialize;
use serde_json::{Value, json};
use solstice_application::ports::engine::{EngineEvent, FileChoice, RequestId};
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) const INTERCEPTED: bool = cfg!(target_os = "linux");

/// The form field that waits for files.
#[derive(Clone, Debug)]
pub(crate) struct Field {
    session: Session,
    node: i64,
    /// Wants a folder rather than files.
    folder: bool,
}

#[derive(Debug, Deserialize)]
struct Described {
    node: Node,
}

#[derive(Debug, Deserialize)]
struct Node {
    /// Names and values, one after the other.
    #[serde(default)]
    attributes: Vec<String>,
}

impl Node {
    fn attribute(&self, name: &str) -> Option<&str> {
        let pair = self
            .attributes
            .as_chunks::<2>()
            .0
            .iter()
            .find(|pair| pair[0] == name)?;
        Some(&pair[1])
    }
}

impl Page {
    pub(super) fn intercept_files(self: &Arc<Self>, session: &Session) {
        if INTERCEPTED {
            let command = "Page.setInterceptFileChooserDialog";
            self.tell(session, &Command::new(command, json!({ "enabled": true })));
        }
    }

    pub(super) fn files_wanted(self: &Arc<Self>, session: &Session, chooser: &Chooser) {
        let node = chooser.backend_node_id;
        let mut field = Field {
            session: session.clone(),
            node,
            folder: false,
        };
        let several = chooser.mode == "selectMultiple";
        self.ask(
            session,
            &field.command("DOM.describeNode", json!({})),
            move |page, reply| {
                // The field may be gone already.
                let described = reply
                    .ok()
                    .and_then(|reply| Described::deserialize(reply).ok());
                if let Some(described) = described {
                    field.folder = described.node.attribute("webkitdirectory").is_some();
                    page.ask_files(field, &described.node, several);
                }
            },
        );
    }

    fn ask_files(&self, field: Field, node: &Node, several: bool) {
        let choice = match (field.folder, several) {
            (true, _) => FileChoice::Folder,
            (false, true) => FileChoice::Several,
            (false, false) => FileChoice::One,
        };
        let extensions = accepted(node.attribute("accept").unwrap_or_default(), of_type);
        // A field has one chooser at a time.
        self.shared
            .questions
            .withdraw(self.key, |topic| topic == Topic::Files);
        let request = self.shared.questions.ask(self.key, Question::Field(field));
        self.report(move |tab| EngineEvent::FilesAsked {
            request,
            tab,
            choice,
            extensions,
        });
    }

    pub(crate) fn answer_files(self: &Arc<Self>, request: RequestId, paths: &[PathBuf]) {
        match self.shared.questions.take(request, Topic::Files) {
            Some((_, Question::Files(callback))) => reply(&callback, paths),
            Some((_, Question::Field(field))) => match paths {
                [] => self.give_up(field),
                [folder] if field.folder => {
                    self.give_folder(field.session, field.node, folder.clone());
                }
                files => {
                    let command = field.command("DOM.setFileInputFiles", json!({ "files": files }));
                    self.tell(&field.session, &command);
                }
            },
            _ => {}
        }
    }

    /// Pages are told when nothing was chosen.
    fn give_up(self: &Arc<Self>, field: Field) {
        let world = json!({ "objectGroup": "files" });
        self.ask(
            &field.session.clone(),
            &field.command("DOM.resolveNode", world),
            move |page, reply| {
                let Some(object) = reply
                    .ok()
                    .and_then(|reply| Some(reply["object"]["objectId"].as_str()?.to_owned()))
                else {
                    return;
                };
                let cancelled =
                    "function() { this.dispatchEvent(new Event('cancel', { bubbles: true })) }";
                let call =
                    json!({ "objectId": object, "functionDeclaration": cancelled, "silent": true });
                page.tell(
                    &field.session,
                    &Command::new("Runtime.callFunctionOn", call),
                );
                let release = json!({ "objectGroup": "files" });
                page.tell(
                    &field.session,
                    &Command::new("Runtime.releaseObjectGroup", release),
                );
            },
        );
    }
}

impl Field {
    fn command(&self, method: &'static str, mut params: Value) -> Command {
        params["backendNodeId"] = json!(self.node);
        Command::new(method, params)
    }
}

fn reply(callback: &FileDialogCallback, paths: &[PathBuf]) {
    if paths.is_empty() {
        callback.cancel();
        return;
    }
    let mut chosen = CefStringList::new();
    for path in paths {
        chosen.append(&path.to_string_lossy());
    }
    callback.cont(Some(&mut chosen));
}

/// Extensions of a kind of files, `image/*` included.
fn of_type(mime: &str) -> Vec<String> {
    let mut extensions = CefStringList::new();
    get_extensions_for_mime_type(Some(&mime.into()), Some(&mut extensions));
    list(Some(&mut extensions))
}
