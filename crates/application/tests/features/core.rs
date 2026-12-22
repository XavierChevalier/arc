//! What the core does whatever the feature: start, keep the engine in step, save.

use solstice_application::event::WindowEvent;
use solstice_application::features::boards::{BoardCommand, CanvasCommand};
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{EngineEvent, EngineRequest, StorageKind};
use solstice_application::ports::storage::StorageError;
use solstice_application::{Boot, Command, Core, Documents, Effect, Event};
use solstice_domain::geometry::{Point, Size};
use solstice_domain::ids::TabId;
use solstice_domain::page::Disposition;
use solstice_testkit::browser::{Browser, START, TestWords, boot_with};

fn open_in(browser: &mut Browser, disposition: Disposition) {
    browser.send(TabCommand::Open {
        url: "https://example.com/".into(),
        disposition,
    });
}

#[test]
fn the_first_launch_opens_a_window_on_a_named_space() {
    let browser = Browser::new();
    let state = browser.state();
    assert_eq!(state.windows.len(), 1);
    assert_eq!(state.workspace.spaces()[0].name, "Home");
    assert_eq!(state.workspace.profiles()[0].name, "Personal");
}

#[test]
fn the_first_workspace_is_saved_at_once() {
    let browser = Browser::new();
    let saved = browser.documents().workspace.as_ref();
    assert_eq!(saved, Some(&*browser.state().workspace));
}

#[test]
fn what_could_not_be_read_is_told_at_the_start() {
    let error = StorageError::TooRecent("history.db".into());
    let start = |change: fn(&mut Boot)| {
        let mut boot = boot_with(Documents::default());
        change(&mut boot);
        let browser = Browser::boot(boot, START);
        let toasts = browser.window().toasts.iter();
        toasts.map(|toast| toast.message.clone()).collect()
    };
    let told: [Vec<_>; 4] = [
        |_: &mut Boot| {},
        |boot: &mut Boot| boot.recovered = true,
        |boot: &mut Boot| (boot.recovered, boot.started_over) = (true, true),
        |boot: &mut Boot| {
            boot.history_trouble = Some(StorageError::TooRecent("history.db".into()));
        },
    ]
    .map(start);
    let problem = |problem| vec![Message::Problem(problem)];
    let expected = [
        Vec::new(),
        problem(Problem::Recovered),
        problem(Problem::StartedOver),
        problem(Problem::HistoryNotKept(error)),
    ];
    assert_eq!(told, expected);
}

/// The passwords, the history and the cookies are filed under the number of the profile.
#[test]
fn whoever_loses_the_workspace_keeps_the_passwords_and_the_cookies() {
    let mut browser = Browser::new();
    let profile = browser.state().workspace.profiles()[0].id;
    browser.open("https://example.com/");
    browser.send(BoardCommand::Create);
    let documents = Documents {
        workspace: None,
        ..browser.documents().clone()
    };
    assert!(!documents.boards.is_empty());
    let browser = Browser::with_documents(documents);
    assert_eq!(browser.state().workspace.profiles()[0].id, profile);
}

#[test]
fn an_opened_tab_is_shown_by_the_engine_at_the_size_of_the_card() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    let card = browser.state().layout(browser.window()).card;
    let page = browser.engine().page(tab).unwrap();
    assert_eq!(page.url, "https://example.com/");
    assert!(page.visible);
    assert_eq!(page.size, Size::new(card.width, card.height));
}

#[test]
fn only_the_tab_on_screen_paints() {
    let mut browser = Browser::new();
    let first = browser.open("https://one.example/");
    let second = browser.open("https://two.example/");
    assert_eq!(browser.engine().visible_pages(), [second]);
    browser.activate(first);
    assert_eq!(browser.engine().visible_pages(), [first]);
    assert_eq!(browser.engine().open_pages(), [first, second]);
}

#[test]
fn a_background_tab_loads_without_being_shown() {
    let mut browser = Browser::new();
    let shown = browser.open("https://example.org/");
    open_in(&mut browser, Disposition::BackgroundTab);
    assert_eq!(browser.active_tab(), Some(shown));
    assert_eq!(browser.engine().open_pages().len(), 2);
    assert_eq!(browser.engine().visible_pages(), [shown]);
}

#[test]
fn pages_follow_the_size_of_the_window() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    let before = browser.engine().page(tab).unwrap().size;
    let window = browser.window_id();
    browser.handle(Event::Window(
        window,
        WindowEvent::Resized {
            size: Size::new(1_480.0, 900.0),
            scale: 2.0,
        },
    ));
    let page = browser.engine().page(tab).unwrap();
    assert_eq!(
        page.size,
        Size::new(before.width + 200.0, before.height + 100.0)
    );
    assert!((page.scale - 2.0).abs() < f32::EPSILON);
}

#[test]
fn nothing_is_asked_when_nothing_changes() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    browser.take_effects();
    let window = browser.window_id();
    let size = browser.window().size;
    browser.handle(Event::Window(
        window,
        WindowEvent::Resized { size, scale: 1.0 },
    ));
    assert_eq!(browser.take_effects(), []);
}

