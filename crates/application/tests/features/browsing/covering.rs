//! Pages that cover the whole window.

use super::PAGE;
use solstice_application::effect::WindowRequest;
use solstice_application::event::WindowEvent;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::Message;
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_application::ports::system::WindowPlacement;
use solstice_application::{Effect, Event};
use solstice_domain::geometry::Rect;
use solstice_domain::page::Disposition;
use solstice_testkit::browser::Browser;

#[test]
fn a_page_covers_the_whole_window_and_gives_it_back() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let window = browser.window_id();
    browser.take_effects();
    let covers = |fullscreen| EngineEvent::FullscreenChanged { tab, fullscreen };
    let asks = |wanted| Effect::Window(window, WindowRequest::SetFullscreen(wanted));
    browser.report(covers(true));
    assert_eq!(browser.window().covering_tab, Some(tab));
    let size = browser.engine().page(tab).unwrap().size;
    assert_eq!(size, browser.window().size);
    assert!(browser.take_effects().contains(&asks(true)));
    browser.report(covers(false));
    assert_eq!(browser.window().covering_tab, None);
    assert!(browser.take_effects().contains(&asks(false)));
}

/// Nothing else on screen belongs to the browser: the page could draw a false one.
#[test]
fn a_page_that_covers_the_window_is_named_until_it_leaves() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let covers = |fullscreen| EngineEvent::FullscreenChanged { tab, fullscreen };
    browser.report(covers(true));
    let messages = |browser: &Browser| {
        let toasts = browser.window().toasts.iter();
        toasts
            .map(|toast| toast.message.clone())
            .collect::<Vec<_>>()
    };
    let host = Some("example.com".to_owned());
    assert_eq!(messages(&browser), [Message::PageCoversWindow { host }]);
    browser.report(covers(false));
    assert_eq!(messages(&browser), []);
}

#[test]
fn a_page_that_covers_the_window_cannot_bury_its_name_under_messages() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let fullscreen = true;
    browser.report(EngineEvent::FullscreenChanged { tab, fullscreen });
    for (url, user_gesture) in [("https://ads.example/", false), ("file:///", true)] {
        browser.report(EngineEvent::OpenRequested {
            opener: tab,
            url: url.into(),
            disposition: Disposition::NewTab,
            user_gesture,
        });
    }
    browser.send(TabCommand::CopyAddress(tab));
    browser.send(TabCommand::CopyMarkdown(tab));
    let host = Some("example.com".to_owned());
    let name = Message::PageCoversWindow { host };
    let toasts = &browser.window().toasts;
    assert!(toasts.iter().any(|toast| toast.message == name));
    assert_eq!(toasts.len(), 4, "the others still make room");
}

#[test]
fn a_window_already_full_screen_stays_so_after_the_page() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let window = browser.window_id();
    browser.arrange(|state| state.windows.get_mut(&window).unwrap().fullscreen = true);
    browser.take_effects();
    for fullscreen in [true, false] {
        browser.report(EngineEvent::FullscreenChanged { tab, fullscreen });
    }
    let effects = browser.take_effects();
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Window(..)))
    );
}

#[test]
fn a_page_leaves_full_screen_with_the_window() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let window = browser.window_id();
    browser.report(EngineEvent::FullscreenChanged {
        tab,
        fullscreen: true,
    });
    let placed = |fullscreen| {
        Event::Window(
            window,
            WindowEvent::Placed(WindowPlacement {
                frame: Rect::default(),
                maximized: false,
                fullscreen,
            }),
        )
    };
    browser.handle(placed(true));
    assert_eq!(browser.window().covering_tab, Some(tab));
    browser.take_effects();
    browser.handle(placed(false));
    assert_eq!(browser.window().covering_tab, None);
    let effects = browser.take_effects();
    let exit = Effect::Engine(EngineRequest::ExitFullscreen { tab });
    assert!(effects.contains(&exit));
    let tells_the_window = |effect: &Effect| matches!(effect, Effect::Window(..));
    assert!(!effects.iter().any(tells_the_window), "it already knows");
}

#[test]
fn a_page_that_leaves_the_screen_stops_covering_the_window() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.report(EngineEvent::FullscreenChanged {
        tab,
        fullscreen: true,
    });
    browser.take_effects();
    browser.open("https://example.org/");
    assert_eq!(browser.window().covering_tab, None);
    let exit = Effect::Engine(EngineRequest::ExitFullscreen { tab });
    assert!(browser.take_effects().contains(&exit));
}

#[test]
fn a_page_in_the_background_cannot_cover_the_window() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.open("https://example.org/");
    browser.take_effects();
    browser.report(EngineEvent::FullscreenChanged {
        tab,
        fullscreen: true,
    });
    assert_eq!(browser.window().covering_tab, None);
    let exit = Effect::Engine(EngineRequest::ExitFullscreen { tab });
    assert_eq!(browser.take_effects(), [exit]);
}
