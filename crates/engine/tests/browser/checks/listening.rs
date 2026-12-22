//! Pages that come and go while someone listens to them with an assistive technology.

use super::access::Reader;
use super::checks;
use crate::session::{Outcome, Session};
use accesskit::Role;
use solstice_application::ports::engine::EngineRequest;

checks![
    a_page_opened_beside_another_is_heard,
    a_page_back_on_screen_goes_on_talking,
    a_page_opened_out_of_sight_is_heard_once_shown,
];

/// Says when it comes and goes, and has something new to tell when it is back.
const RETURNING: &str = "<h1>Here</h1><script>document.onvisibilitychange = () => {
    document.title = document.visibilityState;
    const news = document.createElement('button');
    news.append('Back');
    if (!document.hidden) document.body.append(news) }</script>";

fn a_page_opened_beside_another_is_heard(session: &mut Session) -> Outcome {
    let mut one = Reader::listen(session, "/ax-one", "<h1>One</h1>")?;
    one.find(session, Role::Heading, "One")?;
    let mut two = Reader::listen(session, "/ax-two", "<h1>Two</h1>")?;
    two.find(session, Role::Heading, "Two")?;
    Ok(())
}

fn a_page_back_on_screen_goes_on_talking(session: &mut Session) -> Outcome {
    let mut reader = Reader::listen(session, "/ax-back", RETURNING)?;
    reader.find(session, Role::Heading, "Here")?;
    let tab = reader.tab();
    for (visible, title) in [(false, "hidden"), (true, "visible")] {
        session.request(EngineRequest::SetVisible { tab, visible });
        session.title(tab, title)?;
    }
    reader.find(session, Role::Button, "Back")?;
    Ok(())
}

fn a_page_opened_out_of_sight_is_heard_once_shown(session: &mut Session) -> Outcome {
    session.engine.describe_pages(true);
    let url = session.prepare("/ax-behind", "<h1>Behind</h1>");
    let tab = session.open_hidden(&url, crate::session::STORAGE);
    session.loaded(tab)?;
    let visible = true;
    session.request(EngineRequest::SetVisible { tab, visible });
    Reader::of(tab).find(session, Role::Heading, "Behind")?;
    Ok(())
}
