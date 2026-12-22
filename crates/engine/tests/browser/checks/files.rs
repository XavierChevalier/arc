//! Files a page asks for with a form.

use super::checks;
use crate::session::{Outcome, Session, ensure};
use solstice_application::ports::engine::{EngineEvent, EngineRequest, FileChoice, RequestId};

checks![
    chosen_files_reach_the_page,
    a_field_for_one_file_asks_for_one,
    a_folder_can_be_chosen,
    sites_know_that_scripts_cannot_ask_for_files_without_a_form,
];

fn chosen_files_reach_the_page(session: &mut Session) -> Outcome {
    let html = "<input id=f type=file multiple accept='.txt,image/png'
        style='position:fixed;left:0;top:0;width:200px;height:50px'
        onchange='[...f.files].at(-1).text().then(text => document.title =
            `${f.files.length} ${text}`)'><script>f.oncancel = () => document.title = 'none'</script>";
    let tab = session.show("/files", html)?;
    session.click(tab, 20.0, 20.0);
    let (request, choice, extensions) = session.event("a question", files_asked)?;
    ensure!(choice == FileChoice::Several, "wants {choice:?}");
    let txt = extensions.iter().any(|extension| extension == ".txt");
    let png = extensions.iter().any(|extension| extension == ".png");
    ensure!(txt && png, "accepts {extensions:?}");
    session.request(EngineRequest::AnswerFiles {
        request,
        paths: Vec::new(),
    });
    session.title(tab, "none")?;
    let paths: Vec<_> = ["one.txt", "two.txt"]
        .iter()
        .map(|name| session.directory.join(name))
        .collect();
    for path in &paths {
        std::fs::write(path, "contents").map_err(|error| error.to_string())?;
    }
    session.click(tab, 20.0, 20.0);
    let (request, ..) = session.event("a question", files_asked)?;
    session.request(EngineRequest::AnswerFiles { request, paths });
    session.title(tab, "2 contents")
}

fn a_field_for_one_file_asks_for_one(session: &mut Session) -> Outcome {
    let html = "<input type=file style='position:fixed;left:0;top:0;width:200px;height:50px'
        onchange='document.title = `${this.files.length} ${this.files[0].name}`'>";
    let tab = session.show("/file", html)?;
    session.click(tab, 20.0, 20.0);
    let (request, choice, extensions) = session.event("a question", files_asked)?;
    ensure!(choice == FileChoice::One, "wants {choice:?}");
    ensure!(extensions.is_empty(), "accepts {extensions:?}");
    let path = session.directory.join("only.txt");
    std::fs::write(&path, "contents").map_err(|error| error.to_string())?;
    session.request(EngineRequest::AnswerFiles {
        request,
        paths: vec![path],
    });
    session.title(tab, "1 only.txt")
}

type FileQuestion = (RequestId, FileChoice, Vec<String>);

fn files_asked(event: &EngineEvent) -> Option<FileQuestion> {
    match event {
        EngineEvent::FilesAsked {
            request,
            choice,
            extensions,
            ..
        } => Some((*request, choice.clone(), extensions.clone())),
        _ => None,
    }
}

fn a_folder_can_be_chosen(session: &mut Session) -> Outcome {
    let html = "<input id=f type=file webkitdirectory
        style='position:fixed;left:0;top:0;width:200px;height:50px'
        onchange='f.files[0].text().then(text =>
            document.title = `${f.files.length} ${f.files[0].webkitRelativePath} ${text}`)'>";
    let tab = session.show("/folder", html)?;
    let folder = session.directory.join("album");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    std::fs::write(folder.join("one.txt"), "one").map_err(|error| error.to_string())?;
    session.click(tab, 20.0, 20.0);
    let (request, choice, _) = session.event("a question", files_asked)?;
    ensure!(choice == FileChoice::Folder, "wants {choice:?}");
    session.request(EngineRequest::AnswerFiles {
        request,
        paths: vec![folder],
    });
    session.title(tab, "1 album/one.txt one")
}

fn sites_know_that_scripts_cannot_ask_for_files_without_a_form(session: &mut Session) -> Outcome {
    let html = "<script>navigator.storage.getDirectory().then(directory => {
        document.title = `${'showOpenFilePicker' in window} ${directory.kind}`; })</script>";
    let tab = session.show("/picker", html)?;
    session.title(tab, "false directory")
}
