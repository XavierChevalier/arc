use super::checks;
use crate::server::Response;
use crate::session::{Outcome, Session, ensure};
use solstice_application::ports::engine::{EngineEvent, EngineRequest, Injection};
use solstice_domain::ids::TabId;

checks![
    tweaks_style_the_page_from_the_start_and_run_when_it_is_complete,
    the_first_document_of_a_new_page_is_tweaked_in_time,
    the_first_document_of_a_page_opened_by_another_is_tweaked_in_time,
    a_page_linked_to_its_opener_is_tweaked_and_watched,
    a_frame_a_script_touched_before_it_loads_is_tweaked_and_watched,
    a_tweak_only_concerns_its_site,
    a_removed_tweak_no_longer_applies,
    a_tweak_reaches_open_pages_and_frames,
    a_strict_page_can_be_tweaked,
    pages_cannot_see_nor_forge_our_scripts,
    an_element_can_be_picked,
    an_element_without_a_name_is_told_by_its_place,
    picking_can_be_given_up,
    what_the_pointer_rests_on_is_outlined_as_soon_as_picking_starts,
];

const NOTHING: &[Injection] = &[];
const FIRST: &str =
    "<script>document.title = getComputedStyle(document.documentElement).color</script>";

fn tweak(host: &str, css: &str, script: &str) -> Injection {
    Injection {
        host: host.into(),
        css: css.into(),
        script: script.into(),
    }
}

fn set(session: &mut Session, injections: &[Injection]) {
    session.request(EngineRequest::SetInjections(injections.to_vec()));
}

fn tweaks_style_the_page_from_the_start_and_run_when_it_is_complete(
    session: &mut Session,
) -> Outcome {
    let script = "document.title += ` ${document.querySelectorAll('p').length}`;\
                  globalThis.secretOfTheTweak = 1;";
    set(
        session,
        &[tweak("127.0.0.1", "p { color: rgb(1, 2, 3) }", script)],
    );
    let html = "<p id=p>text</p><script>document.title = getComputedStyle(p).color;
        addEventListener('load', () => document.title += ` ${typeof secretOfTheTweak}`)</script>
        <p>the end</p>";
    let outcome = session
        .show("/tweaked", html)
        .and_then(|tab| session.title(tab, "rgb(1, 2, 3) 2 undefined"));
    set(session, NOTHING);
    outcome
}

/// The scripts of a new page and its first document leave at the same time: which of them wins
/// must not depend on luck.
fn the_first_document_of_a_new_page_is_tweaked_in_time(session: &mut Session) -> Outcome {
    set(
        session,
        &[tweak("127.0.0.1", "html { color: rgb(1, 2, 3) }", "")],
    );
    let url = session.server.page("/first", FIRST);
    let outcome = (0..10).try_for_each(|_| {
        let tab = session.open(&url);
        let color = session.report(tab, "rgb")?;
        ensure!(
            color == "(1, 2, 3)",
            "a page started with the color {color}"
        );
        Ok(())
    });
    set(session, NOTHING);
    outcome
}

/// Clicks on a link to `html`, and gives its page.
fn follow(session: &mut Session, relation: &str, html: &str) -> Result<TabId, String> {
    let url = session.server.page(&format!("/{relation}"), html);
    let link = format!("<a href='{url}' target=_blank rel={relation}><h1>open</h1></a>");
    let tab = session.show(&format!("/opens-{relation}"), &link)?;
    session.click(tab, 40.0, 40.0);
    session.event("a new page", |event| {
        matches!(event, EngineEvent::OpenRequested { .. }).then_some(())
    })?;
    Ok(session.open(&url))
}

/// Chromium starts loading such a page by itself.
fn the_first_document_of_a_page_opened_by_another_is_tweaked_in_time(
    session: &mut Session,
) -> Outcome {
    set(
        session,
        &[tweak("127.0.0.1", "html { color: rgb(1, 2, 3) }", "")],
    );
    let outcome = follow(session, "noopener", FIRST)
        .and_then(|page| session.report(page, "rgb"))
        .and_then(|color| {
            ensure!(color == "(1, 2, 3)", "started with the color {color}");
            Ok(())
        });
    set(session, NOTHING);
    outcome
}

/// It keeps the globals of its first, empty document, our scripts among them.
fn a_page_linked_to_its_opener_is_tweaked_and_watched(session: &mut Session) -> Outcome {
    set(
        session,
        &[tweak("127.0.0.1", "p { color: rgb(1, 2, 3) }", "")],
    );
    let html = format!("{WATCH_COLOR}<form><input type=password autofocus></form>");
    let outcome = follow(session, "opener", &html).and_then(|page| {
        session.title(page, "rgb(1, 2, 3)")?;
        session.event("a login form", |event| {
            matches!(event, EngineEvent::LoginFormFound { tab, .. } if *tab == page).then_some(())
        })
    });
    set(session, NOTHING);
    outcome
}

