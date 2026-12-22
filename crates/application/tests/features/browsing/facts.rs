//! What the engine reports about pages.

use super::PAGE;
use solstice_application::effect::WindowRequest;
use solstice_application::event::WindowEvent;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::Message;
use solstice_application::ports::engine::{ContextTarget, EngineEvent, EngineRequest};
use solstice_application::ports::system::WindowPlacement;
use solstice_application::state::LivePage;
use solstice_application::{Command, Effect, Event};
use solstice_domain::geometry::Rect;
use solstice_domain::ids::TabId;
use solstice_domain::page::{ConnectionSecurity, Disposition};
use solstice_domain::workspace::Tab;
use solstice_testkit::browser::Browser;

fn row(browser: &Browser, tab: TabId) -> &Tab {
    browser.state().workspace.tab(tab).unwrap()
}

fn live(browser: &Browser, tab: TabId) -> &LivePage {
    browser.state().page(tab).unwrap()
}

fn navigated(tab: TabId, url: &str, in_page: bool) -> EngineEvent {
    EngineEvent::Navigated {
        tab,
        url: url.into(),
        in_page,
        security: ConnectionSecurity::Secure,
    }
}

fn failed(tab: TabId, url: &str) -> EngineEvent {
    EngineEvent::LoadFailed {
        tab,
        code: -105,
        name: "ERR_NAME_NOT_RESOLVED".into(),
        url: url.into(),
    }
}

fn icon(tab: TabId, url: &str) -> EngineEvent {
    let url = Some(url.into());
    EngineEvent::FaviconChanged { tab, url }
}

#[test]
fn a_page_that_moves_takes_its_row_along() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.load(tab, "https://example.com/next", "Next");
    assert_eq!(row(&browser, tab).url, "https://example.com/next");
    assert_eq!(row(&browser, tab).title, "Next");
    let page = &live(&browser, tab).page;
    assert_eq!(page.security, ConnectionSecurity::Secure);
    assert!(!page.loading);
}

#[test]
fn a_row_keeps_its_title_until_the_next_page_tells_its_own() {
    let mut browser = Browser::new();
    let tab = browser.open_titled(PAGE, "First");
    browser.report(navigated(tab, "https://example.com/next", false));
    assert_eq!(row(&browser, tab).title, "First");
    let title = "Next".into();
    browser.report(EngineEvent::TitleChanged { tab, title });
    assert_eq!(row(&browser, tab).title, "Next");
}

#[test]
fn a_page_without_a_title_does_not_keep_the_previous_one() {
    let mut browser = Browser::new();
    let tab = browser.open_titled(PAGE, "First");
    browser.load(tab, "https://example.com/untitled", "");
    assert_eq!(row(&browser, tab).title, "");
}

#[test]
fn an_icon_stays_inside_a_site_and_goes_with_it() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.report(icon(tab, "https://example.com/icon.png"));
    browser.report(navigated(tab, "https://docs.example.com/", false));
    let kept = row(&browser, tab).favicon.clone();
    assert_eq!(kept.as_deref(), Some("https://example.com/icon.png"));
    browser.report(navigated(tab, "https://other.test/", false));
    assert_eq!(row(&browser, tab).favicon, None);
}

#[test]
fn what_is_under_the_pointer_is_known() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let (url, text) = (Some("https://a.example/".into()), Some("Help".into()));
    browser.report(EngineEvent::LinkHovered { tab, url });
    browser.report(EngineEvent::TooltipChanged { tab, text });
    let page = live(&browser, tab);
    assert_eq!(
        page.page.hovered_link.as_deref(),
        Some("https://a.example/")
    );
    assert_eq!(page.tooltip.as_deref(), Some("Help"));
    browser.report(navigated(tab, "https://a.example/", false));
    let page = live(&browser, tab);
    assert_eq!((&page.page.hovered_link, &page.tooltip), (&None, &None));
}

#[test]
fn progress_and_history_of_a_page_are_followed() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let loading = |loading, can_go_back| EngineEvent::LoadingChanged {
        tab,
        loading,
        can_go_back,
        can_go_forward: false,
    };
    browser.report(EngineEvent::Progress { tab, progress: 1.0 });
    browser.report(loading(true, true));
    assert!(live(&browser, tab).page.progress < 0.01);
    browser.report(EngineEvent::Progress { tab, progress: 0.4 });
    let page = &live(&browser, tab).page;
    assert!(page.loading && page.can_go_back && !page.can_go_forward);
    assert!((page.progress - 0.4).abs() < f32::EPSILON);
    browser.report(loading(false, true));
    assert!(!live(&browser, tab).page.loading);
}

#[test]
fn blocked_requests_are_counted_for_one_document() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.report(EngineEvent::RequestBlocked { tab, count: 7 });
    assert_eq!(live(&browser, tab).page.blocked_requests, 7);
    browser.report(navigated(tab, "https://example.com/next", false));
    assert_eq!(live(&browser, tab).page.blocked_requests, 0);
}

