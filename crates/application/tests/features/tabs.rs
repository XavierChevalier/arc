//! Opening tabs and choosing which one is on screen.

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod aging;
mod arranging;
mod clearing;
mod closing;
mod naming;
mod undoing;

use solstice_application::Effect;
use solstice_application::effect::SystemRequest;
use solstice_application::features::prompts::PageQuestion;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::features::windows::WindowCommand;
use solstice_application::internal_page::{InternalPage, SettingsSection};
use solstice_application::ports::engine::{EngineRequest, StorageKind};
use solstice_application::state::WindowKind;
use solstice_domain::ids::{ItemId, SpaceId, TabId};
use solstice_domain::page::Disposition;
use solstice_domain::workspace::{ArchiveAfter, Destination, NewSpace, SplitSide};
use solstice_testkit::browser::Browser;

const PAGE: &str = "https://example.com/";

fn open_as(browser: &mut Browser, url: &str, disposition: Disposition) {
    let url = url.into();
    browser.send(TabCommand::Open { url, disposition });
}

fn today(browser: &Browser) -> Vec<ItemId> {
    let space = browser.window().space;
    let workspace = browser.state().workspace_of(browser.window());
    workspace.space(space).unwrap().today.clone()
}

fn pinned(browser: &Browser) -> Vec<ItemId> {
    let space = browser.window().space;
    let workspace = &browser.state().workspace;
    workspace.space(space).unwrap().pinned.clone()
}

fn archive(browser: &Browser) -> Vec<TabId> {
    let archive = browser.state().workspace.archive();
    archive.iter().map(|entry| entry.tab.id).collect()
}

fn items(tabs: impl IntoIterator<Item = TabId>) -> Vec<ItemId> {
    tabs.into_iter().map(ItemId::from).collect()
}

/// Adds a space; it has a profile of its own unless it shares the first one.
pub(crate) fn add_space(browser: &mut Browser, name: &str, shared_profile: bool) -> SpaceId {
    let mut space = SpaceId(0);
    browser.arrange(|state| {
        let mut ids = solstice_domain::ids::IdSequence::default();
        ids.skip_past(500 + state.workspace.spaces().len() as u64 * 100);
        let first = state.workspace.profiles()[0].id;
        let profile = if shared_profile {
            first
        } else {
            let archive_after = ArchiveAfter::default();
            let all = &mut *state.workspace;
            all.create_profile(&mut ids, name, archive_after).unwrap()
        };
        let new = NewSpace {
            name: name.into(),
            icon: String::new(),
            theme: solstice_domain::theme::SpaceTheme::default(),
            profile,
        };
        space = state.workspace.create_space(&mut ids, new).unwrap();
    });
    space
}

#[test]
fn a_new_tab_goes_to_the_top_of_the_day() {
    let mut browser = Browser::new();
    let first = browser.open("https://one.example/");
    let second = browser.open("https://two.example/");
    assert_eq!(today(&browser), items([second, first]));
}

#[test]
fn a_background_tab_goes_just_after_its_opener() {
    let mut browser = Browser::new();
    let below = browser.open("https://below.example/");
    let opener = browser.open(PAGE);
    let above = browser.open("https://above.example/");
    browser.activate(opener);
    open_as(
        &mut browser,
        "https://new.example/",
        Disposition::BackgroundTab,
    );
    let rows = today(&browser);
    assert_eq!(rows.len(), 4);
    assert_eq!(
        [rows[0], rows[1], rows[3]],
        [above.into(), opener.into(), below.into()]
    );
}

#[test]
fn a_background_tab_opened_from_a_split_goes_after_the_whole_split() {
    let mut browser = Browser::new();
    let left = browser.open("https://left.example/");
    let right = browser.open("https://right.example/");
    browser.send(solstice_application::features::splits::SplitCommand::With {
        target: left.into(),
        tab: right,
        side: SplitSide::Right,
    });
    open_as(&mut browser, PAGE, Disposition::BackgroundTab);
    let rows = today(&browser);
    assert!(
        matches!(rows[..], [ItemId::Split(_), ItemId::Tab(_)]),
        "{rows:?}"
    );
}

#[test]
fn an_address_for_the_current_tab_replaces_its_page() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.take_effects();
    open_as(&mut browser, "https://example.org/", Disposition::Current);
    let url = "https://example.org/".into();
    let navigate = Effect::Engine(EngineRequest::Navigate { tab, url });
    assert_eq!(browser.take_effects(), [navigate]);
    assert_eq!(today(&browser), items([tab]));
}

#[test]
fn without_a_current_tab_the_address_opens_a_tab() {
    let mut browser = Browser::new();
    open_as(&mut browser, PAGE, Disposition::Current);
    let tab = browser.active_tab().unwrap();
    assert_eq!(browser.engine().page(tab).unwrap().url, PAGE);
}

#[test]
fn a_page_of_the_browser_is_not_replaced_by_an_address() {
    let mut browser = Browser::new();
    let settings = InternalPage::Settings(SettingsSection::General).url();
    open_as(&mut browser, &settings, Disposition::NewTab);
    let settings = browser.active_tab().unwrap();
    open_as(&mut browser, PAGE, Disposition::Current);
    assert_ne!(browser.active_tab(), Some(settings));
    assert_eq!(today(&browser).len(), 2);
}

