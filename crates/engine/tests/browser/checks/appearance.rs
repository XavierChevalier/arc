//! What a page is told about the way it is shown, and what it says about what is under the pointer.

use super::checks;
use crate::session::{Outcome, STORAGE, Session, ensure};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_domain::ids::TabId;

checks![
    a_page_opened_in_the_dark_starts_dark,
    pages_are_light_unless_told_otherwise,
    a_page_follows_the_colour_scheme_and_keeps_it_elsewhere,
    frames_follow_the_colour_scheme_of_the_page,
    a_page_opened_by_a_dark_one_starts_dark,
    the_help_text_of_what_is_pointed_at_is_reported,
];

/// Says which scheme the first script saw, then each change.
const SCHEME: &str = "<script>
    const dark = matchMedia('(prefers-color-scheme: dark)');
    const say = when => document.title =
        `${when} ${location.hostname} ${dark.matches ? 'dark' : 'light'}`;
    say('starts'); dark.onchange = () => say('turns')</script>";

fn set(session: &mut Session, tab: TabId, dark: bool) {
    session.request(EngineRequest::SetColorScheme { tab, dark });
}

fn starts(session: &mut Session, tab: TabId, expected: &str) -> Outcome {
    starts_at(session, tab, "127.0.0.1", expected)
}

fn starts_at(session: &mut Session, tab: TabId, host: &str, expected: &str) -> Outcome {
    let scheme = session.report(tab, &format!("starts {host} "))?;
    ensure!(scheme == expected, "the page of {host} started {scheme}");
    Ok(())
}

fn a_page_opened_in_the_dark_starts_dark(session: &mut Session) -> Outcome {
    let url = session.server.page("/dark", SCHEME);
    // Whether the first script is late or early must not depend on luck.
    for _ in 0..5 {
        let tab = session.open(&url);
        set(session, tab, true);
        starts(session, tab, "dark")?;
    }
    Ok(())
}

fn pages_are_light_unless_told_otherwise(session: &mut Session) -> Outcome {
    let url = session.server.page("/light", SCHEME);
    let tab = session.open(&url);
    starts(session, tab, "light")
}

fn a_page_follows_the_colour_scheme_and_keeps_it_elsewhere(session: &mut Session) -> Outcome {
    let tab = session.show("/turns", SCHEME)?;
    set(session, tab, true);
    session.title(tab, "turns 127.0.0.1 dark")?;
    session.events.clear();
    // Other sites, which live in other processes, then back to the first one.
    session.server.page("/next", SCHEME);
    for host in ["one.test", "two.test", "127.0.0.1"] {
        let url = session.server.address(host, "/next");
        session.request(EngineRequest::Navigate { tab, url });
        starts_at(session, tab, host, "dark")?;
    }
    set(session, tab, false);
    session.title(tab, "turns 127.0.0.1 light")
}

fn frames_follow_the_colour_scheme_of_the_page(session: &mut Session) -> Outcome {
    let frame = format!(
        "{SCHEME}<script>
        const tell = () => top.postMessage(`${{name}} ${{dark.matches}}`, '*');
        dark.addEventListener('change', tell); tell()</script>"
    );
    session.server.page("/scheme-frame", &frame);
    let near = session.server.address("127.0.0.1", "/scheme-frame");
    let far = session.server.address("frame.test", "/scheme-frame");
    let html = format!(
        "<script>const heard = {{}};
            onmessage = ({{ data }}) => {{ const [name, dark] = data.split(' ');
                heard[name] = dark; document.title = `heard ${{heard.near}} ${{heard.far}}` }}
        </script><iframe name=near src='{near}'></iframe><iframe name=far src='{far}'></iframe>"
    );
    let url = session.server.page("/scheme-frames", &html);
    let tab = session.open(&url);
    set(session, tab, true);
    session.title(tab, "heard true true")?;
    set(session, tab, false);
    session.title(tab, "heard false false")
}

/// Chromium starts loading such a page by itself, before the application gives it a tab.
fn a_page_opened_by_a_dark_one_starts_dark(session: &mut Session) -> Outcome {
    let tell = "<script>fetch(`/child-is?${dark.matches ? 'dark' : 'light'}`)</script>";
    let url = session
        .server
        .page("/dark-child", &format!("{SCHEME}{tell}"));
    let html = format!(
        "<button style='position:fixed;inset:0' onclick=\"window.open('{url}')\">b</button>"
    );
    let opener = session.show("/dark-opener", &html)?;
    set(session, opener, true);
    session.click(opener, 50.0, 50.0);
    session.event("a page to open", |event| {
        matches!(event, EngineEvent::OpenRequested { .. }).then_some(())
    })?;
    let scheme = session.wait("the page to start", |session| {
        let requests = session.server.requests("/child-is");
        requests.first().map(|request| request.query.clone())
    })?;
    ensure!(scheme == "dark", "the page started {scheme}");
    let tab = session.new_tab();
    session.request(EngineRequest::Open {
        tab,
        url,
        storage: STORAGE,
    });
    set(session, tab, true);
    starts(session, tab, "dark")?;
    session.never("a change of scheme", |event| {
        matches!(event, EngineEvent::TitleChanged { title, .. } if title.starts_with("turns"))
            .then_some(())
    })
}

fn the_help_text_of_what_is_pointed_at_is_reported(session: &mut Session) -> Outcome {
    let html = "<style>div { position: fixed; top: 0; width: 100px; height: 100px }</style>
        <div title='Save\n  the page' style='left:0'>a</div><div style='left:300px'>b</div>";
    let tab = session.show("/help", html)?;
    let tooltip = |session: &mut Session| {
        session.event("a help text", |event| match event {
            EngineEvent::TooltipChanged { tab: t, text } if *t == tab => Some(text.clone()),
            _ => None,
        })
    };
    session.point_at(tab, 50.0, 50.0);
    let text = tooltip(session)?;
    ensure!(text.as_deref() == Some("Save the page"), "says {text:?}");
    session.point_at(tab, 350.0, 50.0);
    let text = tooltip(session)?;
    ensure!(text.is_none(), "still says {text:?}");
    Ok(())
}
