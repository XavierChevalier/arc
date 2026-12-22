use super::checks;
use crate::pictures::Picture;
use crate::session::{Outcome, STORAGE, Session, ensure, title_of};
use solstice_application::ports::engine::{CaptureArea, EngineEvent, EngineRequest, FrameLayer};
use solstice_domain::geometry::Size;
use solstice_domain::ids::TabId;

checks![
    pictures_have_the_size_and_the_scale_asked_for,
    a_page_without_background_is_white,
    a_new_page_is_hidden_until_it_is_shown,
    a_hidden_page_stops_painting_and_comes_back,
    a_drop_down_is_painted_apart_and_goes_away,
    zoom_changes_the_size_of_things_for_one_page,
    a_capture_shows_what_is_on_screen,
    a_captured_region_follows_the_scroll,
    a_capture_can_show_the_whole_page,
    a_page_stays_still_while_the_whole_of_it_is_captured,
    a_page_keeps_its_scroll_bars_once_captured,
    pages_know_when_they_fill_the_screen,
];

const RED: &str = "<body style='background:#f00'><title>red</title>";

fn is_red(picture: &Picture) -> bool {
    picture.color(5, 5) == [255, 0, 0]
}

fn pictures_have_the_size_and_the_scale_asked_for(session: &mut Session) -> Outcome {
    let tab = session.show("/size", RED)?;
    session.picture(tab, "a red page", |picture| {
        is_red(picture) && (picture.width, picture.height) == (800, 600)
    })?;
    let size = Size::new(640.0, 480.0);
    session.request(EngineRequest::Resize {
        tab,
        size,
        scale: 2.0,
    });
    session.picture(tab, "a page twice as sharp", |picture| {
        is_red(picture) && (picture.width, picture.height) == (1280, 960)
    })
}

fn a_page_without_background_is_white(session: &mut Session) -> Outcome {
    let tab = session.show("/white", "<title>white</title>")?;
    session.picture(tab, "a white page", |picture| {
        picture.color(5, 5) == [255; 3]
    })
}

/// Tabs opened in the background would otherwise paint and work for nobody.
fn a_new_page_is_hidden_until_it_is_shown(session: &mut Session) -> Outcome {
    let html = "<body style='background:#f00'><script>
        const tell = () => document.title = document.visibilityState;
        document.onvisibilitychange = tell; onload = tell</script>";
    let url = session.server.page("/background", html);
    let tab = session.open_hidden(&url, STORAGE);
    session.title(tab, "hidden")?;
    session.never("something", |_| None::<()>)?;
    ensure!(!session.has_picture(tab), "a page nobody sees was painted");
    session.request(EngineRequest::SetVisible { tab, visible: true });
    session.title(tab, "visible")?;
    session.picture(tab, "the page", is_red)
}

fn a_hidden_page_stops_painting_and_comes_back(session: &mut Session) -> Outcome {
    let html = "<div id=d style='width:50px;height:50px'></div><script>
        setInterval(() => d.style.background = `rgb(${Math.random() * 255},0,0)`, 10);
        document.onvisibilitychange = () => document.title = document.visibilityState</script>";
    let tab = session.show("/hidden", html)?;
    session.request(EngineRequest::SetVisible {
        tab,
        visible: false,
    });
    session.title(tab, "hidden")?;
    session.forget_pictures();
    session.never("something", |_| None::<()>)?;
    ensure!(!session.has_picture(tab), "a hidden page was painted");
    session.request(EngineRequest::SetVisible { tab, visible: true });
    session.title(tab, "visible")?;
    session.picture(tab, "the page again", |_| true)
}

fn a_drop_down_is_painted_apart_and_goes_away(session: &mut Session) -> Outcome {
    let html = "<select id=s style='position:fixed;left:50px;top:40px;width:150px;height:30px'
        onchange='document.title = s.value'><option>one<option>two<option>three</select>";
    let tab = session.show("/select", html)?;
    session.click(tab, 100.0, 55.0);
    session.picture(tab, "an open drop-down", |picture| match picture.layer {
        FrameLayer::Popup(Some(area)) => {
            area.x >= 45.0 && area.y >= 60.0 && picture.height > 40 && picture.width >= 100
        }
        _ => false,
    })?;
    session.press(tab, 0x28, None, <_>::default());
    session.press(tab, 0x0d, Some("\r"), <_>::default());
    session.title(tab, "two")?;
    session.picture(tab, "a closed drop-down", |picture| {
        picture.layer == FrameLayer::Popup(None)
    })
}

fn zoom_changes_the_size_of_things_for_one_page(session: &mut Session) -> Outcome {
    let html = "<script>const say = () => document.title = `w ${innerWidth}`;
        say(); onresize = say</script>";
    let tab = session.show("/zoom", html)?;
    session.title(tab, "w 800")?;
    session.request(EngineRequest::SetZoom { tab, factor: 2.0 });
    session.title(tab, "w 400")?;
    session.events.clear();
    let url = session.server.page("/zoom-next", html);
    session.request(EngineRequest::Navigate { tab, url });
    session.title(tab, "w 400")?;
    session.request(EngineRequest::SetZoom { tab, factor: 1.0 });
    session.title(tab, "w 800")
}

