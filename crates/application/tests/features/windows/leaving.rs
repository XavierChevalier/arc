//! Ending the browser while pages have something to lose.

use super::{PAGE, download, on_macos, question, quits};
use solstice_application::event::WindowEvent;
use solstice_application::features::prompts::{Answer, Departure, PageQuestion, PromptCommand};
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{
    DialogKind, EngineEvent, EngineRequest, RequestId, StorageKind,
};
use solstice_application::ports::system::SystemEvent;
use solstice_application::state::WindowKind;
use solstice_application::{Command, Core, Documents, Effect, Event};
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::library::DownloadStatus;
use solstice_domain::page::Disposition;
use solstice_domain::time::{MINUTE, SECOND};
use solstice_testkit::browser::{Browser, START, TestWords, boot_with};

const OTHER: &str = "https://other.example/";

/// Two tabs, and nothing asked yet. The second is on screen.
fn two_tabs(mut browser: Browser) -> (Browser, [TabId; 2]) {
    let tabs = [browser.open(OTHER), browser.open(PAGE)];
    browser.take_effects();
    (browser, tabs)
}

/// The tab on screen, and what it asks.
fn asked(browser: &Browser) -> Option<(TabId, Departure)> {
    let tab = browser.active_tab()?;
    match browser.state().prompt_for(tab)?.question {
        PageQuestion::LeavePage { departure, .. } => Some((tab, departure)),
        _ => None,
    }
}

/// Answers the question on screen.
fn answer(browser: &mut Browser, answer: Answer) {
    let tab = browser.active_tab().unwrap();
    let prompt = browser.state().prompt_for(tab).unwrap().id;
    browser.send(PromptCommand { prompt, answer });
}

#[test]
fn pages_with_nothing_to_lose_let_the_browser_quit() {
    let (mut browser, _) = two_tabs(Browser::new());
    browser.send(WindowCommand::Quit);
    assert!(quits(&mut browser));
    assert_eq!(browser.state().prompts, []);
}

#[test]
fn a_page_that_objects_is_asked_about_before_the_browser_quits() {
    let (mut browser, [_, tab]) = two_tabs(Browser::new());
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Quit);
    assert!(!quits(&mut browser));
    assert_eq!(asked(&browser), Some((tab, Departure::Browser)));
    answer(&mut browser, Answer::Accept);
    assert!(quits(&mut browser));
}

#[test]
fn staying_on_the_page_on_screen_leaves_everything_as_it_was() {
    let (mut browser, [background, tab]) = two_tabs(Browser::new());
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Quit);
    answer(&mut browser, Answer::Refuse);
    assert_eq!(browser.engine().open_pages(), [background, tab]);
    let opens = |effect: &Effect| matches!(effect, Effect::Engine(EngineRequest::Open { .. }));
    let effects = browser.take_effects();
    assert!(!effects.contains(&Effect::Quit));
    assert!(!effects.iter().any(opens), "a page was loaded again");
    assert_eq!(browser.state().prompts, []);
}

#[test]
fn a_tab_in_the_background_comes_on_screen_with_its_question() {
    let (mut browser, [background, _]) = two_tabs(Browser::new());
    browser.leave_unsaved(background);
    browser.send(WindowCommand::Quit);
    assert!(!quits(&mut browser));
    assert_eq!(asked(&browser), Some((background, Departure::Browser)));
}

#[test]
fn pages_that_had_agreed_come_back_when_the_user_stays() {
    let (mut browser, [background, tab]) = two_tabs(Browser::new());
    browser.leave_unsaved(background);
    browser.send(WindowCommand::Quit);
    answer(&mut browser, Answer::Refuse);
    browser.activate(tab);
    assert_eq!(browser.engine().open_pages(), [background, tab]);
    assert_eq!(browser.engine().visible_pages(), [tab]);
}

#[test]
fn changing_ones_mind_at_the_last_question_loses_nothing() {
    let (mut browser, tabs) = two_tabs(Browser::new());
    let [background, tab] = tabs;
    browser.leave_unsaved(background);
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Quit);
    assert_eq!(asked(&browser), Some((tab, Departure::Browser)));
    answer(&mut browser, Answer::Accept);
    assert_eq!(asked(&browser), Some((background, Departure::Browser)));
    browser.take_effects();
    answer(&mut browser, Answer::Refuse);
    assert!(!quits(&mut browser));
    assert_eq!(browser.engine().open_pages(), tabs);
    // They are asked again next time.
    browser.send(WindowCommand::Quit);
    answer(&mut browser, Answer::Accept);
    answer(&mut browser, Answer::Accept);
    assert!(quits(&mut browser));
}