/// It keeps its globals too.
fn a_frame_a_script_touched_before_it_loads_is_tweaked_and_watched(
    session: &mut Session,
) -> Outcome {
    set(
        session,
        &[tweak("127.0.0.1", "p { color: rgb(1, 2, 3) }", "")],
    );
    let form = "<p id=p>text</p><form><input type=password></form><script>
        setInterval(() => parent.document.title = getComputedStyle(p).color + parent.kept, 20)
        </script>";
    session.server.page("/touched", form);
    let html = "<div id=place></div><script>
        const frame = document.createElement('iframe');
        frame.src = '/touched';
        place.append(frame);
        frame.contentWindow.mark = 1;
        frame.onload = () => window.kept = frame.contentWindow.mark;
        </script>";
    let outcome = session.show("/touches", html).and_then(|tab| {
        session.title(tab, "rgb(1, 2, 3)1")?;
        session.event("a login form", |event| {
            matches!(event, EngineEvent::LoginFormFound { .. }).then_some(())
        })
    });
    set(session, NOTHING);
    outcome
}

fn a_tweak_only_concerns_its_site(session: &mut Session) -> Outcome {
    let page = "<p id=p>text</p><script>document.title = getComputedStyle(p).color</script>";
    set(
        session,
        &[tweak("example.com", "p { color: rgb(1, 2, 3) }", "")],
    );
    let outcome = session
        .show("/untouched", page)
        .and_then(|tab| session.title(tab, "rgb(0, 0, 0)"));
    set(session, NOTHING);
    outcome
}

const WATCH_COLOR: &str = "<p id=p>text</p><script>
    setInterval(() => document.title = getComputedStyle(p).color, 20)</script>";

fn a_removed_tweak_no_longer_applies(session: &mut Session) -> Outcome {
    set(
        session,
        &[tweak("127.0.0.1", "p { color: rgb(1, 2, 3) }", "")],
    );
    let tab = session.show("/removed", WATCH_COLOR)?;
    session.title(tab, "rgb(1, 2, 3)")?;
    session.events.clear();
    set(session, NOTHING);
    session.title(tab, "rgb(0, 0, 0)")?;
    let tab = session.show("/removed-later", WATCH_COLOR)?;
    session.title(tab, "rgb(0, 0, 0)")
}

fn a_tweak_reaches_open_pages_and_frames(session: &mut Session) -> Outcome {
    let frame = session.server.page(
        "/framed",
        "<p id=p>text</p><script>
        setInterval(() => top.postMessage(getComputedStyle(p).color, '*'), 20)</script>",
    );
    // Another name of this machine is another site, in a process of its own.
    let elsewhere = frame.replace("127.0.0.1", "localhost");
    let html = format!(
        "<iframe src='{elsewhere}'></iframe><p id=p>text</p><script>
        onmessage = event => document.title = `${{event.data}} ${{getComputedStyle(p).color}}`;
        </script>"
    );
    let tab = session.show("/open", &html)?;
    session.title(tab, "rgb(0, 0, 0) rgb(0, 0, 0)")?;
    set(
        session,
        &[
            tweak("127.0.0.1", "p { color: rgb(1, 2, 3) }", ""),
            tweak("localhost", "p { color: rgb(4, 5, 6) }", ""),
        ],
    );
    let outcome = session.title(tab, "rgb(4, 5, 6) rgb(1, 2, 3)");
    set(session, NOTHING);
    outcome
}

fn a_strict_page_can_be_tweaked(session: &mut Session) -> Outcome {
    let script = "document.title = `tweaked ${getComputedStyle(document.documentElement).color}`";
    set(
        session,
        &[tweak("127.0.0.1", "html { color: rgb(1, 2, 3) }", script)],
    );
    let policy = "default-src 'none'; require-trusted-types-for 'script'";
    let page = Response::html("<p>strict</p>").with("Content-Security-Policy", policy);
    let url = session.publish("/strict", page);
    let tab = session.open(&url);
    let outcome = session.title(tab, "tweaked rgb(1, 2, 3)");
    set(session, NOTHING);
    outcome
}

