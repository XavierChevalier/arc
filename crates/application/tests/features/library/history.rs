//! The history.

use super::*;

fn searches(browser: &mut Browser) -> Vec<(AskId, HistoryQuery)> {
    let requests = browser.take_history_requests().into_iter();
    requests
        .filter_map(|request| match request {
            HistoryRequest::Search { ask, query } => Some((ask, query)),
            _ => None,
        })
        .collect()
}

fn last_ask(browser: &mut Browser) -> AskId {
    searches(browser).last().expect("a search was sent").0
}

fn deletions(browser: &mut Browser) -> Vec<HistoryDeletion> {
    let requests = browser.take_history_requests().into_iter();
    requests
        .filter_map(|request| match request {
            HistoryRequest::Delete { what, .. } => Some(what),
            _ => None,
        })
        .collect()
}

fn entry(id: i64, url: &str) -> HistoryEntry {
    HistoryEntry {
        id,
        url: url.into(),
        title: String::new(),
        favicon: None,
        profile: ProfileId(1),
        visited_at: Timestamp(id),
        visit_count: 1,
    }
}

/// The storage answers with entries that have these identifiers.
fn answer(browser: &mut Browser, ask: AskId, ids: &[i64], next: Option<HistoryCursor>) {
    let entries = ids
        .iter()
        .map(|id| entry(*id, &format!("https://site{id}.example/")))
        .collect();
    let page = HistoryPage { entries, next };
    browser.storage(StorageEvent::HistoryFound { ask, page });
}

fn listed(browser: &Browser) -> Vec<i64> {
    let entries = browser.state().library.history.entries.iter();
    entries.map(|entry| entry.id).collect()
}

fn open(browser: &mut Browser) {
    browser.send(LibraryCommand::Open(LibrarySection::History));
}

/// The library, showing entries 3, 2 and 1.
fn loaded() -> Browser {
    let mut browser = Browser::new();
    open(&mut browser);
    let ask = last_ask(&mut browser);
    answer(&mut browser, ask, &[3, 2, 1], None);
    browser
}

#[test]
fn opening_the_section_loads_the_latest_visits_of_the_profile() {
    let mut browser = Browser::new();
    open(&mut browser);
    let expected = InternalPage::Library(LibrarySection::History);
    assert_eq!(page_on_screen(&browser), Some(expected));
    let found = searches(&mut browser);
    let [(ask, query)] = found.as_slice() else {
        panic!("one search is enough: {found:?}");
    };
    assert_eq!(query.profile, profile(&browser));
    assert_eq!((query.text.as_str(), query.after), ("", None));
    assert!(browser.state().library.history.loading);
    answer(&mut browser, *ask, &[2, 1], None);
    assert_eq!(listed(&browser), [2, 1]);
    assert!(!browser.state().library.history.loading);
    assert!(!browser.state().library.history.has_more());
}

#[test]
fn the_rest_is_loaded_piece_by_piece() {
    let mut browser = Browser::new();
    open(&mut browser);
    let ask = last_ask(&mut browser);
    let cursor = HistoryCursor {
        visited_at: Timestamp(8),
        id: 8,
    };
    answer(&mut browser, ask, &[9, 8], Some(cursor));
    assert!(browser.state().library.history.has_more());

    browser.send(HistoryCommand::LoadMore);
    browser.send(HistoryCommand::LoadMore);
    let found = searches(&mut browser);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].1.after, Some(cursor));
    answer(&mut browser, found[0].0, &[7], None);
    assert_eq!(listed(&browser), [9, 8, 7]);

    browser.send(HistoryCommand::LoadMore);
    assert_eq!(searches(&mut browser), []);
}

#[test]
fn only_the_answer_to_the_last_search_counts() {
    let mut browser = loaded();
    browser.send(HistoryCommand::Search("br".into()));
    let first = last_ask(&mut browser);
    browser.send(HistoryCommand::Search("bread".into()));
    let found = searches(&mut browser);
    assert_eq!(found[0].1.text, "bread");
    // The old results are better than an empty page.
    assert_eq!(listed(&browser), [3, 2, 1]);
    answer(&mut browser, first, &[8], None);
    assert_eq!(listed(&browser), [3, 2, 1]);
    answer(&mut browser, found[0].0, &[9], None);
    assert_eq!(listed(&browser), [9]);
}

#[test]
fn another_profile_has_another_history() {
    let mut browser = loaded();
    let library = browser.active_tab().unwrap();
    let personal = profile(&browser);
    browser.send(ProfileCommand::Create {
        name: "Work".into(),
    });
    let work = browser.state().workspace.profiles()[1].id;
    browser.send(SpaceCommand::StartEditing(browser.window().space));
    let Some(Overlay::SpaceEditor(draft)) = &browser.window().overlay else {
        panic!("the editor is open");
    };
    let mut draft = draft.clone();
    draft.profile = work;
    browser.take_effects();
    browser.send(SpaceCommand::Draft(draft));
    assert_eq!(searches(&mut browser), []);

    browser.send(SpaceCommand::SaveDraft);
    assert_eq!(browser.active_tab(), Some(library));
    assert_ne!(profile(&browser), personal);
    // Nothing of the other profile stays in sight in the meantime.
    assert_eq!(listed(&browser), [0; 0]);
    assert_eq!(searches(&mut browser)[0].1.profile, work);
}

#[test]
fn the_history_left_on_screen_is_there_after_a_relaunch() {
    let mut browser = loaded().relaunch();
    assert_eq!(searches(&mut browser).len(), 1);
}