#[test]
fn questions_that_come_together_are_shown_one_after_the_other() {
    let mut browser = Browser::new();
    let tabs = [
        "https://one.example/",
        "https://two.example/",
        "https://three.example/",
    ]
    .map(|url| browser.open(url));
    browser.open(PAGE);
    for tab in tabs {
        browser.leave_unsaved(tab);
    }
    browser.send(WindowCommand::Quit);
    let mut shown = Vec::new();
    while let Some((tab, _)) = asked(&browser) {
        assert!(!quits(&mut browser));
        shown.push(tab);
        answer(&mut browser, Answer::Accept);
    }
    assert_eq!(shown, tabs);
    assert!(quits(&mut browser));
}

#[test]
fn asking_to_quit_again_shows_the_question_again_and_forces_nothing() {
    let (mut browser, [background, tab]) = two_tabs(Browser::new());
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Quit);
    browser.activate(background);
    assert_eq!(asked(&browser), None);
    browser.send(WindowCommand::Quit);
    assert!(!quits(&mut browser));
    assert_eq!(asked(&browser), Some((tab, Departure::Browser)));
    assert!(browser.engine().open_pages().contains(&tab));
}

#[test]
fn a_page_that_closes_for_good_during_its_question_holds_nothing_any_more() {
    let (mut browser, [_, tab]) = two_tabs(Browser::new());
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Quit);
    // Asked a second time, a page closes whatever it says.
    browser.send(TabCommand::Close(tab.into()));
    assert!(quits(&mut browser));
}

#[test]
fn a_page_that_was_already_asking_to_keep_its_tab_is_heard() {
    let (mut browser, [_, tab]) = two_tabs(Browser::new());
    browser.leave_unsaved(tab);
    browser.send(TabCommand::Close(tab.into()));
    browser.send(WindowCommand::Quit);
    assert!(!quits(&mut browser));
    assert_eq!(asked(&browser), Some((tab, Departure::Tab)));
    assert!(browser.engine().open_pages().contains(&tab));
    answer(&mut browser, Answer::Accept);
    assert!(quits(&mut browser));
    assert!(browser.state().workspace.tab(tab).is_none());
}

/// Its page waits for the answer, and would say nothing else until then.
#[test]
fn a_dialog_left_open_does_not_hide_the_question() {
    let (mut browser, [_, tab]) = two_tabs(Browser::new());
    let request = RequestId(1);
    browser.report(EngineEvent::DialogAsked {
        request,
        tab,
        kind: DialogKind::Alert,
        origin: PAGE.into(),
        message: "Hello".into(),
        default_text: String::new(),
    });
    browser.leave_unsaved(tab);
    browser.take_effects();
    browser.send(WindowCommand::Quit);
    assert_eq!(asked(&browser), Some((tab, Departure::Browser)));
    let requests = browser.take_engine_requests();
    let accept = false;
    let dismissed = EngineRequest::AnswerDialog {
        request,
        accept,
        text: None,
    };
    assert_eq!(requests, [dismissed, EngineRequest::Close { tab }]);
}

#[test]
fn files_that_are_coming_are_asked_about_first() {
    let (mut browser, [_, tab]) = two_tabs(Browser::new());
    download(&mut browser, DownloadStatus::InProgress);
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Quit);
    assert!(question(&browser).is_some());
    assert_eq!(asked(&browser), None);
    browser.send(Command::Confirm(true));
    assert!(!quits(&mut browser));
    assert_eq!(asked(&browser), Some((tab, Departure::Browser)));
}

#[test]
fn the_last_window_stays_until_its_pages_agree() {
    for (mut browser, departure) in [
        (Browser::new(), Departure::Browser),
        (on_macos(), Departure::Window),
    ] {
        let tab = browser.open(PAGE);
        let window = browser.window_id();
        browser.leave_unsaved(tab);
        let close = Event::Window(window, WindowEvent::CloseRequested);
        browser.handle(close.clone());
        assert_eq!(asked(&browser), Some((tab, departure)));
        answer(&mut browser, Answer::Refuse);
        assert_eq!(browser.engine().open_pages(), [tab]);
        assert!(!quits(&mut browser));

        browser.handle(close);
        answer(&mut browser, Answer::Accept);
        let quits = quits(&mut browser);
        assert_eq!(quits, departure == Departure::Browser);
        assert!(quits || browser.engine().open_pages().is_empty());
        assert!(browser.state().windows.is_empty());
    }
}

#[test]
fn on_macos_quitting_while_the_last_window_asks_ends_the_browser() {
    let mut browser = on_macos();
    let tab = browser.open(PAGE);
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Close);
    browser.send(WindowCommand::Quit);
    assert!(!quits(&mut browser));
    answer(&mut browser, Answer::Accept);
    assert!(quits(&mut browser));
}

