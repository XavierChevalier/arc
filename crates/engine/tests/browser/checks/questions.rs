use super::checks;
use crate::server::Response;
use crate::session::{Outcome, Session, ensure, needs_display};
use solstice_application::ports::engine::{
    Button, ContextTarget, DialogKind, EngineEvent, EngineRequest, FileChoice, Modifiers,
    RequestId, Secret,
};
use solstice_domain::page::ConnectionSecurity;
use solstice_domain::permissions::PermissionKind;

checks![
    dialogs_of_a_page_wait_for_an_answer,
    a_dialog_disappears_with_its_page,
    a_protected_page_asks_for_a_name_and_a_password,
    a_bad_certificate_is_explained_and_can_be_accepted,
    a_permission_is_asked_and_can_be_granted_or_refused,
    a_page_that_asks_by_itself_is_told_from_one_that_was_clicked,
    the_camera_is_a_permission_like_any_other,
    chosen_files_reach_the_page,
    a_field_for_one_file_asks_for_one,
    a_folder_can_be_chosen,
    sites_know_that_scripts_cannot_ask_for_files_without_a_form,
    a_context_menu_describes_what_is_under_the_pointer,
];

fn dialog(session: &mut Session) -> Result<(RequestId, DialogKind, String, String), String> {
    session.event("a dialog", |event| match event {
        EngineEvent::DialogAsked {
            request,
            kind,
            origin,
            message,
            default_text,
            ..
        } => Some((
            *request,
            *kind,
            format!("{message}/{default_text}"),
            origin.clone(),
        )),
        _ => None,
    })
}

fn dialogs_of_a_page_wait_for_an_answer(session: &mut Session) -> Outcome {
    let html = "<script>onload = () => setTimeout(() => {
        alert('one'); const two = confirm('two'); const no = confirm('no');
        document.title = `${two} ${no} ${prompt('three', 'x')} ${prompt('four')}`; }, 0)</script>";
    let tab = session.show_at_once("/dialogs", html);
    let answers = [
        (DialogKind::Alert, "one/", true, None),
        (DialogKind::Confirm, "two/", true, None),
        (DialogKind::Confirm, "no/", false, None),
        (DialogKind::Prompt, "three/x", true, Some("typed")),
        (DialogKind::Prompt, "four/", false, None),
    ];
    for (expected_kind, expected, accept, text) in answers {
        let (request, kind, message, origin) = dialog(session)?;
        ensure!(
            (kind, message.as_str()) == (expected_kind, expected),
            "{kind:?} {message}"
        );
        ensure!(origin == session.server.origin(), "asked by {origin}");
        let text = text.map(str::to_owned);
        session.request(EngineRequest::AnswerDialog {
            request,
            accept,
            text,
        });
    }
    session.title(tab, "true false typed null")
}

fn a_dialog_disappears_with_its_page(session: &mut Session) -> Outcome {
    let html = "<script>onload = () => setTimeout(() => alert('stuck'), 0)</script>";
    let tab = session.show_at_once("/stuck", html);
    let (request, ..) = dialog(session)?;
    let url = session.server.page("/unstuck", "<title>unstuck</title>");
    session.request(EngineRequest::Navigate { tab, url });
    session.title(tab, "unstuck")?;
    // The answer comes too late.
    session.request(EngineRequest::AnswerDialog {
        request,
        accept: true,
        text: None,
    });
    let tab = session.show_at_once("/stuck", html);
    dialog(session)?;
    session.request(EngineRequest::Close { tab });
    session.event("the page to be gone", |event| {
        matches!(event, EngineEvent::Closed { .. }).then_some(())
    })
}

