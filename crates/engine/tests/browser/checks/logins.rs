use super::checks;
use crate::session::{Outcome, Session, ensure};
use solstice_application::ports::engine::{EngineEvent, EngineRequest, Modifiers, Secret};
use solstice_domain::ids::{CredentialId, TabId};

checks![
    a_login_form_is_noticed_and_what_it_sends_is_reported,
    a_form_without_a_form_element_is_understood,
    a_changed_password_is_the_new_one,
    a_login_is_filled_for_its_site_only,
    a_filled_login_looks_typed_to_the_page,
    forms_of_other_sites_are_ignored,
    passwords_are_not_handled_without_encryption,
];

const FORM: &str = "<form id=f onsubmit='event.preventDefault()'>
    <input id=user name=user autocomplete=username><input id=pass type=password>
    <button id=go style='position:fixed;left:0;top:100px;width:100px;height:40px'>go</button>
    </form>";

fn form_found(session: &mut Session, tab: TabId) -> Result<String, String> {
    session.event("a login form", |event| match event {
        EngineEvent::LoginFormFound { tab: t, origin } if *t == tab => Some(origin.clone()),
        _ => None,
    })
}

fn submitted(session: &mut Session, tab: TabId) -> Result<(String, String, String), String> {
    session.event("a login", |event| match event {
        EngineEvent::LoginSubmitted {
            tab: t,
            origin,
            username,
            password,
        } if *t == tab => Some((
            origin.clone(),
            username.clone(),
            password.reveal().to_owned(),
        )),
        _ => None,
    })
}

fn fill(session: &mut Session, tab: TabId, origin: String) {
    session.request(EngineRequest::FillCredentials {
        tab,
        credential: CredentialId(1),
        origin,
        username: "ada".into(),
        password: Secret::new("\"); alert(1)//"),
    });
}

fn a_login_form_is_noticed_and_what_it_sends_is_reported(session: &mut Session) -> Outcome {
    let html = format!("{FORM}<script>user.focus()</script>");
    let tab = session.show("/login", &html)?;
    let origin = session.server.origin();
    let found = form_found(session, tab)?;
    ensure!(found == origin, "found on {found}");
    session.type_text(tab, "ada");
    session.press(tab, 0x09, Some("\t"), Modifiers::default());
    session.type_text(tab, "s3cret");
    session.press(tab, 0x0d, Some("\r"), Modifiers::default());
    let login = submitted(session, tab)?;
    ensure!(
        login == (origin, "ada".into(), "s3cret".into()),
        "reported {login:?}"
    );
    session.never("the same login twice", |event| {
        matches!(event, EngineEvent::LoginSubmitted { .. }).then_some(())
    })
}

/// Many sites only have fields and a button that calls a script, and leave at once.
fn a_form_without_a_form_element_is_understood(session: &mut Session) -> Outcome {
    session.server.page("/welcome", "<p>welcome</p>");
    let html = "<main><input id=user value=grace><input id=pass type=password value=hopper>
        <button style='position:fixed;left:0;top:100px;width:100px;height:40px'
        onclick=\"location.href = '/welcome'\">go</button></main>";
    let tab = session.show("/scripted", html)?;
    session.click(tab, 50.0, 120.0);
    let (_, username, password) = submitted(session, tab)?;
    ensure!(
        (username.as_str(), password.as_str()) == ("grace", "hopper"),
        "reported {username}"
    );
    Ok(())
}

fn a_changed_password_is_the_new_one(session: &mut Session) -> Outcome {
    let html = "<form onsubmit='event.preventDefault()'><input type=password value=old>
        <input type=password value=new autocomplete=new-password>
        <input type=password value=new autocomplete=new-password>
        <button style='position:fixed;left:0;top:100px;width:100px;height:40px'>go</button></form>";
    let tab = session.show("/change", html)?;
    session.click(tab, 50.0, 120.0);
    let (_, _, password) = submitted(session, tab)?;
    ensure!(password == "new", "reported {password}");
    Ok(())
}

const TELL: &str = "<script>const heard = [];
    for (const field of [user, pass]) for (const kind of ['input', 'change'])
        field.addEventListener(kind, () => heard.push(field.id + kind));
    setInterval(() => document.title = `${user.value}|${pass.value}|${heard}`, 20)</script>";

fn a_login_is_filled_for_its_site_only(session: &mut Session) -> Outcome {
    let tab = session.show("/fill", &format!("{FORM}{TELL}"))?;
    form_found(session, tab)?;
    fill(session, tab, "https://bank.example".into());
    session.never("a filled field", |event| {
        matches!(event, EngineEvent::TitleChanged { title, .. } if title.starts_with("ada"))
            .then_some(())
    })?;
    let origin = session.server.origin();
    fill(session, tab, origin);
    session.report(tab, "ada|\"); alert(1)//|").map(|_| ())
}

fn a_filled_login_looks_typed_to_the_page(session: &mut Session) -> Outcome {
    let tab = session.show("/fill-events", &format!("{FORM}{TELL}"))?;
    form_found(session, tab)?;
    let origin = session.server.origin();
    fill(session, tab, origin);
    let heard = session.report(tab, "ada|\"); alert(1)//|")?;
    let expected = "userinput,userchange,passinput,passchange";
    ensure!(heard == expected, "the page heard {heard}");
    Ok(())
}

fn forms_of_other_sites_are_ignored(session: &mut Session) -> Outcome {
    let form =
        format!("{FORM}<script>user.value = 'eve'; pass.value = 'x'; f.requestSubmit()</script>");
    let frame = session.server.page("/form", &form);
    for host in ["localhost", "frame.test"] {
        let elsewhere = frame.replace("127.0.0.1", host);
        let tab = session.show("/around", &format!("<iframe src='{elsewhere}'></iframe>"))?;
        session.never("a login of another site", |event| {
            matches!(
                event,
                EngineEvent::LoginFormFound { .. } | EngineEvent::LoginSubmitted { .. }
            )
            .then_some(())
        })?;
        fill(
            session,
            tab,
            frame.replace("/form", "").replace("127.0.0.1", host),
        );
    }
    let tab = session.show("/around-own", &format!("<iframe src='{frame}'></iframe>"))?;
    // The form sends itself before it is even complete.
    let (origin, _, _) = submitted(session, tab)?;
    ensure!(origin == session.server.origin(), "sent from {origin}");
    form_found(session, tab).map(|_| ())
}

fn passwords_are_not_handled_without_encryption(session: &mut Session) -> Outcome {
    session.server.page("/plain", &format!("{FORM}{TELL}"));
    let url = session.server.address("shop.test", "/plain");
    let tab = session.open(&url);
    session.loaded(tab)?;
    let origin = session.server.address("shop.test", "");
    fill(session, tab, origin);
    session.never("a login over HTTP", |event| match event {
        EngineEvent::LoginFormFound { .. } => Some(()),
        EngineEvent::TitleChanged { title, .. } if title.starts_with("ada") => Some(()),
        _ => None,
    })
}