#[test]
fn a_page_is_opened_before_any_other_order_about_it() {
    let mut browser = Browser::new();
    browser.take_effects();
    open_in(&mut browser, Disposition::NewTab);
    let first = browser
        .take_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Engine(request) => Some(request),
            _ => None,
        });
    assert!(
        matches!(first, Some(EngineRequest::Open { .. })),
        "{first:?}"
    );
}

#[test]
fn a_relaunch_brings_back_the_tab_on_screen() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    let browser = browser.relaunch();
    assert_eq!(browser.active_tab(), Some(tab));
    assert_eq!(browser.engine().visible_pages(), [tab]);
}

#[test]
fn new_things_never_take_the_identifier_of_saved_ones() {
    let mut browser = Browser::new();
    let before = browser.open("https://example.com/");
    let mut browser = browser.relaunch();
    let after = browser.open("https://example.org/");
    assert!(after > before);
}

#[test]
fn private_windows_keep_everything_in_memory() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let tab = browser.open("https://secret.example/");
    let storage = browser.engine().page(tab).unwrap().storage;
    assert!(matches!(storage, StorageKind::Ephemeral(_)), "{storage:?}");
    assert!(browser.state().workspace.tab(tab).is_none());
    let saved = format!("{:?}", browser.documents());
    assert!(!saved.contains("secret.example"));
}

#[test]
fn dangerous_addresses_are_refused() {
    for url in [
        "javascript:alert(1)",
        "chrome://settings",
        "data:text/html,x",
    ] {
        let mut browser = Browser::new();
        browser.send(TabCommand::Open {
            url: url.into(),
            disposition: Disposition::NewTab,
        });
        assert_eq!(browser.engine().open_pages(), [], "{url}");
        assert_eq!(browser.window().toasts.len(), 1, "{url}");
    }
}

#[test]
fn closing_the_last_window_quits_and_keeps_the_session() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    browser.take_effects();
    browser.send(WindowCommand::Close);
    assert_eq!(browser.take_effects().last(), Some(&Effect::Quit));
    assert_eq!(browser.relaunch().active_tab(), Some(tab));
}

/// The engine takes its time to close a page, and has no room for two in the same tab.
#[test]
fn a_page_wanted_again_opens_once_the_previous_one_is_gone() {
    let (mut core, _) = Core::new(boot_with(Documents::default()), Box::new(TestWords), START);
    let window = core.state().front_window().unwrap();
    let open = TabCommand::Open {
        url: "https://example.com/".into(),
        disposition: Disposition::NewTab,
    };
    core.handle(Event::Command(window, Command::Tab(open)), START);
    let tab = core
        .state()
        .active_tab(core.state().window(window).unwrap());
    let tab = tab.unwrap();
    let close = Effect::Engine(EngineRequest::Close { tab });

    let page = core.state().page(tab).unwrap().clone();
    let closing = core.arrange(START, |state| {
        state.pages.remove(&tab);
    });
    assert!(closing.contains(&close));

    let wanted = core.arrange(START, |state| {
        state.pages.insert(tab, page);
    });
    assert!(!wanted.iter().any(|effect| opens(effect, tab)));

    let gone = Event::Engine(EngineEvent::Closed { tab });
    let effects = core.handle(gone, START);
    assert_eq!(effects.iter().filter(|e| opens(e, tab)).count(), 1);
    assert!(core.state().page(tab).is_some());
}

fn opens(effect: &Effect, tab: TabId) -> bool {
    matches!(effect, Effect::Engine(EngineRequest::Open { tab: opened, .. }) if *opened == tab)
}

#[test]
fn a_page_on_screen_that_left_by_itself_opens_again_without_being_asked_to_close() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    browser.take_effects();
    browser.report(EngineEvent::Closed { tab });
    let effects = browser.take_effects();
    assert!(!effects.contains(&Effect::Engine(EngineRequest::Close { tab })));
    assert!(effects.iter().any(|effect| opens(effect, tab)));
}

#[test]
fn what_did_not_change_is_not_written_again() {
    let documents = Browser::new().documents().clone();
    let (mut core, _) = Core::new(boot_with(documents), Box::new(TestWords), START);
    core.handle(Event::Tick, START);
    let effects = core.handle(Event::Tick, START);
    let saved = effects.iter().find(|e| matches!(e, Effect::Save(_)));
    assert_eq!(saved, None);
}

#[test]
fn looking_at_a_board_does_not_write_it() {
    let mut browser = Browser::new();
    browser.send(BoardCommand::Create);
    let documents = browser.documents().clone();
    let id = documents.boards[0].id;
    let (mut core, _) = Core::new(boot_with(documents), Box::new(TestWords), START);
    let window = core.state().front_window().unwrap();
    let mut send = |command| {
        let command = Command::Board(command);
        core.handle(Event::Command(window, command), START)
    };
    send(BoardCommand::Open(id));
    let effects = send(BoardCommand::On(
        id,
        CanvasCommand::Pan(Point::new(9.0, 9.0)),
    ));
    let saved = effects.iter().find(|e| matches!(e, Effect::Save(_)));
    assert_eq!(saved, None);
}
