//! The accounts saved for a site, where its login form is filled with another than the usual one.

use crate::stage::situations::{
    around, in_french, in_the_dark, on_stage, on_window, open, pictured, reading,
};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::event::StorageEvent;
use solstice_application::features::browsing::PageMenu;
use solstice_application::features::passwords::PasswordCommand;
use solstice_application::ports::engine::{ContextTarget, EngineEvent};
use solstice_application::ports::storage::VaultState;
use solstice_application::state::WindowKind;
use solstice_domain::credentials::CredentialSummary;
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::ids::{CredentialId, TabId};
use solstice_testkit::browser::{Browser, START};
use solstice_testkit::golden::assert_golden;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{Query, button, role};

const SHOP: &str = "https://shop.example";
/// For Ada, the last one used: the form is filled with it without asking.
const HOME: CredentialId = CredentialId(1);
/// For Grace.
const WORK: CredentialId = CredentialId(2);

const ACCOUNTS: [(&str, &str); 4] = [
    (SHOP, "ada@home.example"),
    (SHOP, "grace@work.example"),
    ("https://members.shop.example", ""),
    ("https://elsewhere.example", "margaret"),
];

/// The login page of a shop where several people have an account.
fn at_the_shop() -> (Browser, TabId) {
    let mut browser = Browser::new();
    let profile = browser.state().workspace.profiles()[0].id;
    let known = ACCOUNTS.iter().zip(1..);
    let known = known.map(|((origin, username), rank)| CredentialSummary {
        id: CredentialId(rank),
        profile,
        origin: (*origin).into(),
        username: (*username).into(),
        updated_at: START.plus(-i64::try_from(rank).unwrap_or_default()),
    });
    let credentials = known.collect();
    browser.storage(StorageEvent::VaultChanged {
        state: VaultState::Ready,
        credentials,
    });
    let tab = open(&mut browser, &format!("{SHOP}/login"), "Sign in");
    asks_who_is_there(&mut browser, tab, SHOP);
    (browser, tab)
}

fn asks_who_is_there(browser: &mut Browser, tab: TabId, origin: &str) {
    let origin = origin.into();
    browser.report(EngineEvent::LoginFormFound { tab, origin });
}

fn accounts() -> Query {
    button("Passwords saved for this site")
}

fn in_mini_window(browser: &mut Browser, tab: TabId) {
    on_window(browser, |window| {
        window.kind = WindowKind::Mini;
        window.mini_tab = Some(tab);
    });
}

fn items(screen: &Screen) -> Vec<String> {
    let items = screen.find_all(role(Role::MenuItem));
    items.into_iter().map(|item| item.name).collect()
}

fn choose(screen: &mut Screen, account: &str) {
    screen.click(role(Role::MenuItem).named(account));
}

fn fill(tab: TabId, credential: CredentialId) -> Command {
    PasswordCommand::Fill { tab, credential }.into()
}

/// Opens the menu of the page over a field, or over nothing.
fn page_menu(editable: bool) -> (Screen, TabId) {
    let (mut browser, tab) = at_the_shop();
    let target = ContextTarget {
        position: Point::new(200.0, 100.0),
        editable,
        ..ContextTarget::default()
    };
    on_window(&mut browser, |window| {
        window.page_menu = Some(PageMenu { tab, target });
    });
    let mut screen = screen(browser);
    screen.settle();
    (screen, tab)
}

#[test]
fn the_pill_fills_the_form_with_the_account_that_was_chosen() {
    let (browser, tab) = at_the_shop();
    let mut screen = screen(browser);
    screen.click(accounts());
    assert_eq!(screen.messages(), [], "the pill around keeps quiet");
    choose(&mut screen, "grace@work.example");
    assert_eq!(screen.messages(), [fill(tab, WORK)]);
}

/// The other buttons of the pill unfold when the pointer comes.
#[test]
fn the_accounts_stay_under_the_pointer_that_goes_to_them() {
    let mut screen = screen(at_the_shop().0);
    let before = screen.bounds(accounts());
    screen.hover(accounts());
    screen.settle();
    assert_eq!(screen.bounds(accounts()), before);
}

#[test]
fn the_accounts_are_those_of_the_site_and_an_account_from_next_door_says_where_it_is_from() {
    let mut screen = screen(at_the_shop().0);
    screen.click(accounts());
    assert_eq!(
        items(&screen),
        [
            "ada@home.example",
            "grace@work.example",
            "No user name on members.shop.example",
        ]
    );
}

/// The one the form was filled with, for whoever changed something in it since.
#[test]
fn the_only_account_of_a_site_can_be_chosen_as_well() {
    let (mut browser, tab) = at_the_shop();
    browser.arrange(|state| state.vault.credentials.truncate(1));
    let mut screen = screen(browser);
    screen.click(accounts());
    choose(&mut screen, "ada@home.example");
    assert_eq!(screen.messages(), [fill(tab, HOME)]);
}

#[test]
fn a_page_without_a_login_form_or_without_an_account_offers_none() {
    let (mut browser, _) = at_the_shop();
    open(&mut browser, &format!("{SHOP}/basket"), "Basket");
    assert!(!screen(browser).exists(accounts()));

    let (mut browser, tab) = reading();
    asks_who_is_there(&mut browser, tab, "https://example.com");
    assert!(!screen(browser).exists(accounts()));
}

/// It has no sidebar.
#[test]
fn the_toolbar_of_a_mini_window_offers_the_accounts() {
    let (mut browser, tab) = at_the_shop();
    in_mini_window(&mut browser, tab);
    let mut screen = screen(browser);
    screen.click(on_stage(accounts()));
    choose(&mut screen, "grace@work.example");
    assert_eq!(screen.messages(), [fill(tab, WORK)]);
}

#[test]
fn the_menu_of_the_page_offers_the_accounts_over_a_field() {
    let (mut screen, tab) = page_menu(true);
    choose(&mut screen, "grace@work.example");
    assert_eq!(screen.take_messages().first(), Some(&fill(tab, WORK)));
}

#[test]
fn the_menu_of_the_page_offers_no_account_where_nothing_can_be_typed() {
    let (screen, _) = page_menu(false);
    assert!(!items(&screen).contains(&"grace@work.example".to_owned()));
}

/// The top of the window, from the sidebar to the middle of the card.
#[test]
fn the_accounts_of_a_site_look_like_their_reference() {
    let (mut browser, _) = at_the_shop();
    browser.arrange(in_french);
    let top = |_: &Screen| Rect::new(0.0, 0.0, 480.0, 240.0);
    let list = pictured(browser, top, |screen| {
        screen.click(button("Mots de passe enregistrés pour ce site"));
    });
    assert_golden("screens/accounts", &list);
}

#[test]
fn the_accounts_in_a_mini_window_look_like_their_reference() {
    let (mut browser, tab) = at_the_shop();
    in_mini_window(&mut browser, tab);
    browser.arrange(in_the_dark);
    let list = pictured(browser, around(role(Role::Menu)), |screen| {
        screen.click(on_stage(accounts()));
    });
    assert_golden("screens/accounts-mini-night", &list);
}