#[test]
fn an_address_out_of_reach_shows_an_error_and_can_be_tried_again() {
    let mut browser = Browser::new();
    let tab = browser.open_titled(PAGE, "Example");
    browser.report(failed(tab, "https://nowhere.example/"));
    let page = &live(&browser, tab).page;
    assert_eq!(page.error.as_ref().unwrap().name, "ERR_NAME_NOT_RESOLVED");
    assert_eq!(row(&browser, tab).url, "https://nowhere.example/");
    assert_eq!(row(&browser, tab).title, "");
    let ignore_cache = false;
    browser.send(Command::Page(tab, PageCommand::Reload { ignore_cache }));
    let page = &live(&browser, tab).page;
    assert!(page.loading && !page.is_broken());
    assert_eq!(page.url, "https://nowhere.example/");
}

#[test]
fn a_page_out_of_reach_for_now_keeps_its_name() {
    let mut browser = Browser::new();
    let tab = browser.open_titled(PAGE, "Example");
    browser.report(failed(tab, PAGE));
    browser.report(EngineEvent::LoadingChanged {
        tab,
        loading: false,
        can_go_back: false,
        can_go_forward: false,
    });
    assert_eq!(row(&browser, tab).title, "Example");
}

#[test]
fn a_crash_on_screen_is_shown() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.report(EngineEvent::Crashed { tab });
    let page = &live(&browser, tab).page;
    assert!(page.crashed && !page.loading);
    assert_eq!(page.url, PAGE);
}

#[test]
fn a_page_that_crashed_in_the_background_loads_when_shown() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.open("https://example.org/");
    browser.report(EngineEvent::Crashed { tab });
    assert!(browser.engine().page(tab).is_none());
    browser.activate(tab);
    assert!(browser.engine().page(tab).unwrap().visible);
    assert!(!live(&browser, tab).page.is_broken());
}

#[test]
fn the_menu_of_a_page_opens_and_goes_with_the_page() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let target = ContextTarget::default();
    let menu = EngineEvent::ContextMenu { tab, target };
    browser.report(menu.clone());
    assert_eq!(browser.window().page_menu.as_ref().unwrap().tab, tab);
    browser.send(Command::Page(tab, PageCommand::CloseMenu));
    assert_eq!(browser.window().page_menu, None);
    browser.report(menu.clone());
    browser.report(navigated(tab, "https://example.com/next", false));
    assert_eq!(browser.window().page_menu, None);
    browser.report(menu);
    browser.open("https://example.org/");
    assert_eq!(browser.window().page_menu, None);
}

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

#[test]
fn facts_about_a_page_that_is_gone_are_ignored() {
    let mut browser = Browser::new();
    browser.open(PAGE);
    browser.take_effects();
    let tab = TabId(9_999);
    browser.report(navigated(tab, "https://ghost.example/", false));
    browser.report(EngineEvent::Crashed { tab });
    browser.report(EngineEvent::Closed { tab });
    browser.report(EngineEvent::FullscreenChanged {
        tab,
        fullscreen: false,
    });
    assert_eq!(browser.take_effects(), []);
}

#[test]
fn a_page_that_falls_while_it_closes_takes_its_tab_along() {
    for is_on_screen in [true, false] {
        let mut browser = Browser::new();
        let tab = browser.open(PAGE);
        browser.leave_unsaved(tab);
        browser.send(TabCommand::Close(tab.into()));
        if !is_on_screen {
            browser.open("https://example.org/");
        }
        browser.report(EngineEvent::Crashed { tab });
        assert!(browser.state().workspace.tab(tab).is_none());
    }
}

#[test]
fn a_row_keeps_its_title_while_the_next_page_begins_to_load() {
    let mut browser = Browser::new();
    let tab = browser.open_titled(PAGE, "First");
    browser.report(navigated(tab, "https://example.com/next", false));
    browser.report(EngineEvent::LoadingChanged {
        tab,
        loading: true,
        can_go_back: true,
        can_go_forward: false,
    });
    assert_eq!(row(&browser, tab).title, "First");
}

#[test]
fn the_progress_does_not_step_back_when_the_page_arrives() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let progress = 0.4;
    browser.report(EngineEvent::Progress { tab, progress });
    browser.report(navigated(tab, "https://example.com/next", false));
    let shown = live(&browser, tab).page.progress;
    assert!((shown - 0.4).abs() < 0.001, "{shown}");
}

#[test]
fn a_page_asked_for_loads_before_the_engine_says_so() {
    let mut browser = Browser::new();
    let (url, disposition) = (PAGE.into(), Disposition::NewTab);
    browser.send(TabCommand::Open { url, disposition });
    let tab = browser.active_tab().unwrap();
    assert!(live(&browser, tab).page.loading);
}
