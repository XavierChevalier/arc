//! Who speaks: a page must not be able to pass for another one.

use super::checks;
use crate::pictures::Picture;
use crate::server::Response;
use crate::session::{Outcome, STORAGE, Session, ensure};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_domain::ids::TabId;
use std::net::TcpListener;

checks![
    what_an_opener_draws_in_a_window_does_not_show_under_the_awaited_address,
    a_window_written_by_its_opener_does_not_bear_the_address_it_was_opened_for,
    a_window_whose_server_is_out_of_reach_keeps_its_address,
    a_frame_that_leads_to_another_application_is_named,
    a_frame_cannot_speak_for_the_page_when_it_leads_the_page_away,
    a_window_does_not_answer_for_what_its_opener_does_with_it,
    a_server_that_leads_to_another_application_is_named,
    a_page_stays_after_leading_to_another_application,
    what_asks_for_a_password_inside_a_page_is_told_from_the_page,
    a_false_certificate_inside_a_page_is_refused_without_a_question,
    a_page_cannot_drown_the_answer_it_proposes,
];

const EVERYWHERE: &str = "position:fixed;inset:0;width:100%;height:100%;border:0";

/// Clicks where the page opens a window, and gives this one a tab.
fn window_of(session: &mut Session, opener: TabId) -> Result<TabId, String> {
    session.click(opener, 50.0, 50.0);
    let url = session.event("something to open", |event| match event {
        EngineEvent::OpenRequested { url, .. } => Some(url.clone()),
        _ => None,
    })?;
    let window = session.new_tab();
    session.request(EngineRequest::Open {
        tab: window,
        url,
        storage: STORAGE,
    });
    session.request(EngineRequest::SetVisible {
        tab: window,
        visible: true,
    });
    Ok(window)
}

/// Opens a window for `url` with a click, and lets its opener do as it wants with it.
fn forge(session: &mut Session, path: &str, url: &str, forgery: &str) -> Result<TabId, String> {
    let html = format!(
        "<button style='{EVERYWHERE}' onclick=\"const w = window.open('{url}'); {forgery}\">
        b</button>"
    );
    let opener = session.show(path, &html)?;
    window_of(session, opener)
}

fn is_red(picture: &Picture) -> bool {
    picture.color(picture.width / 2, picture.height / 2) == [255, 0, 0]
}

fn gone_to(tab: TabId) -> impl Fn(&EngineEvent) -> Option<String> {
    move |event| match event {
        EngineEvent::Navigated { tab: of, url, .. } if *of == tab => Some(url.clone()),
        _ => None,
    }
}

/// The tab bears the address the window was opened for, and nothing came from there yet. Chromium
/// paints nothing meanwhile: we count on it.
fn what_an_opener_draws_in_a_window_does_not_show_under_the_awaited_address(
    session: &mut Session,
) -> Outcome {
    let silent = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
    let address = silent.local_addr().map_err(|error| error.to_string())?;
    let forgery = "setInterval(() => { w.document.body.innerHTML = Math.random();
        w.document.body.style.background = 'red'; w.document.title = 'drawn' }, 50)";
    let window = forge(session, "/draws", &format!("http://{address}/"), forgery)?;
    session.title(window, "drawn")?;
    session.never("another address", gone_to(window))?;
    let mut pictures = session.pictures.0.iter();
    let forged = pictures.any(|picture| picture.tab == window && is_red(picture));
    ensure!(!forged, "it shows");
    Ok(())
}

/// The error is told about the address, and nobody can write over it.
fn a_window_whose_server_is_out_of_reach_keeps_its_address(session: &mut Session) -> Outcome {
    let closed = TcpListener::bind("127.0.0.1:0").and_then(|listener| listener.local_addr());
    let url = format!("http://{}/", closed.map_err(|error| error.to_string())?);
    let window = forge(session, "/out-of-reach", &url, "")?;
    session.wait("a failure and its end", |session| {
        let mut events = session.events.iter();
        let failed = |event: &EngineEvent| matches!(event, EngineEvent::LoadFailed { tab, .. } if *tab == window);
        let over = |event: &EngineEvent| matches!(event, EngineEvent::LoadingChanged { tab, loading: false, .. } if *tab == window);
        (events.any(failed) && events.any(over)).then_some(())
    })?;
    session.never("another address", gone_to(window))
}

