use super::checks;
use crate::server::Response;
use crate::session::{Outcome, STORAGE, Session, ensure};
use crate::sound::{Card, Hearing, hear};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_domain::ids::TabId;
use solstice_domain::page::MediaState;

checks![
    what_plays_is_described_and_can_be_paused,
    a_muted_page_still_plays_but_is_silent,
    a_page_muted_before_it_opens_is_silent,
    a_muted_page_is_still_silent_elsewhere,
    a_silent_decoration_is_not_media,
    the_sound_stops_with_its_page,
];

const SAMPLES_PER_SECOND: u32 = 8000;

/// Twenty seconds of a pure tone.
fn tone() -> Vec<u8> {
    let count = SAMPLES_PER_SECOND * 20;
    let mut file = Vec::new();
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + count).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16_u32.to_le_bytes());
    // One channel of whole numbers.
    file.extend_from_slice(&[1, 0, 1, 0]);
    file.extend_from_slice(&SAMPLES_PER_SECOND.to_le_bytes());
    file.extend_from_slice(&SAMPLES_PER_SECOND.to_le_bytes());
    // One byte per sample.
    file.extend_from_slice(&[1, 0, 8, 0]);
    file.extend_from_slice(b"data");
    file.extend_from_slice(&count.to_le_bytes());
    file.extend((0..count).map(|index| if index / 9 % 2 == 0 { 96 } else { 160 }));
    file
}

fn prepare_player(session: &mut Session, path: &str, attributes: &str) -> String {
    session.publish("/tone.wav", Response::of("audio/wav", tone()));
    let html = format!("<title>Player</title><audio id=a src='/tone.wav' {attributes}></audio><script>
        navigator.mediaSession.metadata = new MediaMetadata({{ title: 'A tone', artist: 'Nobody' }});
        onclick = () => a.play()</script>");
    session.prepare(path, &html)
}

fn player(session: &mut Session, path: &str, attributes: &str) -> Result<TabId, String> {
    let url = prepare_player(session, path, attributes);
    let tab = session.show_address(&url, path)?;
    // Pages may not make noise before the user touches them.
    session.click(tab, 300.0, 300.0);
    Ok(tab)
}

fn media(
    session: &mut Session,
    what: &str,
    wanted: fn(&MediaState) -> bool,
) -> Result<MediaState, String> {
    session.event(what, |event| match event {
        EngineEvent::MediaChanged {
            media: Some(media), ..
        } if wanted(media) => Some(media.clone()),
        _ => None,
    })
}

fn audible(session: &mut Session, tab: TabId, wanted: bool) -> Outcome {
    session.event(&format!("audible to be {wanted}"), |event| {
        matches!(event, EngineEvent::AudibleChanged { tab: t, audible } if *t == tab && *audible == wanted)
            .then_some(())
    })
}

fn what_plays_is_described_and_can_be_paused(session: &mut Session) -> Outcome {
    let tab = player(session, "/player", "")?;
    let playing = media(session, "something to play", |media| media.playing)?;
    ensure!(playing.title == "A tone", "called {}", playing.title);
    ensure!(playing.artist == "Nobody", "by {}", playing.artist);
    ensure!(!playing.has_video, "a tone has no picture");
    audible(session, tab, true)?;
    session.request(EngineRequest::TogglePlayback { tab });
    media(session, "a pause", |media| !media.playing)?;
    session.request(EngineRequest::TogglePlayback { tab });
    media(session, "the rest", |media| media.playing).map(|_| ())
}

fn a_muted_page_still_plays_but_is_silent(_: &mut Session) -> Outcome {
    hear("muted")
}

fn a_page_muted_before_it_opens_is_silent(_: &mut Session) -> Outcome {
    hear("muted before")
}

fn a_muted_page_is_still_silent_elsewhere(_: &mut Session) -> Outcome {
    hear("muted elsewhere")
}

const HEARINGS: [(&str, Hearing); 3] = [
    ("muted", mutes_while_it_plays),
    ("muted before", mutes_before_it_opens),
    ("muted elsewhere", mutes_then_goes_elsewhere),
];

/// What [`hear`] runs in another process.
pub(crate) fn hearing(name: &str) -> Option<Hearing> {
    let mut hearings = HEARINGS.into_iter();
    hearings.find_map(|(known, check)| (known == name).then_some(check))
}

/// For as long as we listen.
const ENDLESS: &str = "loop";

fn mutes_while_it_plays(session: &mut Session, card: &Card) -> Outcome {
    let tab = player(session, "/muted", ENDLESS)?;
    card.sounds(session)?;
    session.events.clear();
    session.request(EngineRequest::SetMuted { tab, muted: true });
    card.falls_silent(session)?;
    session.never("a pause", |event| match event {
        EngineEvent::MediaChanged {
            media: Some(media), ..
        } if !media.playing => Some(()),
        _ => None,
    })?;
    session.request(EngineRequest::SetMuted { tab, muted: false });
    card.sounds(session)
}

fn mutes_before_it_opens(session: &mut Session, card: &Card) -> Outcome {
    let url = prepare_player(session, "/quiet", ENDLESS);
    let tab = session.open_in(&url, STORAGE);
    // The profile is still opening: there is no browser to mute.
    session.request(EngineRequest::SetMuted { tab, muted: true });
    session.on_screen(tab, "/quiet")?;
    session.click(tab, 300.0, 300.0);
    audible(session, tab, true)?;
    card.falls_silent(session)?;
    ensure!(!card.was_heard(), "it was heard first");
    session.request(EngineRequest::SetMuted { tab, muted: false });
    card.sounds(session)
}

fn mutes_then_goes_elsewhere(session: &mut Session, card: &Card) -> Outcome {
    let tab = session.show("/before", "<p>nothing to hear</p>")?;
    session.request(EngineRequest::SetMuted { tab, muted: true });
    let path = "/elsewhere";
    let url = session.server.address("localhost", path);
    let ignore_cache = false;
    for journey in [
        EngineRequest::Navigate { tab, url },
        EngineRequest::Reload { tab, ignore_cache },
    ] {
        prepare_player(session, path, ENDLESS);
        session.request(journey);
        session.on_screen(tab, path)?;
        session.click(tab, 300.0, 300.0);
        audible(session, tab, true)?;
        card.falls_silent(session)?;
    }
    session.request(EngineRequest::SetMuted { tab, muted: false });
    card.sounds(session)
}

fn a_silent_decoration_is_not_media(session: &mut Session) -> Outcome {
    player(session, "/decoration", "muted loop")?;
    session.never("something to play", |event| {
        matches!(event, EngineEvent::MediaChanged { media: Some(_), .. }).then_some(())
    })
}

fn the_sound_stops_with_its_page(session: &mut Session) -> Outcome {
    let tab = player(session, "/leaves", "")?;
    audible(session, tab, true)?;
    let url = session.server.page("/silence", "<p>silence</p>");
    session.request(EngineRequest::Navigate { tab, url });
    session.event("nothing to play", |event| {
        matches!(event, EngineEvent::MediaChanged { tab: t, media: None } if *t == tab)
            .then_some(())
    })?;
    audible(session, tab, false)
}