fn a_protected_page_asks_for_a_name_and_a_password(session: &mut Session) -> Outcome {
    // "ada:lovelace"
    let vault = Response::html("<title>vault</title>").behind("YWRhOmxvdmVsYWNl");
    let url = session.publish("/vault", vault);
    let asked = |event: &EngineEvent| match event {
        EngineEvent::AuthenticationAsked {
            request,
            host,
            realm,
            proxy,
            ..
        } => Some((*request, host.clone(), realm.clone(), *proxy)),
        _ => None,
    };
    let tab = session.open(&url);
    let (request, host, realm, proxy) = session.event("a question", asked)?;
    ensure!(
        realm == "Vault" && !proxy && url.contains(&host),
        "{host} {realm} {proxy}"
    );
    let wrong = Some(("ada".to_owned(), Secret::new("wrong")));
    session.request(EngineRequest::AnswerAuthentication {
        request,
        credentials: wrong,
    });
    let (request, ..) = session.event("the question again", asked)?;
    let right = Some(("ada".to_owned(), Secret::new("lovelace")));
    session.request(EngineRequest::AnswerAuthentication {
        request,
        credentials: right,
    });
    session.title(tab, "vault")?;

    let shut = Response::html("<title>shut</title>").behind("bm86bm8=");
    let url = session.publish("/shut/", shut);
    let _tab = session.open(&url);
    let (request, ..) = session.event("a question", asked)?;
    session.request(EngineRequest::AnswerAuthentication {
        request,
        credentials: None,
    });
    let _ = tab;
    Ok(())
}

fn a_bad_certificate_is_explained_and_can_be_accepted(session: &mut Session) -> Outcome {
    session.server.page("/private", "<title>private</title>");
    let url = session.server.encrypted_address("/private");
    let rejected = |event: &EngineEvent| match event {
        EngineEvent::CertificateRejected {
            request,
            url,
            name,
            certificate,
            ..
        } => Some((*request, url.clone(), name.clone(), certificate.clone())),
        _ => None,
    };
    let tab = session.open(&url);
    let (request, reported, name, certificate) = session.event("a refusal", rejected)?;
    ensure!(reported == url, "about {reported}");
    ensure!(name.starts_with("ERR_CERT_"), "named {name}");
    let certificate = certificate.ok_or("no certificate")?;
    ensure!(
        certificate.subject == "test.invalid",
        "for {}",
        certificate.subject
    );
    ensure!(
        certificate.issuer == "test.invalid",
        "from {}",
        certificate.issuer
    );
    ensure!(
        certificate.valid_until == 4_951_494_670,
        "until {}",
        certificate.valid_until
    );
    ensure!(
        certificate.fingerprint
            == "49:CD:6F:41:68:24:27:04:70:E6:E4:89:12:B3:D1:87:6C:32:A5:BA:\
                                    29:C8:2B:90:A2:B1:74:C9:21:F1:67:15",
        "fingerprint {}",
        certificate.fingerprint
    );
    session.request(EngineRequest::AnswerCertificate {
        request,
        proceed: false,
    });
    session.event("a failure", |event| match event {
        EngineEvent::LoadFailed { name, .. } => name.starts_with("ERR_CERT_").then_some(()),
        _ => None,
    })?;
    session.request(EngineRequest::Navigate { tab, url });
    let (request, ..) = session.event("a refusal", rejected)?;
    session.request(EngineRequest::AnswerCertificate {
        request,
        proceed: true,
    });
    let security = session.event("the page", |event| match event {
        EngineEvent::Navigated { security, .. } => Some(*security),
        _ => None,
    })?;
    ensure!(
        security == ConnectionSecurity::Broken,
        "the connection is {security:?}"
    );
    session.title(tab, "private")
}

fn permission(session: &mut Session) -> Result<(RequestId, String, Vec<PermissionKind>), String> {
    session.event("a question", |event| match event {
        EngineEvent::PermissionAsked {
            request,
            origin,
            permissions,
            ..
        } => Some((*request, origin.clone(), permissions.clone())),
        _ => None,
    })
}

const NOTIFY: &str = "<button style='position:fixed;left:0;top:0;width:100px;height:100px'
    onclick=\"Notification.requestPermission().then(state => document.title = state)\">b</button>";