fn a_window_written_by_its_opener_does_not_bear_the_address_it_was_opened_for(
    session: &mut Session,
) -> Outcome {
    let silent = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
    let address = silent.local_addr().map_err(|error| error.to_string())?;
    let nothing = session.publish("/nothing", Response::html("").status("204 No Content"));
    let write = "w.document.write('<body bgcolor=red>')";
    let later = format!("setTimeout(() => {write}, 100)");
    // Writing gives up on the document that was awaited; the second server never sends one.
    for (path, url, forgery) in [
        ("/writes", format!("http://{address}/"), write),
        ("/writes-later", nothing, later.as_str()),
    ] {
        let window = forge(session, path, &url, forgery)?;
        let gone = session.event("another address", gone_to(window))?;
        ensure!(gone == "about:blank", "{path}: says it is at {gone}");
        session.picture(window, "what the opener wrote", is_red)?;
    }
    Ok(())
}

/// Shows a page made of a frame from another site, and gives the origin of the frame.
fn framed(session: &mut Session, path: &str, link: &str) -> Result<(TabId, String), String> {
    let ready = "<script>onload = () => requestAnimationFrame(() => requestAnimationFrame(
        () => top.postMessage('ready', '*')))</script>";
    let inside = format!("<a {link} style='{EVERYWHERE}'>a</a>{ready}");
    let widget = format!("{path}-widget");
    session.server.page(&widget, &inside);
    let address = session.server.address("widget.test", &widget);
    let html = format!(
        "<script>onmessage = event => document.title = event.data</script>
        <iframe src='{address}' style='{EVERYWHERE}'></iframe>"
    );
    let tab = session.show(path, &html)?;
    session.title(tab, "ready")?;
    session.reach_link(tab, 50.0, 50.0)?;
    let origin = address.trim_end_matches(&widget).to_owned();
    Ok((tab, origin))
}

/// Who leads to another application, over which tab.
fn leads_away(session: &mut Session, to: &str) -> Result<(TabId, Option<String>), String> {
    let (tab, url, origin) = session.event("an external address", |event| match event {
        EngineEvent::ExternalProtocol {
            tab, url, origin, ..
        } => Some((*tab, url.clone(), origin.clone())),
        _ => None,
    })?;
    ensure!(url == to, "leads to {url}");
    Ok((tab, origin))
}

fn a_frame_that_leads_to_another_application_is_named(session: &mut Session) -> Outcome {
    let (tab, widget) = framed(session, "/leads", "href='meet:frame'")?;
    session.click(tab, 50.0, 50.0);
    let asked = leads_away(session, "meet:frame")?;
    ensure!(asked == (tab, Some(widget)), "asked by {asked:?}");
    Ok(())
}

fn a_frame_cannot_speak_for_the_page_when_it_leads_the_page_away(session: &mut Session) -> Outcome {
    let (tab, widget) = framed(session, "/leads-top", "target=_top href='meet:top'")?;
    session.click(tab, 50.0, 50.0);
    let asked = leads_away(session, "meet:top")?;
    ensure!(asked == (tab, Some(widget)), "asked by {asked:?}");
    let (tab, widget) = framed(session, "/leads-new", "target=_blank href='meet:new'")?;
    session.click(tab, 50.0, 50.0);
    let asked = leads_away(session, "meet:new")?;
    ensure!(asked == (tab, Some(widget)), "asked by {asked:?}");
    Ok(())
}

fn a_window_does_not_answer_for_what_its_opener_does_with_it(session: &mut Session) -> Outcome {
    session.server.page("/trusted", "<title>trusted</title>");
    let trusted = session.server.address("trusted.test", "/trusted");
    let html = format!(
        "<button style='{EVERYWHERE}' onclick=\"if (window.w) w.location = 'meet:opener';
        else w = window.open('{trusted}')\">b</button>"
    );
    let tab = session.show("/opener", &html)?;
    let window = window_of(session, tab)?;
    session.title(window, "trusted")?;
    session.click(tab, 50.0, 50.0);
    let asked = leads_away(session, "meet:opener")?;
    let opener = session.server.origin();
    ensure!(asked == (window, Some(opener)), "asked by {asked:?}");
    Ok(())
}

