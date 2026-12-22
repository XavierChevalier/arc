//! Two fingers on a touchpad, which go through the pages seen before.

use super::checks;
use crate::session::{Outcome, Session};
use solstice_application::ports::engine::{EngineEvent, EngineRequest, Modifiers, PageInput};
use solstice_domain::geometry::Point;
use solstice_domain::ids::TabId;

checks![
    two_fingers_to_the_right_go_back_unless_the_page_uses_them,
    a_busy_page_is_not_left_for_what_it_scrolled,
];

fn swipe_right(session: &mut Session, tab: TabId) {
    session.input(tab, PageInput::FingersResting(true));
    for _ in 0..10 {
        session.input(
            tab,
            PageInput::Wheel {
                position: Point::new(50.0, 50.0),
                delta: Point::new(20.0, 1.0),
                precise: true,
                modifiers: Modifiers::default(),
            },
        );
    }
    session.input(tab, PageInput::FingersResting(false));
}

/// A second page, whose list can go back by 150 pixels and says where it stops.
fn show_list(session: &mut Session, name: &str, script: &str) -> Result<TabId, String> {
    let tab = session.show(&format!("/{name}-1"), "<title>first</title>")?;
    let html = format!(
        "<body style='margin:0'>
        <div id=strip style='width:300px;height:300px;overflow-x:auto'>
        <div style='width:3000px;height:200px'></div></div><script>
        strip.scrollLeft = 150;
        strip.onscrollend = () => document.title = `at ${{strip.scrollLeft}}`;
        {script}</script>"
    );
    let path = format!("/{name}-2");
    let url = session.prepare(&path, &html);
    session.events.clear();
    session.request(EngineRequest::Navigate { tab, url });
    session.on_screen(tab, &path)?;
    Ok(tab)
}

fn is_first_page(event: &EngineEvent) -> Option<()> {
    let is_first = matches!(event, EngineEvent::Navigated { url, .. } if url.ends_with("-1"));
    is_first.then_some(())
}

fn two_fingers_to_the_right_go_back_unless_the_page_uses_them(session: &mut Session) -> Outcome {
    let tab = show_list(session, "swipe", "")?;
    // Here the list has something to show on its left, and goes there.
    swipe_right(session, tab);
    session.title(tab, "at 0")?;
    session.never("the first page", is_first_page)?;
    swipe_right(session, tab);
    session.event("the first page", is_first_page)
}

/// Chromium scrolls without waiting for the scripts of the page: when they hear of the wheel, the
/// list may have reached its edge already.
fn a_busy_page_is_not_left_for_what_it_scrolled(session: &mut Session) -> Outcome {
    let work = "onmousemove = () => {
        const start = performance.now();
        while (performance.now() < start + 500);
    };";
    let tab = show_list(session, "busy", work)?;
    session.point_at(tab, 50.0, 50.0);
    swipe_right(session, tab);
    session.title(tab, "at 0")?;
    session.never("the first page", is_first_page)
}
