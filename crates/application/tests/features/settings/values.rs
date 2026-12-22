use super::*;
use proptest::prelude::*;
use solstice_application::effect::SystemRequest;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::internal_page::{InternalPage, SettingsSection};
use solstice_application::ports::system::{DefaultBrowser, FileDialogKind, SystemEvent};
use solstice_application::ports::vocabulary::Language;
use solstice_application::{AskId, Effect};
use solstice_domain::ids::ProfileId;
use solstice_domain::settings::LanguagePreference;
use solstice_domain::shortcuts::Platform;
use solstice_domain::theme::{Appearance, Scheme};
use std::path::PathBuf;

#[test]
fn a_section_opens_in_the_tab_that_already_shows_the_settings() {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::Open(SettingsSection::General));
    let tab = browser.active_tab().unwrap();
    browser.open("https://example.com/");
    browser.send(SettingsCommand::Open(SettingsSection::Search));
    assert_eq!(browser.active_tab(), Some(tab));
    let page = browser.state().internal_page(tab);
    assert_eq!(page, Some(InternalPage::Settings(SettingsSection::Search)));
}

#[test]
fn a_change_takes_effect_at_once_and_is_saved() {
    let mut browser = Browser::new();
    change(&mut browser, |settings| {
        settings.language = LanguagePreference::French;
        settings.appearance = Appearance::Dark;
        settings.block_trackers = false;
    });
    assert_eq!(browser.state().language(), Language::French);
    assert_eq!(browser.state().scheme(), Scheme::Dark);
    assert!(!browser.engine().policy().block_trackers);
    let browser = browser.relaunch();
    assert_eq!(browser.state().language(), Language::French);
}

#[test]
fn settings_that_did_not_change_are_not_saved_again() {
    let mut browser = Browser::new();
    let before = browser.state().settings.revision();
    change(&mut browser, |_| {});
    assert_eq!(browser.state().settings.revision(), before);
}

#[test]
fn unused_pages_stay_loaded_for_a_reasonable_time() {
    let mut browser = Browser::new();
    change(&mut browser, |settings| settings.discard_after_minutes = 1);
    assert_eq!(settings(&browser).discard_after_minutes, 5);
    change(&mut browser, |settings| {
        settings.discard_after_minutes = u32::MAX;
    });
    assert_eq!(settings(&browser).discard_after_minutes, 24 * 60);
    change(&mut browser, |settings| settings.discard_after_minutes = 0);
    assert_eq!(settings(&browser).discard_after_minutes, 0, "never");
}

#[test]
fn sites_where_trackers_are_allowed_are_hosts_in_order() {
    let mut browser = Browser::new();
    change(&mut browser, |settings| {
        settings.tracker_exceptions = [
            "https://News.example/today?x=1",
            "  ",
            "bank.example",
            "not a site",
            "news.example",
        ]
        .map(String::from)
        .to_vec();
    });
    assert_eq!(
        settings(&browser).tracker_exceptions,
        ["bank.example", "news.example"]
    );
}

#[test]
fn a_profile_that_does_not_exist_is_not_the_default_one() {
    let mut browser = Browser::new();
    let known = browser.state().workspace.profiles()[0].id;
    change(&mut browser, |settings| {
        settings.default_profile = Some(known);
    });
    assert_eq!(settings(&browser).default_profile, Some(known));
    change(&mut browser, |settings| {
        settings.default_profile = Some(ProfileId(9_999));
    });
    assert_eq!(settings(&browser).default_profile, None);
}

fn chosen_directory(browser: &mut Browser) -> (AskId, FileDialogKind, Option<PathBuf>) {
    browser.send(SettingsCommand::ChooseDownloadDirectory);
    let mut requests = browser.take_system_requests().into_iter();
    requests
        .find_map(|request| match request {
            SystemRequest::ShowDialog { ask, dialog } => Some((ask, dialog.kind, dialog.directory)),
            _ => None,
        })
        .expect("a dialog opens")
}

#[test]
fn files_go_to_the_folder_chosen_in_the_dialog() {
    let mut browser = Browser::new();
    let (ask, kind, start) = chosen_directory(&mut browser);
    assert_eq!(kind, FileDialogKind::OpenDirectory);
    assert_eq!(start, Some("/home/ada/Downloads".into()));
    let paths = vec!["/home/ada/Inbox".into()];
    browser.system(SystemEvent::FilesChosen { ask, paths });
    let chosen = settings(&browser).download_directory.clone();
    assert_eq!(chosen, Some("/home/ada/Inbox".into()));
}

