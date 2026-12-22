//! Links that lead out of the site a page is kept on.

use super::checks;
use crate::server::Response;
use crate::session::{Outcome, Session, ensure};
use solstice_application::ports::engine::{Button, EngineEvent, EngineRequest, Modifiers};
use solstice_domain::ids::TabId;
use solstice_domain::page::Disposition;

checks![
    a_link_to_another_site_is_offered_as_a_preview,
    a_link_out_of_a_kept_page_is_offered_wherever_its_click_is_stopped,
    a_link_of_the_same_site_replaces_the_page,
    a_link_the_page_deals_with_is_left_to_it,
    a_link_that_is_being_written_is_not_followed,
    a_frame_cannot_take_a_kept_page_away,
    going_elsewhere_without_a_link_replaces_a_kept_page,
    signing_in_elsewhere_replaces_a_kept_page,
    a_page_already_elsewhere_moves_freely,
    a_page_that_is_no_longer_kept_moves_freely,
    a_click_with_a_modifier_keeps_its_meaning_on_a_kept_page,
];

const EVERYWHERE: &str = "position:fixed;inset:0";
const HOME: &str = "app.home.test";

/// Shows `html` on the site the page is then kept on.
fn keep(session: &mut Session, path: &str, html: &str) -> Result<TabId, String> {
    session.prepare(path, html);
    let url = session.server.address(HOME, path);
    let tab = session.open(&url);
    let site = Some("home.test".to_owned());
    session.request(EngineRequest::KeepOnSite { tab, site });
    session.on_screen(tab, path)?;
    Ok(tab)
}

/// The address of a page of another site.
fn away(session: &mut Session, path: &str) -> String {
    session.server.page(path, "<title>away</title>");
    session.server.address("away.test", path)
}

fn link(url: &str) -> String {
    format!("<a id=a href='{url}' style='{EVERYWHERE}'>a</a>")
}

fn offered(session: &mut Session) -> Result<(String, Disposition, bool), String> {
    session.event("a page to open", |event| match event {
        EngineEvent::OpenRequested {
            url,
            disposition,
            user_gesture,
            ..
        } => Some((url.clone(), *disposition, *user_gesture)),
        _ => None,
    })
}

fn is_previewed(session: &mut Session, url: &str) -> Outcome {
    let (opened, disposition, gesture) = offered(session)?;
    ensure!(opened == url, "opens {opened}");
    ensure!(disposition == Disposition::Preview, "as {disposition:?}");
    ensure!(gesture, "a click is a gesture");
    session.never("a visit", |event| {
        matches!(event, EngineEvent::Navigated { .. }).then_some(())
    })
}

/// Nothing is offered, and the page goes to `url`.
fn is_replaced(session: &mut Session, tab: TabId, url: &str) -> Outcome {
    session.wait(&format!("a visit of {url}"), |session| {
        session
            .events
            .iter()
            .any(|event| matches!(event, EngineEvent::Navigated { tab: t, url: u, .. } if *t == tab && u == url))
            .then_some(())
    })?;
    session.never("an offer", |event| {
        matches!(event, EngineEvent::OpenRequested { .. }).then_some(())
    })?;
    session.events.clear();
    Ok(())
}

fn a_link_to_another_site_is_offered_as_a_preview(session: &mut Session) -> Outcome {
    let url = away(session, "/article");
    let tab = keep(session, "/kept", &link(&url))?;
    session.click(tab, 50.0, 50.0);
    is_previewed(session, &url)?;
    // With the keyboard, and in a way the site asked for.
    let html = format!(
        "<title>blank</title><base target=_blank>{}
        <script>a.focus()</script>",
        link(&url)
    );
    session.prepare("/kept-blank", &html);
    session.request(EngineRequest::Navigate {
        tab,
        url: session.server.address(HOME, "/kept-blank"),
    });
    session.on_screen(tab, "/kept-blank")?;
    session.press(tab, 0x0d, Some("\r"), Modifiers::default());
    is_previewed(session, &url)
}

fn a_link_out_of_a_kept_page_is_offered_wherever_its_click_is_stopped(
    session: &mut Session,
) -> Outcome {
    let url = away(session, "/stopped");
    let html = format!(
        "<div onclick='event.stopPropagation()'>
            <a href='{url}' style='{EVERYWHERE}'><b id=b>a</b></a></div>
        <script>b.onclick = event => event.stopPropagation()</script>"
    );
    let tab = keep(session, "/kept-stops", &html)?;
    session.click(tab, 12.0, 12.0);
    is_previewed(session, &url)?;
    session.click(tab, 300.0, 300.0);
    is_previewed(session, &url)
}

fn a_link_of_the_same_site_replaces_the_page(session: &mut Session) -> Outcome {
    session.server.page("/sibling", "<title>sibling</title>");
    let url = session.server.address("other.home.test", "/sibling");
    let tab = keep(session, "/kept-same", &link(&url))?;
    session.events.clear();
    session.click(tab, 50.0, 50.0);
    is_replaced(session, tab, &url)
}

fn a_link_the_page_deals_with_is_left_to_it(session: &mut Session) -> Outcome {
    let url = away(session, "/handled");
    let html = format!(
        "{}<script>onclick = event => {{
        event.preventDefault(); document.title = 'handled' }}</script>",
        link(&url)
    );
    let tab = keep(session, "/kept-handles", &html)?;
    session.click(tab, 50.0, 50.0);
    session.title(tab, "handled")?;
    session.never("an offer or a visit", |event| {
        matches!(event, EngineEvent::OpenRequested { .. }).then_some(())
    })
}