fn a_server_that_leads_to_another_application_is_named(session: &mut Session) -> Outcome {
    session.publish("/signed-in", Response::redirect("meet:server"));
    let url = session.server.address("login.test", "/signed-in");
    let html = format!("<a href='{url}' style='{EVERYWHERE}'>a</a>");
    let tab = session.show("/signs-in", &html)?;
    session.click(tab, 50.0, 50.0);
    let asked = leads_away(session, "meet:server")?;
    let server = url.trim_end_matches("/signed-in").to_owned();
    ensure!(asked == (tab, Some(server)), "asked by {asked:?}");
    Ok(())
}

fn a_page_stays_after_leading_to_another_application(session: &mut Session) -> Outcome {
    let html = format!(
        "<a href='meet:page' style='{EVERYWHERE}'>a</a>
        <script>onfocus = () => document.title = 'still here'</script>"
    );
    let tab = session.show("/stays", &html)?;
    session.click(tab, 50.0, 50.0);
    let asked = leads_away(session, "meet:page")?;
    let page = session.server.origin();
    ensure!(asked == (tab, Some(page)), "asked by {asked:?}");
    session.never("a failure, a visit or a second question", |event| {
        matches!(
            event,
            EngineEvent::LoadFailed { .. }
                | EngineEvent::Navigated { .. }
                | EngineEvent::ExternalProtocol { .. }
        )
        .then_some(())
    })?;
    for focused in [false, true] {
        session.request(EngineRequest::Focus { tab, focused });
    }
    session.title(tab, "still here")
}

fn what_asks_for_a_password_inside_a_page_is_told_from_the_page(session: &mut Session) -> Outcome {
    let asked = |event: &EngineEvent| match event {
        EngineEvent::AuthenticationAsked { url, embedded, .. } => Some((url.clone(), *embedded)),
        _ => None,
    };
    let vault = || Response::html("x").behind("YWRhOmxvdmVsYWNl");
    for path in ["/vault-in", "/vault-away"] {
        session.publish(path, vault());
    }
    let inside = session.server.address("vault.test", "/vault-in");
    session.show_at_once("/contains", &format!("<iframe src='{inside}'></iframe>"));
    let question = session.event("a question", asked)?;
    ensure!(question == (inside, true), "asked by {question:?}");
    // The page on screen is still the one with the link.
    let away = session.server.address("vault.test", "/vault-away");
    let html = format!("<a href='{away}#part' style='{EVERYWHERE}'>a</a>");
    let tab = session.show("/links-away", &html)?;
    session.click(tab, 50.0, 50.0);
    let (url, embedded) = session.event("a question", asked)?;
    ensure!(
        url.starts_with(&away) && !embedded,
        "asked by {url} {embedded}"
    );
    Ok(())
}

/// A question about a certificate names an address the user never typed: nobody could answer.
fn a_false_certificate_inside_a_page_is_refused_without_a_question(
    session: &mut Session,
) -> Outcome {
    session.server.page("/unproven", "x");
    let url = session.server.encrypted_address("/unproven");
    let html =
        format!("<title>waits</title><img src='{url}' onerror=\"document.title = 'refused'\">");
    let tab = session.show_at_once("/contains-unproven", &html);
    session.title(tab, "refused")?;
    let html = format!("<iframe src='{url}' onload=\"document.title = 'over'\"></iframe>");
    let tab = session.show_at_once("/frames-unproven", &html);
    session.title(tab, "over")?;
    let asked = |event: &EngineEvent| matches!(event, EngineEvent::CertificateRejected { .. });
    ensure!(!session.events.iter().any(asked), "the user was asked");
    Ok(())
}

fn a_page_cannot_drown_the_answer_it_proposes(session: &mut Session) -> Outcome {
    let html = "<script>onload = () => setTimeout(() => prompt('?', 'x'.repeat(1e6)), 0)</script>";
    session.show_at_once("/drowns", html);
    let proposed = session.event("a dialog", |event| match event {
        EngineEvent::DialogAsked { default_text, .. } => Some(default_text.len()),
        _ => None,
    })?;
    ensure!(proposed <= 4096, "{proposed} letters to lay out");
    Ok(())
}
