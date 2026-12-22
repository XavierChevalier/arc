use super::checks;
use crate::server::Response;
use crate::session::{Outcome, Session, ensure};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_domain::ids::TabId;
use solstice_domain::page::{ConnectionSecurity, Disposition};

checks![
    a_page_reports_its_address_title_icon_and_progress,
    a_page_without_an_icon_says_so,
    history_goes_back_and_forward,
    reloading_can_ignore_the_cache,
    loading_can_be_stopped,
    a_change_inside_the_page_is_not_a_new_page,
    a_redirection_reports_where_it_leads,
    a_failure_is_reported_with_its_name,
    a_web_page_cannot_open_files,
    the_user_can_open_files,
    another_application_is_never_started,
    the_source_opens_as_a_page_of_its_own,
    a_crash_is_reported_and_the_page_can_be_reloaded,
    the_memory_of_pages_is_never_written_down,
];

fn navigated(
    session: &mut Session,
    tab: TabId,
) -> Result<(String, bool, ConnectionSecurity), String> {
    session.event("an address", |event| match event {
        EngineEvent::Navigated {
            tab: t,
            url,
            in_page,
            security,
        } if *t == tab => Some((url.clone(), *in_page, *security)),
        _ => None,
    })
}

fn a_page_reports_its_address_title_icon_and_progress(session: &mut Session) -> Outcome {
    let html = "<title> One\n page </title><link rel=icon href=/one.png>";
    let url = session.server.page("/one", html);
    let tab = session.open(&url);
    session.event("the start of loading", |event| {
        matches!(event, EngineEvent::LoadingChanged { loading: true, .. }).then_some(())
    })?;
    let found = navigated(session, tab)?;
    ensure!(
        found == (url, false, ConnectionSecurity::Local),
        "unexpected address {found:?}"
    );
    session.title(tab, "One page")?;
    let icon = session.event("an icon", |event| match event {
        EngineEvent::FaviconChanged { url, .. } => Some(url.clone()),
        _ => None,
    })?;
    ensure!(
        icon == Some(session.server.address("127.0.0.1", "/one.png")),
        "icon {icon:?}"
    );
    let url = session.server.page("/two", "<title>Two</title>");
    session.request(EngineRequest::Navigate { tab, url });
    session.event("full progress", |event| match event {
        EngineEvent::Progress { progress, .. } if *progress >= 1.0 => Some(()),
        _ => None,
    })
}

fn a_page_without_an_icon_says_so(session: &mut Session) -> Outcome {
    // Chromium asks for /favicon.ico by itself when a page says nothing.
    let url = session
        .server
        .page("/no-icon", "<link rel=icon href='data:,'><title>x</title>");
    let _tab = session.open(&url);
    session.event("an icon or its absence", |event| match event {
        EngineEvent::FaviconChanged { .. } => Some(()),
        _ => None,
    })
}

fn history_goes_back_and_forward(session: &mut Session) -> Outcome {
    let one = session.server.page("/h1", "<title>h1</title>");
    let two = session.server.page("/h2", "<title>h2</title>");
    let tab = session.open(&one);
    session.loaded(tab)?;
    session.request(EngineRequest::Navigate {
        tab,
        url: two.clone(),
    });
    session.event("a way back", |event| {
        matches!(
            event,
            EngineEvent::LoadingChanged {
                loading: false,
                can_go_back: true,
                ..
            }
        )
        .then_some(())
    })?;
    session.events.clear();
    session.request(EngineRequest::Back { tab });
    ensure!(navigated(session, tab)?.0 == one, "back leads elsewhere");
    session.event("a way forward", |event| {
        matches!(
            event,
            EngineEvent::LoadingChanged {
                loading: false,
                can_go_forward: true,
                ..
            }
        )
        .then_some(())
    })?;
    session.request(EngineRequest::Forward { tab });
    ensure!(navigated(session, tab)?.0 == two, "forward leads elsewhere");
    Ok(())
}

fn reloading_can_ignore_the_cache(session: &mut Session) -> Outcome {
    let script = Response::of("text/javascript", "").with("Cache-Control", "max-age=1000");
    session.publish("/cached.js", script);
    let tab = session.show("/reload", "<script src=/cached.js></script>")?;
    session.request(EngineRequest::Reload {
        tab,
        ignore_cache: false,
    });
    session.loaded(tab)?;
    let count = session.server.requests("/cached.js").len();
    ensure!(count == 1, "a normal reload used the network {count} times");
    session.request(EngineRequest::Reload {
        tab,
        ignore_cache: true,
    });
    session.loaded(tab)?;
    let count = session.server.requests("/cached.js").len();
    ensure!(count == 2, "a full reload used the network {count} times");
    Ok(())
}

fn loading_can_be_stopped(session: &mut Session) -> Outcome {
    let (_open, gate) = std::sync::mpsc::channel();
    let slow = "<title>slow</title>".to_owned() + &" ".repeat(4000);
    let url = session.publish("/slow", Response::html(&slow).half_until(gate));
    let tab = session.open(&url);
    session.title(tab, "slow")?;
    session.request(EngineRequest::Stop { tab });
    session.loaded(tab)
}

fn a_change_inside_the_page_is_not_a_new_page(session: &mut Session) -> Outcome {
    let html = "<title>spa</title><script>onload = () => setTimeout(() => {
        history.pushState({}, '', '/spa/next'); location.hash = 'part';
    }, 0)</script>";
    let url = session.server.page("/spa", html);
    let tab = session.open(&url);
    ensure!(!navigated(session, tab)?.1, "the first page is new");
    let (next, in_page, _) = navigated(session, tab)?;
    ensure!(
        next.ends_with("/spa/next") && in_page,
        "pushState gave {next} {in_page}"
    );
    let (next, in_page, _) = navigated(session, tab)?;
    ensure!(
        next.ends_with("/spa/next#part") && in_page,
        "fragment gave {next} {in_page}"
    );
    Ok(())
}

