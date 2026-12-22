//! The main video of a page, alone on the whole of it.

use super::checks;
use crate::pictures::Picture;
use crate::server::Response;
use crate::session::{Outcome, Session, ensure};
use solstice_application::ports::engine::{EngineEvent, EngineRequest, Modifiers};
use solstice_domain::geometry::Size;
use solstice_domain::ids::TabId;

checks![
    the_shape_of_a_video_is_reported,
    an_isolated_video_fills_the_page_and_leaves_no_trace,
    an_isolated_video_survives_what_the_page_does_to_it,
    a_video_that_takes_over_is_isolated_in_turn,
    a_video_that_was_there_all_along_can_take_over,
    a_video_in_a_frame_fills_the_page,
    a_page_can_be_isolated_before_it_has_a_video,
];

/// Twenty seconds of red, 320 by 180.
const VIDEO: &[u8] = include_bytes!("../fixtures/red.webm");

/// What a site does around its player, and what makes it hard to get out of: a box that clips,
/// one that moves what is inside of it, rules that insist.
const PLAYER: &str = "<style>
        body { margin: 0; background: rgb(0, 0, 255) }
        #box { transform: translate(300px, 200px); overflow: hidden; width: 160px; height: 90px;
            position: relative; z-index: 1; opacity: 0.9 }
        #box video { width: 160px !important; max-height: 90px !important; border: 1px solid }
        #cover { position: fixed; inset: 0; z-index: 9999 }
    </style>
    <title>player</title><div id=box><video id=v src='/red.webm' style='height: 90px'></video></div>
    <div id=cover></div><div style='height: 3000px'></div>
    <script>onclick = () => v.play()</script>";

/// Everything a page could notice about its video.
const DESCRIBE: &str = "<script>window.describe = () => [v.outerHTML,
    getComputedStyle(v).position, v.offsetWidth, v.getBoundingClientRect().x,
    document.adoptedStyleSheets.length, innerWidth, document.documentElement.clientWidth].join()
    </script>";

fn publish(session: &mut Session) {
    session.publish("/red.webm", Response::of("video/webm", VIDEO));
}

fn play(session: &mut Session, tab: TabId) -> Outcome {
    // Pages may not make noise before the user touches them.
    session.click(tab, 700.0, 20.0);
    plays(session, tab)
}

fn plays(session: &mut Session, tab: TabId) -> Outcome {
    session.event("a video that plays", |event| match event {
        EngineEvent::MediaChanged {
            tab: t,
            media: Some(media),
        } if *t == tab && media.playing && media.has_video => Some(()),
        _ => None,
    })
}

fn isolate(session: &mut Session, tab: TabId, isolated: bool) {
    session.request(EngineRequest::IsolateVideo { tab, isolated });
}

fn is_red([red, green, blue]: [u8; 3]) -> bool {
    red > 200 && green < 60 && blue < 60
}

fn is_blue(color: [u8; 3]) -> bool {
    color == [0, 0, 255]
}

/// A video twice as wide as 16:9 leaves bands, but reaches both sides.
fn filled(picture: &Picture) -> bool {
    let (right, middle, bottom) = (picture.width - 3, picture.height / 2, picture.height - 3);
    is_red(picture.color(2, middle))
        && is_red(picture.color(right, middle))
        && picture.color(2, 2) == [0; 3]
        && picture.color(right, bottom) == [0; 3]
}

fn page_is_back(picture: &Picture) -> bool {
    is_blue(picture.color(2, 2)) && is_blue(picture.color(2, 300))
}

fn the_shape_of_a_video_is_reported(session: &mut Session) -> Outcome {
    publish(session);
    let tab = session.show("/shape", PLAYER)?;
    session.click(tab, 700.0, 20.0);
    let ratio = session.event("the shape of the video", |event| match event {
        EngineEvent::MediaChanged {
            media: Some(media), ..
        } => media.aspect_ratio,
        _ => None,
    })?;
    let is_wide = (ratio - 16.0 / 9.0).abs() < 0.001;
    ensure!(is_wide, "a ratio of {ratio}");
    Ok(())
}