fn capture(
    session: &mut Session,
    tab: TabId,
    area: CaptureArea,
) -> Result<image::RgbImage, String> {
    session.request(EngineRequest::Capture { tab, area });
    let png = session.event("a capture", |event| match event {
        EngineEvent::Captured { png, .. } => Some(png.clone()),
        _ => None,
    })?;
    let picture = image::load_from_memory(&png).map_err(|error| error.to_string())?;
    Ok(picture.into_rgb8())
}

const STRIPES: &str = "<body style='margin:0'><div style='height:1000px;background:#f00'></div>
    <div style='height:1000px;background:#00f'></div>";

fn a_capture_shows_what_is_on_screen(session: &mut Session) -> Outcome {
    let tab = session.show("/shot", STRIPES)?;
    let picture = capture(session, tab, CaptureArea::Viewport)?;
    ensure!(
        picture.width() <= 800 && picture.height() == 600,
        "{:?}",
        picture.dimensions()
    );
    ensure!(
        picture.get_pixel(400, 599).0 == [255, 0, 0],
        "the bottom is not red"
    );
    Ok(())
}

fn a_captured_region_follows_the_scroll(session: &mut Session) -> Outcome {
    let html = format!("{STRIPES}<script>scrollTo(0, 900); document.title = 'down'</script>");
    let tab = session.show("/shot-region", &html)?;
    session.title(tab, "down")?;
    let area = CaptureArea::Region {
        x: 10,
        y: 50,
        width: 20,
        height: 100,
    };
    let picture = capture(session, tab, area)?;
    ensure!(
        picture.dimensions() == (20, 100),
        "{:?}",
        picture.dimensions()
    );
    let (top, bottom) = (picture.get_pixel(5, 10).0, picture.get_pixel(5, 90).0);
    ensure!(
        (top, bottom) == ([255, 0, 0], [0, 0, 255]),
        "{top:?} above {bottom:?}"
    );
    Ok(())
}

fn a_capture_can_show_the_whole_page(session: &mut Session) -> Outcome {
    let tab = session.show("/shot-full", STRIPES)?;
    let picture = capture(session, tab, CaptureArea::FullPage)?;
    ensure!(picture.height() == 2000, "{:?}", picture.dimensions());
    ensure!(
        picture.get_pixel(5, 1900).0 == [0, 0, 255],
        "the end is not blue"
    );
    Ok(())
}

/// Chromium moves and lays the page out again for each piece of a long picture.
fn a_page_stays_still_while_the_whole_of_it_is_captured(session: &mut Session) -> Outcome {
    let html = format!("{STRIPES}<script>onclick = () => scrollTo(0, 1000)</script>");
    let tab = session.show("/shot-still", &html)?;
    session.picture(tab, "the top of the page", is_red)?;
    let mut moved = false;
    // The second one waits until the page is back in its place.
    for area in [CaptureArea::FullPage, CaptureArea::Viewport] {
        session.request(EngineRequest::Capture { tab, area });
        session.wait("a capture", |session| {
            let mut pictures = session.pictures.0.iter();
            moved |= pictures.any(|picture| picture.tab == tab && !is_red(picture));
            let is_capture = |event: &EngineEvent| matches!(event, EngineEvent::Captured { .. });
            let taken = session.events.iter().position(is_capture)?;
            session.events.drain(..=taken);
            Some(())
        })?;
    }
    ensure!(!moved, "the page was seen moving");
    session.click(tab, 50.0, 50.0);
    session.picture(tab, "the page following the user again", |picture| {
        picture.color(5, 5) == [0, 0, 255]
    })
}

/// Chromium hides them for each piece of a picture.
fn a_page_keeps_its_scroll_bars_once_captured(session: &mut Session) -> Outcome {
    let html = "<body style='margin:0;height:1700px'>
        <div id=list style='width:200px;height:200px;overflow-y:scroll'><p style='height:999px'></div>
        <script>const root = document.documentElement; let n = 0;
        onclick = () => document.title =
            `bars ${++n}: ${innerWidth - root.clientWidth} ${list.offsetWidth - list.clientWidth}`;
        </script>";
    let tab = session.show("/shot-bars", html)?;
    let bars = |session: &mut Session| {
        session.click(tab, 400.0, 400.0);
        session.event("the width of the bars", |event| {
            let title = title_of(event, tab)?;
            Some(title.split_once(": ")?.1.to_owned())
        })
    };
    let before = bars(session)?;
    ensure!(
        !before.split(' ').any(|width| width == "0"),
        "no bars: {before}"
    );
    for area in [CaptureArea::Viewport, CaptureArea::FullPage] {
        session.request(EngineRequest::Capture { tab, area });
        session.event("a capture", |event| {
            matches!(event, EngineEvent::Captured { .. }).then_some(())
        })?;
        session.wait("the bars to be back", |session| {
            bars(session).ok().filter(|after| *after == before)
        })?;
    }
    Ok(())
}

fn pages_know_when_they_fill_the_screen(session: &mut Session) -> Outcome {
    let html = "<button style='position:fixed;left:0;top:0;width:100px;height:100px'
        onclick='document.documentElement.requestFullscreen()'>full</button>";
    let tab = session.show("/fullscreen", html)?;
    session.click(tab, 50.0, 50.0);
    let changed = |expected: bool| {
        move |event: &EngineEvent| {
            matches!(event, EngineEvent::FullscreenChanged { fullscreen, .. }
                if *fullscreen == expected)
            .then_some(())
        }
    };
    session.event("a full screen", changed(true))?;
    session.request(EngineRequest::ExitFullscreen { tab });
    session.event("the end of the full screen", changed(false))
}