fn a_link_that_is_being_written_is_not_followed(session: &mut Session) -> Outcome {
    let url = away(session, "/written");
    let html = format!(
        "<div contenteditable>{}</div>
        <script>onclick = () => document.title = 'cursor'</script>",
        link(&url)
    );
    let tab = keep(session, "/kept-writes", &html)?;
    session.click(tab, 50.0, 50.0);
    session.title(tab, "cursor")?;
    session.never("an offer", |event| {
        matches!(event, EngineEvent::OpenRequested { .. }).then_some(())
    })
}

/// Links inside of a frame only change that frame, unless they say otherwise.
fn a_frame_cannot_take_a_kept_page_away(session: &mut Session) -> Outcome {
    let url = away(session, "/from-frame");
    let ready = "<script>onload = () => requestAnimationFrame(() => requestAnimationFrame(
        () => top.postMessage('ready', '*')))</script>";
    let inside = format!(
        "<style>a {{ position: fixed; top: 0; width: 100px; height: 100px }}</style>
        <a href='{url}' style='left:0'>a</a>
        <a href='{url}' target=_top style='left:200px'>b</a>{ready}"
    );
    session.server.page("/widget", &inside);
    let widget = session.server.address("widget.test", "/widget");
    let html = format!(
        "<script>onmessage = event => document.title = event.data</script>
        <iframe src='{widget}' style='position:fixed;inset:0;width:100%;height:100%;border:0'>
        </iframe>"
    );
    let tab = keep(session, "/kept-frames", &html)?;
    session.title(tab, "ready")?;
    session.reach_link(tab, 250.0, 50.0)?;
    session.click(tab, 250.0, 50.0);
    is_previewed(session, &url)?;
    session.click(tab, 50.0, 50.0);
    session.wait("a visit in the frame", |session| {
        (!session.server.requests("/from-frame").is_empty()).then_some(())
    })?;
    session.never("an offer", |event| {
        matches!(event, EngineEvent::OpenRequested { .. }).then_some(())
    })
}

fn going_elsewhere_without_a_link_replaces_a_kept_page(session: &mut Session) -> Outcome {
    let url = away(session, "/reached");
    session.publish("/redirects", Response::redirect(&url));
    let button = |script: &str| format!("<button style='{EVERYWHERE}' {script}>b</button>");
    let cases = [
        (
            "/kept-script",
            button(&format!("onclick=\"location = '{url}'\"")),
        ),
        (
            "/kept-form",
            format!("<form method=post action='{url}'>{}</form>", button("")),
        ),
        ("/kept-redirect", link("/redirects")),
    ];
    for (path, html) in cases {
        let tab = keep(session, path, &html)?;
        session.events.clear();
        session.click(tab, 50.0, 50.0);
        is_replaced(session, tab, &url).map_err(|error| format!("{path}: {error}"))?;
    }
    let tab = keep(session, "/kept-moves", "<title>home</title>")?;
    session.events.clear();
    session.request(EngineRequest::Navigate {
        tab,
        url: url.clone(),
    });
    is_replaced(session, tab, &url)?;
    session.request(EngineRequest::Back { tab });
    let home = session.server.address(HOME, "/kept-moves");
    is_replaced(session, tab, &home)?;
    session.request(EngineRequest::Forward { tab });
    is_replaced(session, tab, &url)
}

/// The site expects to be found where it was left once this is over.
fn signing_in_elsewhere_replaces_a_kept_page(session: &mut Session) -> Outcome {
    let url = away(session, "/authorize");
    let url = format!("{url}?client_id=7&redirect_uri=http%3A%2F%2Fapp.home.test%2Fback");
    let tab = keep(session, "/kept-signs-in", &link(&url))?;
    session.events.clear();
    session.click(tab, 50.0, 50.0);
    is_replaced(session, tab, &url)
}

fn a_page_already_elsewhere_moves_freely(session: &mut Session) -> Outcome {
    let help = away(session, "/help-sign-in");
    let elsewhere = session.server.address("third.test", "/provider");
    session.prepare("/provider", &link(&help));
    let tab = keep(session, "/kept-leaves", "<title>home</title>")?;
    session.request(EngineRequest::Navigate {
        tab,
        url: elsewhere,
    });
    session.on_screen(tab, "/provider")?;
    session.events.clear();
    session.click(tab, 50.0, 50.0);
    is_replaced(session, tab, &help)
}

fn a_page_that_is_no_longer_kept_moves_freely(session: &mut Session) -> Outcome {
    let url = away(session, "/free");
    let tab = keep(session, "/kept-until", &link(&url))?;
    session.request(EngineRequest::KeepOnSite { tab, site: None });
    session.obeyed(tab)?;
    session.events.clear();
    session.click(tab, 50.0, 50.0);
    is_replaced(session, tab, &url)
}

fn a_click_with_a_modifier_keeps_its_meaning_on_a_kept_page(session: &mut Session) -> Outcome {
    let url = away(session, "/behind");
    let tab = keep(session, "/kept-behind", &link(&url))?;
    let control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    session.click_with(tab, 50.0, 50.0, Button::Left, control);
    let (_, disposition, _) = offered(session)?;
    ensure!(
        disposition == Disposition::BackgroundTab,
        "as {disposition:?}"
    );
    Ok(())
}