fn a_redirection_reports_where_it_leads(session: &mut Session) -> Outcome {
    let target = session.server.page("/target", "<title>target</title>");
    let url = session.publish("/moved", Response::redirect("/target"));
    let tab = session.open(&url);
    ensure!(
        navigated(session, tab)?.0 == target,
        "the redirection was not followed"
    );
    Ok(())
}

fn a_failure_is_reported_with_its_name(session: &mut Session) -> Outcome {
    // Port 9 is refused by Chromium itself; a closed port of ours is refused by the system.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map_err(|error| error.to_string())?
        .port();
    let address = format!("http://127.0.0.1:{port}/");
    let tab = session.open(&address);
    let (code, name, url) = session.event("a failure", |event| match event {
        EngineEvent::LoadFailed {
            tab: t,
            code,
            name,
            url,
        } if *t == tab => Some((*code, name.clone(), url.clone())),
        _ => None,
    })?;
    ensure!(
        (code, name.as_str()) == (-102, "ERR_CONNECTION_REFUSED"),
        "got {code} {name}"
    );
    ensure!(url == address, "the failure is about {url}");
    session.never("the address of Chromium's error page", |event| {
        matches!(event, EngineEvent::Navigated { url, .. } if url.starts_with("chrome"))
            .then_some(())
    })
}

fn a_web_page_cannot_open_files(session: &mut Session) -> Outcome {
    let html = "<title>web</title><a id=a href='file:///etc/hosts'>file</a>
        <script>onload = () => { a.click(); location = 'chrome://version'; }</script>
        <iframe src='file:///etc/hosts'></iframe>";
    session.show("/to-file", html)?;
    session.never("a visit to a file", |event| match event {
        EngineEvent::Navigated { url, .. } | EngineEvent::OpenRequested { url, .. } => {
            (!url.starts_with("http")).then_some(())
        }
        _ => None,
    })
}

fn the_user_can_open_files(session: &mut Session) -> Outcome {
    let path = session.directory.join("local.html");
    std::fs::write(&path, "<title>on disk</title>").map_err(|error| error.to_string())?;
    let tab = session.open(&format!("file://{}", path.display()));
    let (_, _, security) = navigated(session, tab)?;
    ensure!(
        security == ConnectionSecurity::Local,
        "a file is {security:?}"
    );
    session.title(tab, "on disk")
}

fn another_application_is_never_started(session: &mut Session) -> Outcome {
    let html = "<a href='mailto:ada@example.com' style='position:fixed;inset:0'>write</a>";
    let tab = session.show("/mail", html)?;
    session.click(tab, 100.0, 100.0);
    let url = session.event("an external address", |event| match event {
        EngineEvent::ExternalProtocol { url, .. } => Some(url.clone()),
        _ => None,
    })?;
    ensure!(url == "mailto:ada@example.com", "reported {url}");
    session.never("a visit", |event| {
        matches!(event, EngineEvent::Navigated { .. }).then_some(())
    })
}

fn the_source_opens_as_a_page_of_its_own(session: &mut Session) -> Outcome {
    let tab = session.show("/source", "<title>source</title>")?;
    session.request(EngineRequest::ViewSource { tab });
    let (url, disposition) = session.event("a page to open", |event| match event {
        EngineEvent::OpenRequested {
            url, disposition, ..
        } => Some((url.clone(), *disposition)),
        _ => None,
    })?;
    ensure!(url.starts_with("view-source:http"), "asked for {url}");
    ensure!(
        disposition == Disposition::NewTab,
        "asked for {disposition:?}"
    );
    let tab = session.open(&url);
    let found = navigated(session, tab)?;
    ensure!(found.0 == url, "shows {found:?}");
    Ok(())
}

fn a_crash_is_reported_and_the_page_can_be_reloaded(session: &mut Session) -> Outcome {
    let tab = session.show("/fragile", "<title>fragile</title>")?;
    session.request(EngineRequest::Navigate {
        tab,
        url: "chrome://crash".into(),
    });
    session.event("a crash", |event| {
        matches!(event, EngineEvent::Crashed { .. }).then_some(())
    })?;
    session.events.clear();
    let url = session.server.address("127.0.0.1", "/fragile");
    session.request(EngineRequest::Navigate { tab, url });
    session.title(tab, "fragile")
}

/// The system may otherwise keep an image of a process that crashes, with all it knew.
fn the_memory_of_pages_is_never_written_down(session: &mut Session) -> Outcome {
    session.show("/secrets", "<title>secrets</title>")?;
    let processes = std::fs::read_dir("/proc").map_err(|error| error.to_string())?;
    let read = |path: std::path::PathBuf| std::fs::read(path).unwrap_or_default();
    let own = session.directory.to_string_lossy().into_owned();
    let mut limits = Vec::new();
    for process in processes.flatten().map(|entry| entry.path()) {
        let command = String::from_utf8_lossy(&read(process.join("cmdline"))).into_owned();
        // The other processes of this browser, and not those of another one.
        if !command.contains("--type=") || !command.contains(&own) {
            continue;
        }
        let of_process = String::from_utf8_lossy(&read(process.join("limits"))).into_owned();
        let line = of_process.lines().find(|it| it.starts_with("Max core"));
        limits.extend(line.map(|line| line.split_whitespace().nth(4).map(str::to_owned)));
    }
    ensure!(!limits.is_empty(), "no other process was found");
    let safe = limits.iter().all(|limit| limit.as_deref() == Some("1"));
    ensure!(safe, "images of these sizes may be written: {limits:?}");
    Ok(())
}
