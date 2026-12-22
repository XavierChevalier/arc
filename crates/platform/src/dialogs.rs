//! The file dialogs of the system.

use crate::reporter::Reporter;
use rfd::{AsyncFileDialog, FileHandle};
use solstice_application::ports::system::{
    AskId, FileDialog, FileDialogKind, FileDialogs, SystemEvent,
};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::thread;
use winit::window::Window;

type Answer = Pin<Box<dyn Future<Output = Vec<PathBuf>> + Send>>;

/// Use it from the main thread: macOS wants its dialogs opened there.
#[derive(Debug)]
pub struct SystemDialogs {
    reporter: Reporter,
    parent: Option<Arc<Window>>,
}

impl SystemDialogs {
    pub fn new(reporter: Reporter) -> Self {
        Self {
            reporter,
            parent: None,
        }
    }

    /// The window the next dialogs belong to.
    pub fn attach_to(&mut self, window: Option<Arc<Window>>) {
        self.parent = window;
    }

    fn describe(&self, dialog: &FileDialog) -> AsyncFileDialog {
        let mut system = AsyncFileDialog::new().set_title(plain(&dialog.title));
        if let Some(directory) = &dialog.directory {
            system = system.set_directory(directory);
        }
        if let Some(window) = &self.parent {
            system = system.set_parent(window);
        }
        for filter in &dialog.filters {
            let extensions: Vec<_> = filter.extensions.iter().map(|e| plain(e)).collect();
            system = system.add_filter(plain(&filter.name), &extensions);
        }
        if let FileDialogKind::Save { file_name } = &dialog.kind {
            system = system.set_file_name(last_part(file_name));
        }
        system
    }
}

impl FileDialogs for SystemDialogs {
    fn show(&mut self, ask: AskId, dialog: FileDialog) {
        let system = self.describe(&dialog);
        let answer = open(system, &dialog.kind);
        let reporter = self.reporter.clone();
        // The dialog is open already; this thread only waits for the answer.
        let waiting = thread::Builder::new()
            .name("file-dialog".into())
            .spawn(move || {
                let paths = pollster::block_on(answer);
                reporter.report(SystemEvent::FilesChosen { ask, paths });
            });
        if let Err(error) = waiting {
            tracing::error!(%error, "cannot open a file dialog");
            let paths = Vec::new();
            self.reporter
                .report(SystemEvent::FilesChosen { ask, paths });
        }
    }
}

fn open(dialog: AsyncFileDialog, kind: &FileDialogKind) -> Answer {
    // Called here rather than inside the asynchronous blocks, which another thread runs.
    match kind {
        FileDialogKind::OpenFile => one(dialog.pick_file()),
        FileDialogKind::OpenDirectory => one(dialog.pick_folder()),
        FileDialogKind::Save { .. } => one(dialog.save_file()),
        FileDialogKind::OpenFiles => {
            let answer = dialog.pick_files();
            Box::pin(async move { paths(answer.await.unwrap_or_default()) })
        }
    }
}

/// Pages choose some of these texts, and control characters upset the dialogs.
fn plain(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

/// A suggested name must not lead to another directory than the one shown.
fn last_part(file_name: &str) -> String {
    let last = file_name.rsplit(['/', '\\']).next().unwrap_or_default();
    plain(last)
}

fn one(answer: impl Future<Output = Option<FileHandle>> + Send + 'static) -> Answer {
    Box::pin(async move { paths(answer.await) })
}

fn paths(files: impl IntoIterator<Item = FileHandle>) -> Vec<PathBuf> {
    files.into_iter().map(Into::into).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_suggested_name_stays_in_the_directory_shown() {
        assert_eq!(last_part("../../.profile"), ".profile");
        assert_eq!(last_part(r"C:\Users\me.txt"), "me.txt");
        assert_eq!(last_part("a\nb.txt"), "ab.txt");
    }
}
