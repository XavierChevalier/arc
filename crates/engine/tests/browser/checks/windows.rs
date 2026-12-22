use super::checks;
use crate::session::{Outcome, STORAGE, Session, ensure};
use solstice_application::ports::engine::{Button, EngineEvent, EngineRequest, Modifiers};
use solstice_domain::ids::TabId;
use solstice_domain::page::Disposition;

checks![
    each_way_to_follow_a_link_has_its_disposition,
    a_window_opened_by_a_script_says_if_the_user_wanted_it,
    an_opened_page_can_talk_to_its_opener,
    an_opened_page_nobody_wants_is_forgotten,
    a_page_the_user_opened_cannot_close_itself,
    closing_a_page_is_reported_once,
    unsaved_changes_are_asked_about,
    a_page_closed_by_force_does_not_wait_for_its_answer,
    leaving_an_unsaved_page_can_be_refused,
    developer_tools_open_in_a_tab_and_close_with_their_page,
];

fn opened(session: &mut Session) -> Result<(String, Disposition, bool), String> {
    session.event("something to open", |event| match event {
        EngineEvent::OpenRequested {
            url,
            disposition,
            user_gesture,
            ..
        } => Some((url.clone(), *disposition, *user_gesture)),
        _ => None,
    })
}

fn each_way_to_follow_a_link_has_its_disposition(session: &mut Session) -> Outcome {
    session.server.page("/linked", "<title>linked</title>");
    let html =
        "<a href='/linked' style='position:fixed;left:0;top:0;width:100px;height:100px'>a</a>
        <a href='/linked' target=_blank rel=noopener
            style='position:fixed;left:200px;top:0;width:100px;height:100px'>b</a>";
    let tab = session.show("/links", html)?;
    let none = Modifiers::default();
    let control = Modifiers {
        control: true,
        ..none
    };
    let shift = Modifiers {
        shift: true,
        ..none
    };
    let both = Modifiers {
        control: true,
        ..shift
    };
    let cases = [
        (50.0, Button::Middle, none, Disposition::BackgroundTab),
        (50.0, Button::Left, control, Disposition::BackgroundTab),
        (50.0, Button::Left, both, Disposition::NewTab),
        (50.0, Button::Left, shift, Disposition::Preview),
        (250.0, Button::Left, none, Disposition::NewTab),
    ];
    for (x, button, modifiers, expected) in cases {
        session.click_with(tab, x, 50.0, button, modifiers);
        let (url, disposition, gesture) =
            opened(session).map_err(|error| format!("{expected:?}: {error}"))?;
        ensure!(url.ends_with("/linked"), "opens {url}");
        ensure!(
            disposition == expected,
            "{button:?} {modifiers:?} gave {disposition:?}"
        );
        ensure!(gesture, "a click is a gesture");
    }
    session.never("a visit", |event| {
        matches!(event, EngineEvent::Navigated { .. }).then_some(())
    })
}

fn a_window_opened_by_a_script_says_if_the_user_wanted_it(session: &mut Session) -> Outcome {
    let html = "<script>onmousemove = () => {
            onmousemove = null; document.title = `got ${open('/advert')}` };</script>
        <style>button { position: fixed; top: 0; width: 100px; height: 100px }</style>
        <button style='left:0' onclick=\"window.open('/wanted', '', 'width=300,height=300')\">b</button>
        <button style='left:200px' onclick=\"window.open('/plain')\">c</button>";
    let tab = session.show("/script-window", html)?;
    session.point_at(tab, 300.0, 300.0);
    let (url, _, gesture) = opened(session)?;
    ensure!(
        url.ends_with("/advert") && !gesture,
        "{url} with a gesture: {gesture}"
    );
    session.title(tab, "got null")?;
    ensure!(
        session.server.requests("/advert").is_empty(),
        "an advertisement was loaded"
    );
    session.click(tab, 50.0, 50.0);
    let (url, disposition, gesture) = opened(session)?;
    ensure!(
        url.ends_with("/wanted") && gesture,
        "{url} with a gesture: {gesture}"
    );
    ensure!(
        disposition == Disposition::MiniWindow,
        "a small window is {disposition:?}"
    );
    session.click(tab, 250.0, 50.0);
    let (_, disposition, _) = opened(session)?;
    ensure!(
        disposition == Disposition::NewTab,
        "a window without a size is {disposition:?}"
    );
    Ok(())
}

const OPENER: &str = "<button style='position:fixed;left:0;top:0;width:100px;height:100px'
    onclick=\"window.other = window.open('/sign-in')\">sign in</button>
    <script>onmessage = event => { document.title = event.data; other.close(); }</script>";

/// Clicks on a page that opens a second one. Gives the opener and the address to open.
fn sign_in(session: &mut Session, path: &str) -> Result<(TabId, String), String> {
    let html = "<title>sign in</title><script>opener.postMessage('signed in', '*')</script>";
    session.server.page("/sign-in", html);
    let tab = session.show(path, OPENER)?;
    session.click(tab, 50.0, 50.0);
    let (url, _, _) = opened(session)?;
    Ok((tab, url))
}

fn an_opened_page_can_talk_to_its_opener(session: &mut Session) -> Outcome {
    let (opener, url) = sign_in(session, "/opener")?;
    let popup = session.new_tab();
    session.request(EngineRequest::Open {
        tab: popup,
        url,
        storage: STORAGE,
    });
    session.title(popup, "sign in")?;
    session.title(opener, "signed in")?;
    session.event("the wish to be closed", |event| {
        matches!(event, EngineEvent::ClosedByPage { tab } if *tab == popup).then_some(())
    })?;
    session.request(EngineRequest::Close { tab: popup });
    closed(session, popup)
}