#[test]
fn a_cancelled_dialog_keeps_the_folder() {
    let mut browser = Browser::new();
    change(&mut browser, |settings| {
        settings.download_directory = Some("/home/ada/Inbox".into());
    });
    let (ask, ..) = chosen_directory(&mut browser);
    let paths = Vec::new();
    browser.system(SystemEvent::FilesChosen { ask, paths });
    let kept = settings(&browser).download_directory.clone();
    assert_eq!(kept, Some("/home/ada/Inbox".into()));
}

#[test]
fn the_usual_folder_is_not_a_choice_to_remember() {
    let mut browser = Browser::new();
    let (ask, ..) = chosen_directory(&mut browser);
    let paths = vec!["/home/ada/Downloads".into()];
    browser.system(SystemEvent::FilesChosen { ask, paths });
    assert_eq!(settings(&browser).download_directory, None);
}

#[test]
fn becoming_the_default_browser_is_confirmed_when_it_worked() {
    let mut browser = Browser::new();
    browser.take_effects();
    browser.send(SettingsCommand::MakeDefaultBrowser);
    assert_eq!(
        browser.take_effects(),
        [Effect::System(SystemRequest::BecomeDefaultBrowser)]
    );
    browser.system(SystemEvent::DefaultBrowserChecked(DefaultBrowser::Yes));
    assert_eq!(browser.state().default_browser, DefaultBrowser::Yes);
    let messages: Vec<_> = browser
        .window()
        .toasts
        .iter()
        .map(|toast| &toast.message)
        .collect();
    assert_eq!(messages, [&Message::DefaultBrowser]);
}

#[test]
fn a_system_that_refuses_the_default_browser_is_told_with_a_way_out() {
    for answer in [DefaultBrowser::No, DefaultBrowser::Unknown] {
        let mut browser = Browser::new();
        browser.send(SettingsCommand::MakeDefaultBrowser);
        browser.system(SystemEvent::DefaultBrowserChecked(answer));
        let messages = browser.window().toasts.iter().map(|toast| &toast.message);
        let expected = Message::Problem(Problem::NotDefaultBrowser);
        assert_eq!(messages.collect::<Vec<_>>(), [&expected], "{answer:?}");
    }
}

#[test]
fn a_user_who_said_no_to_macos_is_not_told_so() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.environment.platform = Platform::MacOs);
    browser.send(SettingsCommand::MakeDefaultBrowser);
    browser.system(SystemEvent::DefaultBrowserChecked(DefaultBrowser::No));
    assert!(browser.window().toasts.is_empty());
}

#[test]
fn a_check_nobody_asked_for_says_nothing() {
    for answer in [DefaultBrowser::Yes, DefaultBrowser::No] {
        let mut browser = Browser::new();
        browser.system(SystemEvent::DefaultBrowserChecked(answer));
        assert!(browser.window().toasts.is_empty(), "{answer:?}");
    }
}

fn any_text() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z]{1,8}\\.example",
        "https?://[A-Za-z]{1,8}\\.org/[a-z]*",
        ".{0,12}"
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Whatever the page sends, sending it back changes nothing more.
    #[test]
    fn settings_in_range_stay_as_they_are(
        exceptions in proptest::collection::vec(any_text(), 0..6),
        minutes in any::<u32>(),
        engines in proptest::sample::subsequence(vec![0usize, 1, 2, 3, 4, 5], 0..=6),
        default in any_text(),
    ) {
        let mut browser = Browser::new();
        change(&mut browser, |settings| {
            let all = std::mem::take(&mut settings.search_engines);
            settings.search_engines = engines.iter().map(|index| all[*index].clone()).collect();
            settings.tracker_exceptions = exceptions;
            settings.discard_after_minutes = minutes;
            settings.default_search_engine = default;
        });
        let once = settings(&browser).clone();
        prop_assert!(once.engine(&once.default_search_engine).is_some());
        change(&mut browser, |_| {});
        prop_assert_eq!(settings(&browser), &once);
    }
}