fn a_permission_is_asked_and_can_be_granted_or_refused(session: &mut Session) -> Outcome {
    needs_display()?;
    let tab = session.show("/notify", NOTIFY)?;
    for (allow, expected) in [(false, "default"), (true, "granted")] {
        session.click(tab, 50.0, 50.0);
        let (request, origin, permissions) = permission(session)?;
        ensure!(
            permissions == [PermissionKind::Notifications],
            "wants {permissions:?}"
        );
        ensure!(origin == session.server.origin(), "asked by {origin}");
        session.request(EngineRequest::AnswerPermission { request, allow });
        session.title(tab, expected)?;
    }
    // The application remembers, not Chromium: the next visit asks again.
    session.request(EngineRequest::Close { tab });
    session.event("the page to be gone", |event| {
        matches!(event, EngineEvent::Closed { .. }).then_some(())
    })?;
    let tab = session.show("/notify-again", NOTIFY)?;
    session.click(tab, 50.0, 50.0);
    permission(session).map(drop)
}

fn a_page_that_asks_by_itself_is_told_from_one_that_was_clicked(session: &mut Session) -> Outcome {
    needs_display()?;
    let gesture = |session: &mut Session| {
        session.event("a question", |event| match event {
            EngineEvent::PermissionAsked {
                request,
                user_gesture,
                ..
            } => Some((*request, *user_gesture)),
            _ => None,
        })
    };
    let html =
        format!("{NOTIFY}<script>setTimeout(() => Notification.requestPermission())</script>");
    let tab = session.show("/notify-unprompted", &html)?;
    let (request, unprompted) = gesture(session)?;
    let allow = false;
    session.request(EngineRequest::AnswerPermission { request, allow });
    session.click(tab, 50.0, 50.0);
    let (_, clicked) = gesture(session)?;
    ensure!(!unprompted, "nobody touched the page");
    ensure!(clicked, "the user clicked in the page");
    Ok(())
}

fn the_camera_is_a_permission_like_any_other(session: &mut Session) -> Outcome {
    let html = "<script>const ask = () => navigator.mediaDevices.getUserMedia({ video: true })
        .then(stream => document.title = `live ${stream.getVideoTracks().length}`)
        .catch(error => document.title = error.name);
        onload = () => ask(); onkeydown = () => ask();</script>";
    let tab = session.show("/camera", html)?;
    let (request, _, permissions) = permission(session)?;
    ensure!(
        permissions == [PermissionKind::Camera],
        "wants {permissions:?}"
    );
    session.request(EngineRequest::AnswerPermission {
        request,
        allow: false,
    });
    session.title(tab, "NotAllowedError")?;
    session.press(tab, u16::from(b'A'), Some("a"), Modifiers::default());
    let (request, ..) = permission(session)?;
    session.request(EngineRequest::AnswerPermission {
        request,
        allow: true,
    });
    session.title(tab, "live 1")
}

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

fn a_context_menu_describes_what_is_under_the_pointer(session: &mut Session) -> Outcome {
    let html = "<style>.p { position: fixed; top: 0; width: 100px; height: 100px }</style>
        <a class=p href='https://example.com/a'>link</a>
        <img class=p style='left:100px' src='/picture.svg'>
        <textarea class=p style='left:200px'></textarea>
        <p class=p id=s style='left:300px;margin:0;font:20px monospace'>words</p>
        <script>getSelection().selectAllChildren(s)</script>";
    let picture = "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'></svg>";
    session.publish("/picture.svg", Response::of("image/svg+xml", picture));
    let tab = session.show("/menu", html)?;
    let mut menu = |x: f32| -> Result<ContextTarget, String> {
        session.click_with(tab, x, 10.0, Button::Right, Modifiers::default());
        session.event("a context menu", |event| match event {
            EngineEvent::ContextMenu { target, .. } => Some(target.clone()),
            _ => None,
        })
    };
    let words = menu(320.0)?;
    ensure!(
        words.selection.as_deref() == Some("words"),
        "selection {words:?}"
    );
    let link = menu(20.0)?;
    ensure!(
        link.link.as_deref() == Some("https://example.com/a"),
        "link {link:?}"
    );
    ensure!(
        (link.position.x - 20.0).abs() < 0.5 && !link.editable,
        "place {link:?}"
    );
    let image = menu(150.0)?;
    ensure!(
        image.image.is_some_and(|url| url.ends_with("/picture.svg")),
        "no image"
    );
    let field = menu(250.0)?;
    ensure!(field.editable, "not editable {field:?}");
    Ok(())
}