/// The page looks for anything unusual around it, and shouts through what it can guess.
fn pages_cannot_see_nor_forge_our_scripts(session: &mut Session) -> Outcome {
    let html = "<iframe id=clean></iframe><input type=password><script>
        const usual = new Set(Object.getOwnPropertyNames(clean.contentWindow));
        const strange = () => Object.getOwnPropertyNames(window).filter(name =>
            !usual.has(name) && !['strange', 'usual', 'clean', 'forged', '0'].includes(name));
        const forged = JSON.stringify({ kind: 'login', username: 'mallory', password: 'x' });
        setTimeout(() => {
            for (const name of Object.getOwnPropertyNames(window))
                if (/^[wtb][0-9a-f]{32}$/.test(name)) window[name](forged);
            document.title = `strange ${strange()}|${typeof agent}|${document.adoptedStyleSheets.length}`;
        }, 150)</script>";
    let tab = session.show("/suspicious", html)?;
    let seen = session.report(tab, "strange ")?;
    ensure!(seen == "|undefined|0", "the page sees {seen}");
    session.never("a login the page made up", |event| {
        matches!(event, EngineEvent::LoginSubmitted { .. }).then_some(())
    })
}

const CARDS: &str = "<body style='margin:0'><section style='height:100px'>
    <div class='card' style='height:50px'></div>
    <div class='card advert' style='height:50px;background:#eee'></div></section>
    <script>addEventListener('click', () => document.title = 'clicked')</script>";

fn picked(session: &mut Session) -> Result<Option<String>, String> {
    session.event("an element to be picked", |event| match event {
        EngineEvent::ElementPicked { selector, .. } => Some(selector.clone()),
        _ => None,
    })
}

fn an_element_can_be_picked(session: &mut Session) -> Outcome {
    let tab = session.show("/pick", CARDS)?;
    session.request(EngineRequest::StartPicking { tab });
    session.point_at(tab, 400.0, 75.0);
    // The outline of the element is painted over it, in our colour.
    session.picture(tab, "an outline", |picture| {
        let [red, _, blue] = picture.color(400, 51);
        red > 200 && blue < 150
    })?;
    session.click(tab, 400.0, 75.0);
    let selector = picked(session)?;
    ensure!(
        selector.as_deref() == Some("div.card.advert"),
        "picked {selector:?}"
    );
    session.never("a click in the page", |event| {
        matches!(event, EngineEvent::TitleChanged { title, .. } if title == "clicked").then_some(())
    })?;
    session.click(tab, 400.0, 75.0);
    session.title(tab, "clicked")
}

/// What is hidden is hidden on the whole site: `p` alone would hide every paragraph of it.
fn an_element_without_a_name_is_told_by_its_place(session: &mut Session) -> Outcome {
    let html = "<body style='margin:0'><main><p style='margin:0;height:100px'>Only one</p></main>";
    let tab = session.show("/pick-nameless", html)?;
    session.request(EngineRequest::StartPicking { tab });
    session.point_at(tab, 400.0, 75.0);
    session.picture(tab, "an outline", |picture| picture.color(400, 50)[2] < 230)?;
    session.click(tab, 400.0, 75.0);
    let selector = picked(session)?;
    ensure!(
        selector.as_deref() == Some("body > main > p"),
        "picked {selector:?}"
    );
    Ok(())
}

fn what_the_pointer_rests_on_is_outlined_as_soon_as_picking_starts(
    session: &mut Session,
) -> Outcome {
    let html = format!("{CARDS}<script>onmousemove = () => document.title = 'over'</script>");
    let tab = session.show("/pick-at-rest", &html)?;
    session.point_at(tab, 400.0, 75.0);
    session.title(tab, "over")?;
    session.request(EngineRequest::StartPicking { tab });
    session.picture(tab, "an outline", |picture| picture.color(400, 51)[2] < 150)
}

fn picking_can_be_given_up(session: &mut Session) -> Outcome {
    let tab = session.show("/pick-nothing", CARDS)?;
    session.request(EngineRequest::StartPicking { tab });
    session.point_at(tab, 400.0, 75.0);
    session.picture(tab, "an outline", |picture| picture.color(400, 51)[2] < 150)?;
    session.press(
        tab,
        0x1b,
        None,
        solstice_application::ports::engine::Modifiers::default(),
    );
    let selector = picked(session)?;
    ensure!(selector.is_none(), "picked {selector:?}");
    session.request(EngineRequest::StartPicking { tab });
    session.request(EngineRequest::StopPicking { tab });
    session.wait("the page to be itself again", |session| {
        session.click(tab, 400.0, 75.0);
        let mut events = session.events.iter();
        events
            .any(|event| matches!(event, EngineEvent::TitleChanged { title, .. } if title == "clicked"))
            .then_some(())
    })
}
