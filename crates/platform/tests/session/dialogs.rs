use crate::private::is_private;
use solstice_application::ports::system::{
    AskId, FileDialog, FileDialogKind, FileDialogs, FileFilter, SystemEvent,
};
use solstice_platform::{Reporter, SystemDialogs};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::message::Header;
use zbus::zvariant::{OwnedObjectPath, Value};

type Options<'a> = HashMap<String, Value<'a>>;

/// Stands in for the user: cancels what is titled "Cancel", and accepts the rest.
struct FileChooser;

#[zbus::interface(name = "org.freedesktop.portal.FileChooser")]
impl FileChooser {
    async fn open_file(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        parent: &str,
        title: &str,
        options: Options<'_>,
    ) -> OwnedObjectPath {
        assert_eq!(parent, "");
        assert!(options.contains_key("filters"));
        let chosen = &["file:///tmp/a%20b.png", "file:///tmp/c.png"];
        answer(&header, connection, title, &options, chosen).await
    }

    async fn save_file(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        parent: &str,
        title: &str,
        options: Options<'_>,
    ) -> OwnedObjectPath {
        assert_eq!(parent, "");
        let name: &str = options["current_name"].downcast_ref().unwrap();
        let chosen = format!("file:///tmp/{name}");
        answer(&header, connection, title, &options, &[&chosen]).await
    }
}

async fn answer(
    header: &Header<'_>,
    connection: &zbus::Connection,
    title: &str,
    options: &Options<'_>,
    chosen: &[&str],
) -> OwnedObjectPath {
    let sender = header.sender().unwrap().trim_start_matches(':');
    let token: &str = options["handle_token"].downcast_ref().unwrap();
    let path = format!(
        "/org/freedesktop/portal/desktop/request/{}/{token}",
        sender.replace('.', "_")
    );
    let refused = u32::from(title == "Cancel");
    let results = HashMap::from([("uris", Value::from(chosen))]);
    let interface = "org.freedesktop.portal.Request";
    connection
        .emit_signal(
            None::<&str>,
            &*path,
            interface,
            "Response",
            &(refused, results),
        )
        .await
        .unwrap();
    OwnedObjectPath::try_from(path).unwrap()
}

/// Until the connection is dropped.
pub(crate) fn serve_portal(address: &str) -> Connection {
    Builder::address(address)
        .unwrap()
        .serve_at("/org/freedesktop/portal/desktop", FileChooser)
        .unwrap()
        .name("org.freedesktop.portal.Desktop")
        .unwrap()
        .build()
        .unwrap()
}

fn dialog(title: &str, kind: FileDialogKind) -> FileDialog {
    FileDialog {
        kind,
        title: title.into(),
        directory: None,
        filters: vec![FileFilter {
            // Pages choose names and extensions.
            name: "Pic\0tures".into(),
            extensions: vec!["p\0ng".into()],
        }],
    }
}

fn next(events: &Receiver<SystemEvent>) -> (AskId, Vec<PathBuf>) {
    match events.recv_timeout(Duration::from_secs(20)).unwrap() {
        SystemEvent::FilesChosen { ask, paths } => (ask, paths),
        other => panic!("unexpected event: {other:?}"),
    }
}

#[test]
#[ignore = "run by another test, in a session of its own"]
fn chosen_files_come_back_without_waiting_for_them() {
    if !is_private() {
        return;
    }
    let (reporter, events) = Reporter::new(|| {});
    let mut dialogs = SystemDialogs::new(reporter);

    dialogs.show(AskId(1), dialog("Open", FileDialogKind::OpenFiles));
    let files = vec!["/tmp/a b.png".into(), "/tmp/c.png".into()];
    assert_eq!(next(&events), (AskId(1), files));

    dialogs.show(AskId(2), dialog("Cancel", FileDialogKind::OpenFile));
    assert_eq!(next(&events), (AskId(2), Vec::new()));

    let file_name = "../../page.html".into();
    dialogs.show(AskId(3), dialog("Save", FileDialogKind::Save { file_name }));
    assert_eq!(next(&events), (AskId(3), vec!["/tmp/page.html".into()]));
}
