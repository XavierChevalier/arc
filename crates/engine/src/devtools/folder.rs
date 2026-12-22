//! A folder given to a form field.
//!
//! Chromium leaves it to its embedder to list the folder, and CEF never does. We list it, and
//! give the page the files with their paths inside the folder, as the field would have.

use super::protocol::Command;
use super::worlds::Session;
use crate::page::Page;
use crate::tasks::on_ui_thread;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Beyond this, a page would hardly cope either.
const MOST_FILES: usize = 20_000;
/// Keeps what we hold in the page until everything is done.
const GROUP: &str = "folder";

const CARRIER: &str = "function() {
    const carrier = this.ownerDocument.createElement('input');
    carrier.type = 'file';
    carrier.multiple = true;
    return carrier;
}";

const DELIVER: &str = "function(carrier, paths) {
    [...carrier.files].forEach((file, index) =>
        Object.defineProperty(file, 'webkitRelativePath', { value: paths[index] }));
    this.files = carrier.files;
    for (const type of ['input', 'change'])
        this.dispatchEvent(new Event(type, { bubbles: true, composed: type === 'input' }));
}";

/// A file, and where it is in the chosen folder, whose name comes first.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    place: String,
    path: PathBuf,
}

impl Page {
    pub(super) fn give_folder(self: &Arc<Self>, session: Session, node: i64, folder: PathBuf) {
        let page = Arc::clone(self);
        // A large folder on a slow disk must not freeze every page.
        std::thread::spawn(move || {
            let entries = files_under(&folder);
            on_ui_thread(move || page.prepare_carrier(session, node, entries));
        });
    }

    /// Chromium only accepts paths in a form field, and the real one would want to list the
    /// folder: another one carries the files.
    fn prepare_carrier(self: &Arc<Self>, session: Session, node: i64, entries: Vec<Entry>) {
        let find = json!({ "backendNodeId": node, "objectGroup": GROUP });
        self.follow(
            &session.clone(),
            &Command::new("DOM.resolveNode", find),
            move |page, reply| {
                let Some(field) = object(&reply["object"]) else {
                    return;
                };
                let create = call(&field, CARRIER, &json!([]));
                page.follow(&session.clone(), &create, move |page, reply| {
                    let Some(carrier) = object(&reply["result"]) else {
                        return;
                    };
                    page.fill_carrier(session, &field, &carrier, &entries);
                });
            },
        );
    }

    fn fill_carrier(
        self: &Arc<Self>,
        session: Session,
        field: &str,
        carrier: &str,
        entries: &[Entry],
    ) {
        let files: Vec<&PathBuf> = entries.iter().map(|entry| &entry.path).collect();
        let places: Vec<&str> = entries.iter().map(|entry| entry.place.as_str()).collect();
        let fill = json!({ "objectId": carrier, "files": files });
        let given = json!([{ "objectId": carrier }, { "value": places }]);
        let deliver = call(field, DELIVER, &given);
        let fill = Command::new("DOM.setFileInputFiles", fill);
        self.follow(&session.clone(), &fill, move |page, _| {
            page.tell(&session, &deliver);
            let release = json!({ "objectGroup": GROUP });
            page.tell(
                &session,
                &Command::new("Runtime.releaseObjectGroup", release),
            );
        });
    }

    /// Goes on only if the command succeeded: the page may have changed in the meantime.
    fn follow(
        self: &Arc<Self>,
        session: &Session,
        command: &Command,
        then: impl FnOnce(&Arc<Self>, Value) + Send + 'static,
    ) {
        self.ask(session, command, move |page, reply| match reply {
            Ok(reply) => then(page, reply),
            Err(error) => tracing::debug!(error, "a folder could not be given to the page"),
        });
    }
}

fn call(object: &str, function: &str, arguments: &Value) -> Command {
    Command::new(
        "Runtime.callFunctionOn",
        json!({
            "objectId": object,
            "functionDeclaration": function,
            "arguments": arguments,
            "objectGroup": GROUP,
            "silent": true,
        }),
    )
}

fn object(value: &Value) -> Option<String> {
    Some(value["objectId"].as_str()?.to_owned())
}

/// The files of a folder and of the folders it contains, in a stable order. Links are left out:
/// they could lead anywhere, or in circles.
fn files_under(folder: &Path) -> Vec<Entry> {
    let name = folder
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut folders = vec![(name, folder.to_owned())];
    let mut files = Vec::new();
    while let Some((place, folder)) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let place = format!("{place}/{}", entry.file_name().to_string_lossy());
            if kind.is_dir() {
                folders.push((place, entry.path()));
            } else if kind.is_file() {
                files.push(Entry {
                    place,
                    path: entry.path(),
                });
            }
            if files.len() == MOST_FILES {
                tracing::warn!("a folder has too many files; some were left out");
                return files;
            }
        }
    }
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_gives_its_files_with_their_place_in_it() {
        let directory = tempfile::tempdir().unwrap();
        let album = directory.path().join("album");
        std::fs::create_dir_all(album.join("2024")).unwrap();
        std::fs::write(album.join("b.txt"), "").unwrap();
        std::fs::write(album.join("2024/a.txt"), "").unwrap();
        let places: Vec<String> = files_under(&album)
            .into_iter()
            .map(|entry| entry.place)
            .collect();
        assert_eq!(places, ["album/2024/a.txt", "album/b.txt"]);
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_followed() {
        let directory = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(directory.path(), directory.path().join("circle")).unwrap();
        assert_eq!(files_under(directory.path()), []);
    }

    #[test]
    fn a_folder_that_does_not_exist_is_empty() {
        assert_eq!(files_under(Path::new("/nowhere/at/all")), []);
    }
}