#[test]
fn a_page_of_the_browser_has_one_tab_and_no_live_page() {
    let mut browser = Browser::new();
    let general = InternalPage::Settings(SettingsSection::General).url();
    let search = InternalPage::Settings(SettingsSection::Search);
    open_as(&mut browser, &general, Disposition::NewTab);
    let tab = browser.active_tab().unwrap();
    browser.open(PAGE);
    open_as(&mut browser, &search.url(), Disposition::NewTab);
    assert_eq!(browser.active_tab(), Some(tab));
    assert_eq!(browser.state().internal_page(tab), Some(search));
    assert!(browser.engine().page(tab).is_none());
}

#[test]
fn an_address_of_the_browser_that_leads_nowhere_is_refused() {
    let mut browser = Browser::new();
    open_as(&mut browser, "solstice://nowhere/", Disposition::NewTab);
    assert_eq!(today(&browser), []);
    let refused = Message::Problem(Problem::AddressRefused);
    assert_eq!(browser.window().toasts[0].message, refused);
}

#[test]
fn an_address_for_another_application_is_offered_over_the_current_tab() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    open_as(&mut browser, "mailto:ada@example.com", Disposition::NewTab);
    let url = "mailto:ada@example.com".into();
    let prompt = browser.state().prompt_for(tab).unwrap();
    let origin = Some("https://example.com".into());
    let question = PageQuestion::OpenApplication { url, origin };
    assert_eq!(prompt.question, question);
    assert_eq!(today(&browser), items([tab]));
}

#[test]
fn without_a_tab_to_ask_over_the_other_application_opens() {
    let mut browser = Browser::new();
    browser.take_effects();
    open_as(&mut browser, "mailto:ada@example.com", Disposition::NewTab);
    let open = SystemRequest::OpenAddress("mailto:ada@example.com".into());
    assert_eq!(browser.take_system_requests(), [open]);
}

#[test]
fn a_new_window_gets_the_address_in_its_first_tab() {
    let mut browser = Browser::new();
    let first = browser.window_id();
    browser.open(PAGE);
    open_as(&mut browser, "https://example.org/", Disposition::NewWindow);
    assert_ne!(browser.window_id(), first);
    assert_eq!(browser.window().kind, WindowKind::Main);
    let shown = browser.active_tab().unwrap();
    assert_eq!(
        browser.engine().page(shown).unwrap().url,
        "https://example.org/"
    );
}

#[test]
fn a_new_window_opened_from_a_private_one_is_private() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    browser.open(PAGE);
    open_as(&mut browser, "https://example.org/", Disposition::NewWindow);
    assert_eq!(browser.window().kind, WindowKind::Private);
    let shown = browser.active_tab().unwrap();
    let storage = browser.engine().page(shown).unwrap().storage;
    assert!(matches!(storage, StorageKind::Ephemeral(_)));
}

#[test]
fn choosing_a_tab_of_another_space_goes_there() {
    let mut browser = Browser::new();
    let home = browser.window().space;
    let here = browser.open(PAGE);
    let work = add_space(&mut browser, "Work", true);
    let there = browser.open("https://work.example/");
    let to = Destination::Today {
        space: work,
        index: 0,
    };
    browser.send(TabCommand::Move {
        items: items([there]),
        to,
    });
    browser.activate(there);
    assert_eq!(browser.window().space, work);
    browser.activate(here);
    assert_eq!(browser.window().space, home);
}

#[test]
fn a_favourite_is_shown_without_leaving_the_space() {
    let mut browser = Browser::new();
    let favourite = browser.open(PAGE);
    browser.send(TabCommand::ToggleFavorite(favourite));
    let work = add_space(&mut browser, "Work", true);
    let tab = browser.open("https://work.example/");
    browser.send(TabCommand::MoveToSpace {
        items: items([tab]),
        space: work,
    });
    browser.activate(tab);
    browser.activate(favourite);
    assert_eq!(browser.window().space, work);
    assert_eq!(browser.active_tab(), Some(favourite));
}

#[test]
fn a_split_comes_back_with_the_pane_used_last() {
    let mut browser = Browser::new();
    let left = browser.open("https://left.example/");
    let right = browser.open("https://right.example/");
    browser.send(solstice_application::features::splits::SplitCommand::With {
        target: left.into(),
        tab: right,
        side: SplitSide::Right,
    });
    browser.activate(left);
    let split = browser.state().workspace.split_of(left).unwrap().id;
    browser.open(PAGE);
    browser.activate(split);
    assert_eq!(browser.active_tab(), Some(left));
    assert_eq!(browser.engine().visible_pages(), [left, right]);
}

#[test]
fn an_unloaded_tab_loads_when_it_is_shown() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.open("https://example.org/");
    browser.send(TabCommand::Unload(tab));
    assert!(browser.engine().page(tab).is_none());
    browser.activate(tab);
    let page = browser.engine().page(tab).unwrap();
    assert_eq!((page.url.as_str(), page.visible), (PAGE, true));
}

#[test]
fn a_page_whose_engine_gave_up_loads_again_when_it_is_on_screen() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.take_effects();
    browser.report(solstice_application::ports::engine::EngineEvent::Closed { tab });
    let opened = browser.take_effects().into_iter().any(|effect| {
        matches!(effect, Effect::Engine(EngineRequest::Open { tab: other, .. }) if other == tab)
    });
    assert!(opened);
}
