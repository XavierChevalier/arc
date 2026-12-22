//! Names of rows, and addresses given to the clipboard.

use super::{PAGE, open_as};
use solstice_application::effect::SystemRequest;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::Message;
use solstice_application::internal_page::{InternalPage, SettingsSection};
use solstice_application::ports::engine::EngineEvent;
use solstice_application::ports::system::ClipboardContent;
use solstice_domain::ids::TabId;
use solstice_domain::page::{ConnectionSecurity, Disposition};
use solstice_testkit::browser::Browser;

fn title(browser: &Browser, tab: TabId) -> String {
    let workspace = &browser.state().workspace;
    workspace.display_title(tab).unwrap().into_owned()
}

fn copied(browser: &mut Browser) -> String {
    match &browser.take_system_requests()[..] {
        [SystemRequest::Copy(ClipboardContent::Text(text))] => text.clone(),
        other => panic!("nothing was copied: {other:?}"),
    }
}

fn tidy_titles(browser: &mut Browser, tidy: bool) {
    let mut settings = (*browser.state().settings).clone();
    settings.tidy_tab_titles = tidy;
    browser.send(SettingsCommand::Replace(Box::new(settings)));
}

#[test]
fn a_name_given_by_the_user_wins_over_the_title() {
    let mut browser = Browser::new();
    let tab = browser.open_titled(PAGE, "Example");
    let (item, name) = (tab.into(), "Mine".into());
    browser.send(TabCommand::Rename { item, name });
    let renamed = "Another title".into();
    browser.report(EngineEvent::TitleChanged {
        tab,
        title: renamed,
    });
    assert_eq!(title(&browser, tab), "Mine");
    let name = " ".into();
    browser.send(TabCommand::Rename { item, name });
    assert_eq!(title(&browser, tab), "Another title");
}

#[test]
fn long_titles_are_tidied_when_the_user_wants_it() {
    let mut browser = Browser::new();
    let url = "https://www.docs.example/";
    let tab = browser.open_titled(url, "(3) Borrowing \u{2013} Docs");
    browser.arrange(|state| state.settings.tidy_tab_titles = false);
    browser.report(EngineEvent::TitleChanged {
        tab,
        title: "(3) Borrowing \u{2013} Docs".into(),
    });
    assert_eq!(title(&browser, tab), "(3) Borrowing \u{2013} Docs");
    browser.arrange(|state| state.settings.tidy_tab_titles = true);
    browser.report(EngineEvent::TitleChanged {
        tab,
        title: "(4) Borrowing \u{2013} Docs".into(),
    });
    assert_eq!(title(&browser, tab), "Borrowing");
}

#[test]
fn a_page_of_the_browser_names_its_tab() {
    let mut browser = Browser::new();
    let settings = InternalPage::Settings(SettingsSection::General).url();
    open_as(&mut browser, &settings, Disposition::NewTab);
    let tab = browser.active_tab().unwrap();
    let name = title(&browser, tab);
    assert!(!name.is_empty() && !name.contains("://"), "{name}");
}

#[test]
fn a_tab_goes_back_to_the_address_it_was_pinned_with() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.send(TabCommand::TogglePin(tab.into()));
    browser.load(tab, "https://example.com/deep/inside", "Inside");
    browser.send(TabCommand::ReturnHome(tab));
    assert_eq!(browser.engine().page(tab).unwrap().url, PAGE);
}

#[test]
fn an_unloaded_tab_goes_home_as_well() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.send(TabCommand::TogglePin(tab.into()));
    browser.load(tab, "https://example.com/deep/inside", "Inside");
    browser.send(TabCommand::Unload(tab));
    browser.send(TabCommand::ReturnHome(tab));
    assert_eq!(browser.engine().page(tab).unwrap().url, PAGE);
}

#[test]
fn the_current_address_can_become_the_home_of_a_tab() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.send(TabCommand::TogglePin(tab.into()));
    browser.load(tab, "https://example.com/deep", "Deep");
    browser.send(TabCommand::SetHome(tab));
    let home = browser.state().workspace.tab(tab).unwrap().home_url.clone();
    assert_eq!(home.as_deref(), Some("https://example.com/deep"));
}

#[test]
fn an_address_is_copied_as_it_is_or_without_what_follows_people() {
    let mut browser = Browser::new();
    let url = "https://example.com/?id=1&utm_source=letter";
    let tab = browser.open(url);
    browser.take_effects();
    browser.send(TabCommand::CopyAddress(tab));
    assert_eq!(copied(&mut browser), url);
    assert_eq!(browser.window().toasts[0].message, Message::AddressCopied);
    browser.send(TabCommand::CopyCleanAddress(tab));
    assert_eq!(copied(&mut browser), "https://example.com/?id=1");
}

#[test]
fn a_link_is_copied_as_markdown_with_the_whole_title() {
    let mut browser = Browser::new();
    let tab = browser.open_titled(PAGE, "Weather in Paris - Example");
    browser.take_effects();
    browser.send(TabCommand::CopyMarkdown(tab));
    let expected = "[Weather in Paris - Example](https://example.com/)";
    assert_eq!(copied(&mut browser), expected);
    assert_eq!(browser.window().toasts[0].message, Message::MarkdownCopied);
}

#[test]
fn rows_follow_at_once_a_change_of_mind_about_long_titles() {
    let mut browser = Browser::new();
    let long = "(3) Borrowing \u{2013} Docs";
    let tab = browser.open_titled("https://www.docs.example/", long);
    for (tidy, expected) in [(false, long), (true, "Borrowing")] {
        tidy_titles(&mut browser, tidy);
        assert_eq!(title(&browser, tab), expected);
    }
}

#[test]
fn a_change_of_mind_about_long_titles_spares_a_page_that_has_not_told_its_own() {
    let mut browser = Browser::new();
    let tab = browser.open_titled(PAGE, "Example");
    browser.report(EngineEvent::Navigated {
        tab,
        url: "https://example.com/next".into(),
        in_page: false,
        security: ConnectionSecurity::Secure,
    });
    tidy_titles(&mut browser, false);
    assert_eq!(title(&browser, tab), "Example");
}