#[test]
fn a_last_mini_window_waits_for_the_tabs_nobody_sees() {
    let close_page = |browser: &Browser| {
        let page = browser.active_tab().unwrap();
        Command::from(TabCommand::Close(page.into()))
    };
    let close_window = |_: &Browser| WindowCommand::Close.into();
    for close in [close_page, close_window] {
        for (mut browser, departure) in [
            (Browser::new(), Departure::Browser),
            (on_macos(), Departure::Window),
        ] {
            let main = browser.window_id();
            let hidden = browser.open(PAGE);
            browser.send(TabCommand::Open {
                url: OTHER.into(),
                disposition: Disposition::MiniWindow,
            });
            browser.send_from(main, WindowCommand::Close);
            assert_eq!(browser.window().kind, WindowKind::Mini);
            browser.leave_unsaved(hidden);
            browser.take_effects();

            browser.send(close(&browser));
            assert_eq!(asked(&browser), Some((hidden, departure)));
            answer(&mut browser, Answer::Accept);
            let quits = quits(&mut browser);
            assert_eq!(quits, departure == Departure::Browser);
            // The window that was opened to ask leaves with the other one.
            assert!(browser.state().windows.is_empty());
        }
    }
}

#[test]
fn a_mini_window_opened_during_the_question_still_closes() {
    let (mut browser, [_, tab]) = two_tabs(Browser::new());
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Quit);
    browser.send(WindowCommand::NewMini);
    assert_eq!(browser.state().windows.len(), 2);
    browser.send(Command::Dismiss);
    assert_eq!(browser.state().windows.len(), 1);
}

#[test]
fn private_pages_are_asked_too() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let secret = browser.open(PAGE);
    let storage = browser.engine().page(secret).unwrap().storage;
    assert!(matches!(storage, StorageKind::Ephemeral(_)));
    browser.leave_unsaved(secret);
    browser.send(WindowCommand::New);
    browser.send(WindowCommand::Quit);
    assert!(!quits(&mut browser));
    assert_eq!(browser.window().kind, WindowKind::Private);
    assert_eq!(asked(&browser), Some((secret, Departure::Browser)));
}

/// An engine that takes its time.
struct Slow {
    core: Core,
    window: WindowId,
    tab: TabId,
}

fn slow() -> Slow {
    let (mut core, _) = Core::new(boot_with(Documents::default()), Box::new(TestWords), START);
    let window = core.state().front_window().unwrap();
    let open = TabCommand::Open {
        url: PAGE.into(),
        disposition: Disposition::NewTab,
    };
    core.handle(Event::Command(window, open.into()), START);
    let shown = core.state().window(window).unwrap();
    let tab = core.state().active_tab(shown).unwrap();
    Slow { core, window, tab }
}

impl Slow {
    fn quit(&mut self) -> Vec<Effect> {
        let quit = Event::Command(self.window, WindowCommand::Quit.into());
        self.core.handle(quit, START)
    }
}

#[test]
fn a_page_is_asked_once_and_waited_for() {
    let mut slow = slow();
    let close = Effect::Engine(EngineRequest::Close { tab: slow.tab });
    assert_eq!(slow.quit(), [close]);
    assert_eq!(slow.quit(), []);
    let gone = Event::Engine(EngineEvent::Closed { tab: slow.tab });
    // The page on screen does not come back for the time that is left.
    assert_eq!(slow.core.handle(gone, START), [Effect::Quit]);
}

#[test]
fn a_page_that_says_nothing_does_not_hold_the_browser_for_long() {
    let mut slow = slow();
    slow.quit();
    let quits = |effects: Vec<Effect>| effects.contains(&Effect::Quit);
    assert!(!quits(slow.core.handle(Event::Tick, START.plus(SECOND))));
    assert!(quits(slow.core.handle(Event::Tick, START.plus(MINUTE))));
}

#[test]
fn a_link_that_comes_during_the_goodbyes_keeps_the_browser_open() {
    let mut slow = slow();
    slow.quit();
    let link = SystemEvent::AddressesReceived(vec![OTHER.into()]);
    slow.core.handle(Event::System(link), START);
    let gone = Event::Engine(EngineEvent::Closed { tab: slow.tab });
    let effects = slow.core.handle(gone, START);
    assert!(!effects.contains(&Effect::Quit));
    let mut pages = slow.core.state().pages.values();
    assert!(pages.any(|live| live.page.url == OTHER));
}

#[test]
fn a_page_that_objects_after_the_user_stayed_is_kept_without_a_word() {
    let mut slow = slow();
    slow.quit();
    let link = SystemEvent::AddressesReceived(vec![OTHER.into()]);
    slow.core.handle(Event::System(link), START);
    let (request, tab) = (RequestId(1), slow.tab);
    let objects = Event::Engine(EngineEvent::LeavePageAsked { request, tab });
    let leave = false;
    let answer = Effect::Engine(EngineRequest::AnswerLeavePage { request, leave });
    assert!(slow.core.handle(objects, START).contains(&answer));
    assert_eq!(slow.core.state().prompts, []);
}
