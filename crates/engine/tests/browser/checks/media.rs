use super::checks;
use crate::server::Response;
use crate::session::{Outcome, Session, ensure};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_domain::ids::TabId;
use solstice_domain::page::MediaState;

checks![
    what_plays_is_described_and_can_be_paused,
    a_muted_page_still_plays_but_is_silent,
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

fn player(session: &mut Session, path: &str, attributes: &str) -> Result<TabId, String> {
    session.publish("/tone.wav", Response::of("audio/wav", tone()));
    let html = format!("<title>Player</title><audio id=a src='/tone.wav' {attributes}></audio><script>
        navigator.mediaSession.metadata = new MediaMetadata({{ title: 'A tone', artist: 'Nobody' }});
        onclick = () => a.play()</script>");
    let tab = session.show(path, &html)?;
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

fn a_muted_page_still_plays_but_is_silent(session: &mut Session) -> Outcome {
    let tab = player(session, "/muted", "")?;
    audible(session, tab, true)?;
    session.request(EngineRequest::SetMuted { tab, muted: true });
    session.never("a pause", |event| match event {
        EngineEvent::MediaChanged {
            media: Some(media), ..
        } if !media.playing => Some(()),
        _ => None,
    })?;
    session.request(EngineRequest::SetMuted { tab, muted: false });
    session.never("a pause", |event| match event {
        EngineEvent::MediaChanged {
            media: Some(media), ..
        } if !media.playing => Some(()),
        _ => None,
    })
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