fn an_opened_page_nobody_wants_is_forgotten(session: &mut Session) -> Outcome {
    let (tab, _) = sign_in(session, "/opener-alone")?;
    session.title(tab, "signed in")?;
    session.never(
        "a report about the page nobody wants",
        |event| match event {
            EngineEvent::ClosedByPage { .. } | EngineEvent::Closed { .. } => Some(()),
            _ => None,
        },
    )
}

fn closed(session: &mut Session, tab: TabId) -> Outcome {
    session.event("the page to be gone", |event| {
        matches!(event, EngineEvent::Closed { tab: t } if *t == tab).then_some(())
    })
}

fn a_page_the_user_opened_cannot_close_itself(session: &mut Session) -> Outcome {
    let tab = session.show("/closing", "<title>closing</title>")?;
    let url = session.server.page("/bye", "<script>close()</script>");
    session.request(EngineRequest::Navigate { tab, url });
    session.never("a wish to be closed", |event| {
        matches!(event, EngineEvent::ClosedByPage { .. }).then_some(())
    })
}

fn closing_a_page_is_reported_once(session: &mut Session) -> Outcome {
    let tab = session.show("/close", "<title>close</title>")?;
    session.request(EngineRequest::Close { tab });
    closed(session, tab)?;
    session.request(EngineRequest::Close { tab });
    session.never("another event", |event| {
        (!matches!(event, EngineEvent::FaviconChanged { .. })).then_some(())
    })?;
    let url = session.server.address("127.0.0.1", "/close");
    let early = session.new_tab();
    session.request(EngineRequest::Open {
        tab: early,
        url,
        storage: STORAGE,
    });
    session.request(EngineRequest::Close { tab: early });
    closed(session, early)
}

const UNSAVED: &str = "<title>unsaved</title><button style='position:fixed;inset:0'>b</button>
    <script>onbeforeunload = event => event.preventDefault();
    onclick = () => document.title = 'edited'</script>";

fn leaving(
    session: &mut Session,
) -> Result<solstice_application::ports::engine::RequestId, String> {
    session.event("a question", |event| match event {
        EngineEvent::LeavePageAsked { request, .. } => Some(*request),
        _ => None,
    })
}

fn unsaved_changes_are_asked_about(session: &mut Session) -> Outcome {
    let tab = session.show("/unsaved", UNSAVED)?;
    session.click(tab, 50.0, 50.0);
    session.title(tab, "edited")?;
    session.request(EngineRequest::Close { tab });
    let request = leaving(session)?;
    session.request(EngineRequest::AnswerLeavePage {
        request,
        leave: false,
    });
    session.never("the end of the page", |event| {
        matches!(event, EngineEvent::Closed { .. }).then_some(())
    })?;
    session.request(EngineRequest::Close { tab });
    let request = leaving(session)?;
    session.request(EngineRequest::AnswerLeavePage {
        request,
        leave: true,
    });
    closed(session, tab)
}

fn a_page_closed_by_force_does_not_wait_for_its_answer(session: &mut Session) -> Outcome {
    let tab = session.show("/unsaved-forced", UNSAVED)?;
    session.click(tab, 50.0, 50.0);
    session.title(tab, "edited")?;
    session.request(EngineRequest::Close { tab });
    leaving(session)?;
    session.request(EngineRequest::Close { tab });
    closed(session, tab)
}

fn leaving_an_unsaved_page_can_be_refused(session: &mut Session) -> Outcome {
    let tab = session.show("/unsaved-visit", UNSAVED)?;
    session.click(tab, 50.0, 50.0);
    session.title(tab, "edited")?;
    let url = session
        .server
        .page("/elsewhere", "<title>elsewhere</title>");
    session.request(EngineRequest::Navigate {
        tab,
        url: url.clone(),
    });
    let request = leaving(session)?;
    session.request(EngineRequest::AnswerLeavePage {
        request,
        leave: false,
    });
    session.never("a visit", |event| {
        matches!(event, EngineEvent::TitleChanged { title, .. } if title == "elsewhere")
            .then_some(())
    })?;
    session.request(EngineRequest::Navigate { tab, url });
    let request = leaving(session)?;
    session.request(EngineRequest::AnswerLeavePage {
        request,
        leave: true,
    });
    session.title(tab, "elsewhere")
}

fn developer_tools_open_in_a_tab_and_close_with_their_page(session: &mut Session) -> Outcome {
    let tab = session.show("/inspected", "<title>inspected</title>")?;
    session.request(EngineRequest::ToggleDevTools { tab });
    let (url, disposition, _) = opened(session)?;
    ensure!(
        disposition == Disposition::Split,
        "opens as {disposition:?}"
    );
    let tools = session.open(&url);
    session.picture(tools, "the developer tools", |picture| picture.width == 800)?;
    // They only learn the address of the page from the page itself.
    session.event("tools connected to the page", |event| match event {
        EngineEvent::TitleChanged { tab: t, title } if *t == tools => {
            title.ends_with("/inspected").then_some(())
        }
        _ => None,
    })?;
    session.request(EngineRequest::ToggleDevTools { tab });
    closed(session, tools)?;
    session.request(EngineRequest::ToggleDevTools { tab });
    let (url, _, _) = opened(session)?;
    let tools = session.open(&url);
    session.picture(tools, "the developer tools again", |picture| {
        picture.width == 800
    })?;
    session.request(EngineRequest::Close { tab });
    closed(session, tab)?;
    // The order of the two is not important, so look at what is left.
    session.wait("the tools to be gone", |session| {
        session.request(EngineRequest::Close { tab: tools });
        session
            .events
            .iter()
            .any(|event| matches!(event, EngineEvent::Closed { tab } if *tab == tools))
            .then_some(())
    })
}
