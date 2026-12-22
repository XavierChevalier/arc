//! What pages open: tabs, previews, windows, other applications.

use super::PAGE;
use solstice_application::Command;
use solstice_application::event::{Event, WindowEvent};
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::prompts::PageQuestion;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Offer, Problem, ToastCommand};
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{EngineEvent, StorageKind};
use solstice_application::state::WindowKind;
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::page::Disposition;
use solstice_testkit::browser::Browser;

const LINK: &str = "https://link.example/";

fn request(opener: TabId, url: &str, disposition: Disposition, user_gesture: bool) -> EngineEvent {
    let url = url.into();
    EngineEvent::OpenRequested {
        opener,
        url,
        disposition,
        user_gesture,
    }
}

fn follow(browser: &mut Browser, opener: TabId, url: &str, disposition: Disposition) {
    browser.report(request(opener, url, disposition, true));
}

fn url_of(browser: &Browser, tab: TabId) -> String {
    browser.engine().page(tab).unwrap().url.clone()
}

#[test]
fn a_link_opens_a_tab_in_front_or_behind() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    follow(&mut browser, opener, LINK, Disposition::BackgroundTab);
    assert_eq!(browser.active_tab(), Some(opener));
    assert_eq!(browser.engine().open_pages().len(), 2);
    follow(&mut browser, opener, LINK, Disposition::NewTab);
    let shown = browser.active_tab().unwrap();
    assert_ne!(shown, opener);
    assert_eq!(url_of(&browser, shown), LINK);
}

#[test]
fn a_page_cannot_open_anything_without_a_click() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    browser.report(request(opener, LINK, Disposition::NewTab, false));
    assert_eq!(browser.engine().open_pages(), [opener]);
    let toast = browser.window().toasts[0].clone();
    let host = "example.com".into();
    assert_eq!(toast.message, Message::PopupBlocked { host });
    assert_eq!(toast.offer.as_ref().unwrap().0, Offer::Open);
    browser.send(ToastCommand::Act(toast.id));
    assert_eq!(url_of(&browser, browser.active_tab().unwrap()), LINK);
}

#[test]
fn a_link_out_of_a_pinned_tab_floats_over_it() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    browser.send(TabCommand::TogglePin(opener.into()));
    follow(&mut browser, opener, LINK, Disposition::Preview);
    let preview = browser.window().preview.unwrap();
    assert_eq!(preview.opener, Some(opener));
    assert_eq!(url_of(&browser, preview.tab), LINK);
    assert_eq!(browser.active_tab(), Some(opener));
}

#[test]
fn a_page_cannot_lead_to_what_the_browser_keeps_for_itself() {
    for url in [
        "solstice://settings/",
        "file:///etc/passwd",
        "javascript:alert(1)",
    ] {
        let mut browser = Browser::new();
        let opener = browser.open(PAGE);
        follow(&mut browser, opener, url, Disposition::NewTab);
        assert_eq!(browser.active_tab(), Some(opener), "{url}");
        let refused = Message::Problem(Problem::AddressRefused);
        assert_eq!(browser.window().toasts[0].message, refused, "{url}");
    }
}

#[test]
fn the_source_of_a_page_opens_only_for_that_page() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    follow(
        &mut browser,
        opener,
        "view-source:https://other.example/",
        Disposition::NewTab,
    );
    assert_eq!(browser.active_tab(), Some(opener));
    follow(
        &mut browser,
        opener,
        "view-source:https://example.com/",
        Disposition::NewTab,
    );
    let source = browser.active_tab().unwrap();
    assert_eq!(url_of(&browser, source), "view-source:https://example.com/");
}

#[test]
fn developer_tools_open_beside_the_page_and_leave_with_it() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    let tools = format!("devtools://inspect/{}", opener.0);
    follow(&mut browser, opener, &tools, Disposition::Split);
    let split = browser.state().workspace.split_of(opener).unwrap().clone();
    let tools_tab = split.panes[1];
    assert_eq!(url_of(&browser, tools_tab), tools);
    browser.report(EngineEvent::Closed { tab: tools_tab });
    assert!(browser.state().workspace.split_of(opener).is_none());
    assert_eq!(browser.state().workspace.archive(), []);
    assert_eq!(browser.active_tab(), Some(opener));
}

#[test]
fn developer_tools_of_another_page_are_refused() {
    let mut browser = Browser::new();
    let victim = browser.open("https://bank.example/");
    let opener = browser.open(PAGE);
    let tools = format!("devtools://inspect/{}", victim.0);
    follow(&mut browser, opener, &tools, Disposition::Split);
    assert_eq!(browser.engine().open_pages(), [victim, opener]);
}