fn an_isolated_video_fills_the_page_and_leaves_no_trace(session: &mut Session) -> Outcome {
    publish(session);
    let html = format!("{PLAYER}{DESCRIBE}<script>
        onkeydown = event => document.title = `${{event.key}} ${{describe()}} ${{scrollY}}`</script>");
    let tab = session.show("/isolated", &html)?;
    play(session, tab)?;
    session.press(tab, 0x41, Some("a"), Modifiers::default());
    let before = session.report(tab, "a ")?;
    isolate(session, tab, true);
    session.picture(tab, "nothing but the video", filled)?;
    isolate(session, tab, false);
    session.picture(tab, "the page as it was", page_is_back)?;
    session.press(tab, 0x42, Some("b"), Modifiers::default());
    let after = session.report(tab, "b ")?;
    ensure!(before == after, "the page was {before}\n    and is {after}");
    Ok(())
}

fn an_isolated_video_survives_what_the_page_does_to_it(session: &mut Session) -> Outcome {
    publish(session);
    // On a small page, this player moves its video elsewhere and gives it another size.
    let html = format!(
        "{PLAYER}<div id=small style='display:contents'></div><script>
        onresize = () => {{
            small.append(v);
            v.style.cssText = 'position: absolute; width: 20px; height: 20px; top: 0; left: 0';
            document.adoptedStyleSheets = [];
            v.play();
            document.title = `moved at ${{innerWidth}}`;
        }}</script>"
    );
    let tab = session.show("/survives", &html)?;
    play(session, tab)?;
    isolate(session, tab, true);
    session.picture(tab, "nothing but the video", filled)?;
    session.request(EngineRequest::Resize {
        tab,
        size: Size::new(320.0, 240.0),
        scale: 1.0,
    });
    session.title(tab, "moved at 320")?;
    session.picture(tab, "the video on the small page", |picture| {
        picture.width == 320 && filled(picture)
    })?;
    isolate(session, tab, false);
    session.picture(tab, "the page with its own layout", |picture| {
        is_blue(picture.color(2, 200)) && is_red(picture.color(10, 9))
    })
}

fn a_video_that_takes_over_is_isolated_in_turn(session: &mut Session) -> Outcome {
    publish(session);
    let html = format!(
        "{PLAYER}<video id=w src='/red.webm' style='width:20px'></video><script>
        onclick = () => v.paused ? v.play() : 0;
        v.onplaying = () => setTimeout(() => {{ v.remove(); w.play() }}, 300);
        w.onplaying = () => document.title = 'second'</script>"
    );
    let tab = session.show("/takes-over", &html)?;
    play(session, tab)?;
    isolate(session, tab, true);
    session.title(tab, "second")?;
    session.picture(tab, "the second video", filled)
}

/// Nothing changes in the document of such a page, only what plays.
fn a_video_that_was_there_all_along_can_take_over(session: &mut Session) -> Outcome {
    publish(session);
    let html = format!(
        "{PLAYER}<video id=w src='/red.webm' style='width:20px'></video><script>
        onkeydown = () => {{ v.pause(); w.play();
            onclick = event => document.title = `clicked on ${{event.target.id}}` }};
        w.onplaying = () => fetch('/second-plays')</script>"
    );
    let tab = session.show("/passes-over", &html)?;
    play(session, tab)?;
    isolate(session, tab, true);
    session.picture(tab, "the first video", filled)?;
    session.press(tab, 0x41, Some("a"), Modifiers::default());
    session.wait("the second video", |session| {
        (!session.server.requests("/second-plays").is_empty()).then_some(())
    })?;
    session.click(tab, 400.0, 300.0);
    session.title(tab, "clicked on w")
}

fn a_video_in_a_frame_fills_the_page(session: &mut Session) -> Outcome {
    publish(session);
    // The window does not know when a frame of a frame can be clicked.
    let framed = format!(
        "{PLAYER}<script>const twice = then =>
            requestAnimationFrame(() => requestAnimationFrame(then));
        onload = () => twice(() => top.postMessage('ready', '*'))</script>"
    );
    session.server.page("/framed-player", &framed);
    session.server.page(
        "/middle",
        "<body style='margin:0;background:lime'><iframe src='/framed-player' allow=autoplay
            style='margin:40px;width:350px;height:300px'></iframe>",
    );
    // The same site, then another one, which Chromium runs in another process.
    for (path, host) in [
        ("/holds-frame", "127.0.0.1"),
        ("/holds-stranger", "player.test"),
    ] {
        let frame = session.server.address(host, "/middle");
        let html = format!(
            "<body style='margin:0;background:blue'><iframe src='{frame}' allow=autoplay
                style='position:absolute;left:100px;top:100px;width:500px;height:400px'></iframe>
            <script>onmessage = event => document.title = event.data</script>"
        );
        let tab = session.show(path, &html)?;
        session.title(tab, "ready")?;
        session.click(tab, 160.0, 160.0);
        plays(session, tab)?;
        isolate(session, tab, true);
        session.picture(tab, &format!("the video of a frame of {host}"), filled)?;
        isolate(session, tab, false);
        session.picture(tab, "the page as it was", page_is_back)?;
        session.events.clear();
    }
    Ok(())
}

fn a_page_can_be_isolated_before_it_has_a_video(session: &mut Session) -> Outcome {
    publish(session);
    let tab = session.show("/no-video-yet", "<title>nothing</title>")?;
    isolate(session, tab, true);
    let url = session.prepare("/video-now", PLAYER);
    session.request(EngineRequest::Navigate { tab, url });
    session.on_screen(tab, "/video-now")?;
    play(session, tab)?;
    session.picture(tab, "nothing but the video", filled)
}