#[test]
fn a_private_window_shows_no_history() {
    let mut browser = loaded();
    browser.send(WindowCommand::NewPrivate);
    browser.send(CommandBarCommand::Close);
    browser.take_effects();
    open(&mut browser);
    browser.send(HistoryCommand::Search("bread".into()));
    browser.send(HistoryCommand::Delete(1));
    browser.send(HistoryCommand::Clear(everything()));
    assert_eq!(browser.window().overlay, None);
    assert!(
        !browser
            .take_effects()
            .iter()
            .any(|effect| matches!(effect, Effect::History(_)))
    );
    assert_eq!(listed(&browser), [0; 0]);
}

#[test]
fn a_forgotten_entry_leaves_the_list_at_once() {
    let mut browser = loaded();
    browser.send(HistoryCommand::Delete(2));
    assert_eq!(listed(&browser), [3, 1]);
    assert_eq!(deletions(&mut browser), [HistoryDeletion::Entry(2)]);
}

#[test]
fn a_site_is_forgotten_with_its_sub_domains_and_nothing_else() {
    let mut browser = Browser::new();
    open(&mut browser);
    let ask = last_ask(&mut browser);
    let page = HistoryPage {
        entries: vec![
            entry(4, "https://example.com/bread"),
            entry(3, "https://www.example.com/"),
            entry(2, "https://notexample.com/"),
            entry(1, "https://example.org/"),
        ],
        next: None,
    };
    browser.storage(StorageEvent::HistoryFound { ask, page });
    browser.send(HistoryCommand::DeleteHost("example.com".into()));
    assert_eq!(listed(&browser), [2, 1]);
    let expected = HistoryDeletion::Host("example.com".into());
    assert_eq!(deletions(&mut browser), [expected]);
}

const fn everything() -> Clearing {
    Clearing {
        range: TimeRange::All,
        history: true,
        site_data: true,
        cache: true,
    }
}

#[test]
fn nothing_is_cleared_before_the_user_agrees() {
    let mut browser = loaded();
    browser.send(HistoryCommand::Clear(everything()));
    let Some(Overlay::Confirm(confirmation)) = &browser.window().overlay else {
        panic!("nothing was asked");
    };
    assert_eq!(confirmation.question, Question::ClearData);
    browser.send(Command::Confirm(false));
    assert_eq!(browser.take_effects(), []);
}

#[test]
fn everything_goes_history_cookies_and_cache() {
    let mut browser = loaded();
    browser.send(HistoryCommand::Clear(everything()));
    browser.send(Command::Confirm(true));
    let clear = Effect::Engine(EngineRequest::ClearData {
        profile: profile(&browser),
        origin: None,
        cookies: true,
        cache: true,
    });
    let effects = browser.take_effects();
    assert!(effects.contains(&clear));
    let history: Vec<_> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::History(request) => Some(request),
            _ => None,
        })
        .collect();
    // The list is asked again, after the deletion.
    assert!(matches!(
        history.as_slice(),
        [
            HistoryRequest::Delete {
                what: HistoryDeletion::Everything,
                ..
            },
            HistoryRequest::Search { .. }
        ]
    ));
    let toast = browser.window().toasts.last().unwrap();
    assert_eq!(toast.message, Message::DataCleared);
}

#[test]
fn a_history_that_could_not_be_cleared_is_not_said_to_be() {
    let mut browser = loaded();
    browser.send(HistoryCommand::Clear(everything()));
    browser.send(Command::Confirm(true));
    let error = StorageError::DiskFull;
    browser.storage(StorageEvent::HistoryRefused(error.clone()));
    let toasts = browser.window().toasts.iter();
    let told: Vec<_> = toasts.map(|toast| toast.message.clone()).collect();
    let problem = Problem::HistoryUnchanged(error);
    assert_eq!(told, [Message::Problem(problem)]);
}

#[test]
fn the_engine_also_forgets_the_visits_when_the_whole_history_goes() {
    let mut browser = loaded();
    browser.send(HistoryCommand::Clear(Clearing {
        site_data: false,
        cache: false,
        ..everything()
    }));
    browser.send(Command::Confirm(true));
    let forget = Effect::Engine(EngineRequest::ClearData {
        profile: profile(&browser),
        origin: None,
        cookies: false,
        cache: false,
    });
    assert!(browser.take_effects().contains(&forget));
}

#[test]
fn the_last_hour_alone_can_be_forgotten() {
    let mut browser = Browser::new();
    browser.send(HistoryCommand::Clear(Clearing {
        range: TimeRange::LastHour,
        history: true,
        site_data: false,
        cache: false,
    }));
    browser.take_effects();
    browser.send(Command::Confirm(true));
    let hour_ago = browser.now().plus(-HOUR);
    let effects = browser.take_effects();
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Engine(_)))
    );
    let Some(Effect::History(HistoryRequest::Delete {
        what: HistoryDeletion::Range { from, until },
        ..
    })) = effects.first()
    else {
        panic!("no range was deleted: {effects:?}");
    };
    assert_eq!(*from, hour_ago);
    assert!(*until > browser.now());
}

#[test]
fn there_is_nothing_to_ask_when_nothing_is_chosen() {
    let mut browser = Browser::new();
    browser.send(HistoryCommand::Clear(Clearing {
        range: TimeRange::All,
        history: false,
        site_data: false,
        cache: false,
    }));
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn a_mini_window_does_not_open_the_library() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewMini);
    open(&mut browser);
    assert_eq!(browser.state().workspace.tab_count(), 0);
}