#[test]
fn developer_tools_of_a_favourite_get_a_window() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    browser.send(TabCommand::ToggleFavorite(opener));
    let tools = format!("devtools://inspect/{}", opener.0);
    follow(&mut browser, opener, &tools, Disposition::Split);
    assert_eq!(browser.window().kind, WindowKind::Mini);
    assert_eq!(url_of(&browser, browser.window().mini_tab.unwrap()), tools);
}

#[test]
fn developer_tools_that_are_open_come_back_on_screen() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    let url = format!("devtools://inspect/{}", opener.0);
    follow(&mut browser, opener, &url, Disposition::Split);
    let split = browser.state().workspace.split_of(opener).unwrap();
    let tools = split.panes[1];
    browser.send(SplitCommand::Detach(tools));
    browser.activate(opener);
    follow(&mut browser, opener, &url, Disposition::Split);
    assert_eq!(browser.active_tab(), Some(tools));
    assert_eq!(browser.engine().open_pages(), [opener, tools]);
}

#[test]
fn developer_tools_in_a_window_of_their_own_come_to_the_front() {
    let mut browser = Browser::new();
    let main = browser.window_id();
    let opener = browser.open(PAGE);
    browser.send(TabCommand::ToggleFavorite(opener));
    let url = format!("devtools://inspect/{}", opener.0);
    follow(&mut browser, opener, &url, Disposition::Split);
    let tools = browser.window_id();
    browser.handle(Event::Window(main, WindowEvent::Focused(true)));
    assert_eq!(browser.window_id(), main);
    follow(&mut browser, opener, &url, Disposition::Split);
    assert_eq!(browser.window_id(), tools);
    assert_eq!(browser.engine().open_pages().len(), 2);
}

#[test]
fn developer_tools_do_not_outlive_the_session() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    let tools = format!("devtools://inspect/{}", opener.0);
    follow(&mut browser, opener, &tools, Disposition::Split);
    let browser = browser.relaunch();
    let workspace = &browser.state().workspace;
    assert!(workspace.tabs().all(|tab| tab.id == opener));
    assert_eq!(browser.active_tab(), Some(opener));
}

#[test]
fn another_application_opens_only_with_the_agreement_of_the_user() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.take_effects();
    let url = String::from("zoommtg://join?id=1");
    let origin = Some("https://example.com".to_owned());
    let asked = EngineEvent::ExternalProtocol {
        tab,
        url: url.clone(),
        origin: origin.clone(),
        user_gesture: true,
    };
    browser.report(asked.clone());
    // A script insists.
    browser.report(asked);
    assert_eq!(browser.take_system_requests(), []);
    let prompts = &browser.state().prompts;
    assert_eq!(prompts.len(), 1);
    let question = PageQuestion::OpenApplication { url, origin };
    assert_eq!(prompts[0].question, question);
}

#[test]
fn what_a_private_page_opens_is_private() {
    use Disposition as D;
    for disposition in [
        D::NewTab,
        D::BackgroundTab,
        D::MiniWindow,
        D::NewWindow,
        D::Split,
    ] {
        let mut browser = Browser::new();
        browser.open("https://public.example/");
        browser.send(WindowCommand::NewPrivate);
        let opener = browser.open(PAGE);
        follow(&mut browser, opener, LINK, disposition);
        let opened = browser.engine().open_pages().into_iter().last().unwrap();
        assert_eq!(url_of(&browser, opened), LINK);
        let storage = browser.engine().page(opened).unwrap().storage;
        assert!(
            matches!(storage, StorageKind::Ephemeral(_)),
            "{disposition:?}"
        );
        assert!(browser.state().workspace.tab(opened).is_none());
    }
}

#[test]
fn a_private_page_opens_beside_itself_even_from_behind_another_window() {
    let mut browser = Browser::new();
    let main = browser.window_id();
    browser.send(WindowCommand::NewPrivate);
    let opener = browser.open(PAGE);
    browser.send(WindowCommand::Focus(main));
    follow(&mut browser, opener, LINK, Disposition::BackgroundTab);
    let private = browser.state().private.as_ref().unwrap();
    let today = private.spaces()[0].today.clone();
    assert_eq!(today.len(), 2);
    assert_eq!(today[0], ItemId::from(opener));
}

#[test]
fn a_link_chosen_in_a_menu_opens_where_the_user_wants() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let (url, disposition) = (LINK.into(), Disposition::MiniWindow);
    browser.send(Command::Page(
        tab,
        PageCommand::OpenLink { url, disposition },
    ));
    assert_eq!(browser.window().kind, WindowKind::Mini);
    assert_eq!(url_of(&browser, browser.window().mini_tab.unwrap()), LINK);
}
