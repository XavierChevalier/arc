//! The page looked at, its media and its tweaks.

use super::*;

#[test]
fn only_what_the_page_can_do_is_offered() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    for id in [
        ids::BACK,
        ids::FORWARD,
        ids::STOP,
        ids::ZOOM_RESET,
        ids::FIND_NEXT,
        ids::FIND_PREVIOUS,
        ids::MINI_PLAYER,
        ids::TOGGLE_PLAYBACK,
    ] {
        assert_eq!(command(&browser, id), None, "{id}");
    }
    for (id, expected) in [
        (
            ids::RELOAD,
            PageCommand::Reload {
                ignore_cache: false,
            },
        ),
        (ids::HARD_RELOAD, PageCommand::Reload { ignore_cache: true }),
        (ids::ZOOM_IN, PageCommand::ZoomIn),
        (ids::PRINT, PageCommand::Print),
        (ids::TOGGLE_MUTE, PageCommand::ToggleMute),
    ] {
        assert_eq!(command(&browser, id), sent_to(tab, expected), "{id}");
    }
}

#[test]
fn there_is_no_next_match_before_something_is_looked_for() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    browser.send(FindCommand::Open);
    assert_eq!(command(&browser, ids::FIND_NEXT), None);
    browser.send(FindCommand::SetQuery("bread".into()));
    let next = FindCommand::Next.into();
    assert_eq!(command(&browser, ids::FIND_NEXT), Some(next));
}

#[test]
fn zoom_stops_at_its_limits() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    with_page(&mut browser, |page| page.zoom = MAX_ZOOM);
    assert_eq!(command(&browser, ids::ZOOM_IN), None);
    assert!(command(&browser, ids::ZOOM_RESET).is_some());
    with_page(&mut browser, |page| page.zoom = MIN_ZOOM);
    assert_eq!(command(&browser, ids::ZOOM_OUT), None);
}

#[test]
fn a_crashed_page_can_only_be_loaded_again() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    with_page(&mut browser, |page| page.crashed = true);
    assert!(command(&browser, ids::RELOAD).is_some());
    for id in [ids::PRINT, ids::SAVE_PDF, ids::CAPTURE, ids::FIND] {
        assert_eq!(command(&browser, id), None, "{id}");
    }
}

#[test]
fn a_preview_gets_the_orders_instead_of_the_tab_below() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    let floating = preview(&mut browser, "https://preview.example/");
    let reload = PageCommand::Reload {
        ignore_cache: false,
    };
    assert_eq!(command(&browser, ids::RELOAD), sent_to(floating, reload));
    let copy = TabCommand::CopyAddress(floating);
    assert_eq!(command(&browser, ids::COPY_ADDRESS), Some(copy.into()));
    assert_eq!(command(&browser, ids::NEW_TWEAK), None);
}

fn plays(has_video: bool) -> MediaState {
    MediaState {
        playing: true,
        has_video,
        ..MediaState::default()
    }
}

#[test]
fn what_plays_in_the_background_can_be_paused_and_watched() {
    let mut browser = Browser::new();
    // Otherwise the player is there before anybody asks.
    browser.arrange(|state| state.settings.auto_mini_player = false);
    let film = browser.open("https://film.example/");
    with_page(&mut browser, |page| page.media = Some(plays(true)));
    browser.open("https://example.com/");
    assert_eq!(
        command(&browser, ids::TOGGLE_PLAYBACK),
        sent_to(film, PageCommand::TogglePlayback)
    );
    let show = MiniPlayerCommand::Show(film);
    assert_eq!(command(&browser, ids::MINI_PLAYER), Some(show.into()));

    let window = browser.window_id();
    browser.arrange(|state| {
        state.mini_player = Some(MiniPlayer {
            tab: film,
            window,
            corner: Corner::BottomRight,
            width: 320.0,
        });
    });
    let back = MiniPlayerCommand::Return;
    assert_eq!(command(&browser, ids::MINI_PLAYER), Some(back.into()));
}

#[test]
fn music_alone_has_nothing_to_watch() {
    let mut browser = Browser::new();
    browser.open("https://music.example/");
    with_page(&mut browser, |page| page.media = Some(plays(false)));
    assert_eq!(command(&browser, ids::MINI_PLAYER), None);
}

#[test]
fn the_closest_tweak_of_a_site_is_turned_on_and_off() {
    let mut browser = Browser::new();
    let tab = browser.open("https://news.example.com/");
    assert_eq!(command(&browser, ids::TOGGLE_TWEAK), None);
    assert_eq!(
        command(&browser, ids::NEW_TWEAK),
        Some(TweakCommand::Edit(tab).into())
    );
    let (general, closest, other) = (TweakId(901), TweakId(902), TweakId(903));
    browser.arrange(|state| {
        let mut off = Tweak::new(closest, "news.example.com");
        off.enabled = false;
        state.tweaks.push(Tweak::new(general, "example.com"));
        state.tweaks.push(off);
        state.tweaks.push(Tweak::new(other, "sport.example.com"));
    });
    assert_eq!(
        command(&browser, ids::TOGGLE_TWEAK),
        Some(TweakCommand::Toggle(closest).into())
    );
}

#[test]
fn a_film_on_screen_goes_to_the_corner_and_leaves_its_place_to_the_tab_used_before() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.auto_mini_player = false);
    let before = browser.open("https://example.com/");
    let film = browser.open("https://film.example/");
    with_page(&mut browser, |page| page.media = Some(plays(true)));
    browser.send(Command::Action(ids::MINI_PLAYER));
    assert_eq!(browser.state().mini_player.map(|it| it.tab), Some(film));
    assert_eq!(browser.active_tab(), Some(before));
}

#[test]
fn a_film_that_has_nothing_to_leave_its_place_to_stays() {
    let mut browser = Browser::new();
    browser.open("https://film.example/");
    with_page(&mut browser, |page| page.media = Some(plays(true)));
    assert_eq!(command(&browser, ids::MINI_PLAYER), None);
}
