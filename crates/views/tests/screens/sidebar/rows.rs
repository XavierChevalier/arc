//! What can be done with a row.

use super::furnished::{Home, Known, known, row, wake, with_sidebar};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::folders::FolderCommand;
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::tabs::TabCommand;
use solstice_domain::ids::ItemId;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::page::PageError;
use solstice_domain::workspace::Destination;
use solstice_testkit::browser::Browser;
use solstice_ui::FocusMove;
use solstice_ui::prelude::{Key, Modifiers, Role};
use solstice_ui::testing::{button, role};

/// Clicks a row with some keys held.
fn click_holding(screen: &mut Screen, title: &str, modifiers: Modifiers) {
    screen.input(solstice_ui::Input::ModifiersChanged(modifiers));
    screen.click(row(title));
    screen.input(solstice_ui::Input::ModifiersChanged(Modifiers::default()));
}

#[test]
fn a_click_shows_a_tab_and_opens_or_closes_a_folder() {
    let known = known();
    let mut screen = screen(known.browser);
    screen.click(row("News"));
    screen.click(row("Flats"));
    assert_eq!(
        screen.messages(),
        [
            TabCommand::Activate(known.news.into()).into(),
            FolderCommand::Toggle(known.flats).into()
        ]
    );
    assert!(screen.find(row("News")).selected);
    assert!(!screen.find(row("Talk")).selected);
}

#[test]
fn the_middle_button_and_the_cross_close_a_tab() {
    let known = known();
    let mut screen = screen(known.browser);
    screen.middle_click(row("News"));
    screen.hover(row("Talk"));
    screen.settle();
    screen.click(button("Close").within(row("Talk")));
    assert_eq!(
        screen.messages(),
        [
            TabCommand::Close(known.news.into()).into(),
            TabCommand::Close(known.talk.into()).into()
        ]
    );
}

#[test]
fn a_kept_tab_is_put_to_sleep_and_offers_nothing_once_it_sleeps() {
    let mut browser = known().browser;
    browser.arrange(|state| state.pages.clear());
    let mut screen = screen(browser);
    let sleep = button("Put to sleep").within(row("Handbook"));
    assert!(!screen.exists(&sleep));
    screen.set(|browser| *browser = known().browser);
    assert!(screen.exists(&sleep));
}

#[test]
fn a_second_click_renames_in_place() {
    let known = known();
    let item = ItemId::from(known.news);
    let mut screen = screen(known.browser);
    screen.double_click(row("News"));
    let start = Command::from(SidebarCommand::StartRenaming(Renaming::Item(item)));
    assert!(screen.messages().contains(&start));
}

fn renaming(item: ItemId, browser: Browser) -> Screen {
    screen(with_sidebar(browser, |sidebar| {
        sidebar.renaming = Some(Renaming::Item(item));
    }))
}

#[test]
fn the_name_that_was_typed_is_kept_with_enter() {
    let known = known();
    let item = ItemId::from(known.news);
    let mut screen = renaming(item, known.browser);
    // The old name is selected: typing replaces it.
    screen.type_text("Gazette");
    screen.press_key(Key::Enter);
    assert!(screen.exists(row("Gazette")));
    assert!(!screen.exists(role(Role::TextInput).within(row("Gazette"))));
}

#[test]
fn a_name_is_forgotten_with_escape() {
    let known = known();
    let mut screen = renaming(known.news.into(), known.browser);
    screen.type_text("Gazette");
    screen.press_key(Key::Escape);
    assert_eq!(screen.messages(), [SidebarCommand::StopRenaming.into()]);
    assert!(screen.exists(row("News")));
}

#[test]
fn modifiers_pick_several_rows() {
    let known = known();
    let mut screen = screen(known.browser);
    let control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    click_holding(&mut screen, "News", control);
    click_holding(&mut screen, "Talk", shift);
    assert_eq!(
        screen.messages(),
        [
            SidebarCommand::ToggleSelected(known.news.into()).into(),
            SidebarCommand::SelectTo(known.talk.into()).into()
        ]
    );
}

/// The page gives the keyboard back when its own controls are all behind; the only row the tab key
/// then stops at is the one on screen.
fn reach_the_list(screen: &mut Screen) {
    for _ in 0..60 {
        let focused = screen.focused();
        if focused.is_some_and(|focused| focused.role == Some(Role::TreeItem)) {
            return;
        }
        screen.ui().move_focus(FocusMove::Next);
    }
}

#[test]
fn a_list_is_one_stop_for_the_keyboard_and_arrows_go_through_it() {
    let known = known();
    let mut screen = screen(known.browser);
    reach_the_list(&mut screen);
    assert!(screen.is_focused(row("Talk")));
    screen.press_key(Key::ArrowUp);
    screen.press_key(Key::ArrowUp);
    assert!(screen.is_focused(row("News")));
    screen.take_messages();
    screen.press_key(Key::Enter);
    screen.press_key(Key::Delete);
    // The next row takes the keyboard of the one that was closed.
    screen.press_key(Key::Function(2));
    let [news, map] = [known.news, known.map].map(ItemId::from);
    assert_eq!(
        screen.messages(),
        [
            TabCommand::Activate(news).into(),
            TabCommand::Close(news).into(),
            SidebarCommand::StartRenaming(Renaming::Item(map)).into()
        ]
    );
}

#[test]
fn arrows_open_and_close_a_folder_and_reach_the_buttons_of_a_tab() {
    let known = known();
    let mut screen = screen(known.browser);
    reach_the_list(&mut screen);
    for key in [Key::Home, Key::ArrowDown, Key::ArrowDown] {
        screen.press_key(key);
    }
    screen.press_key(Key::ArrowRight);
    assert!(screen.is_focused(button("Put to sleep").within(row("Canal"))));
    screen.press_key(Key::ArrowUp);
    screen.press_key(Key::ArrowLeft);
    assert_eq!(screen.find(row("Flats")).expanded, Some(false));
    screen.press_key(Key::ArrowRight);
    assert_eq!(screen.find(row("Flats")).expanded, Some(true));
}

#[test]
fn a_tab_that_can_be_heard_has_a_speaker_that_mutes_it() {
    let Known {
        mut browser, news, ..
    } = known();
    wake(&mut browser, &[news], |page| page.audible = true);
    let mut screen = screen(browser);
    screen.click(button("Mute").within(row("News")));
    let mute = Command::Page(news, PageCommand::ToggleMute);
    assert_eq!(screen.messages(), [mute]);
    screen.set(|browser| wake(browser, &[news], |page| page.muted = true));
    assert!(screen.exists(button("Unmute").within(row("News"))));
}

#[test]
fn a_page_in_trouble_says_so_and_can_be_tried_again() {
    let Known {
        mut browser,
        news,
        canal,
        ..
    } = known();
    wake(&mut browser, &[news], |page| page.crashed = true);
    wake(&mut browser, &[canal], |page| {
        page.error = Some(PageError {
            code: -105,
            name: "ERR_NAME_NOT_RESOLVED".to_owned(),
            url: page.url.clone(),
        });
    });
    let mut screen = screen(browser);
    let said = |title| screen.find(row(title)).description.unwrap_or_default();
    assert!(said("News").contains("crashed"));
    assert!(said("Canal").contains("did not load"));
    let trouble = role(Role::Button)
        .containing("Reload it")
        .within(row("News"));
    screen.click(trouble);
    let ignore_cache = false;
    let reload = Command::Page(news, PageCommand::Reload { ignore_cache });
    assert_eq!(screen.messages(), [reload]);
}

#[test]
fn a_kept_tab_away_from_home_shows_the_way_back() {
    let mut known = known();
    let handbook = known.handbook;
    known.browser.arrange(|state| {
        let elsewhere = "https://docs.example.org/deep/page";
        state.workspace.set_url(handbook, elsewhere).unwrap();
    });
    let mut screen = screen(known.browser);
    screen.click(button("Return to docs.example.org").within(row("Handbook")));
    assert_eq!(screen.messages(), [TabCommand::ReturnHome(handbook).into()]);
}

#[test]
fn a_sleeping_tab_says_so() {
    let screen = screen(known().browser);
    let description = |title| screen.find(row(title)).description;
    assert_eq!(description("Map").as_deref(), Some("Asleep"));
    assert_eq!(description("News"), None);
}

#[test]
fn a_closed_folder_hides_its_tabs_except_the_one_on_screen() {
    let Known {
        mut browser,
        flats,
        canal,
        ..
    } = known();
    browser.arrange(|state| state.workspace.set_collapsed(flats, true).unwrap());
    let mut screen = screen(browser);
    assert_eq!(screen.find(row("Flats")).expanded, Some(false));
    assert!(!screen.exists(row("Canal")));
    screen.set(|browser| browser.activate(canal));
    screen.settle();
    assert!(screen.exists(row("Canal")));
}

#[test]
fn a_folder_closes_smoothly() {
    let Known { browser, flats, .. } = known();
    let mut screen = screen(browser);
    let open = screen.bounds(row("News")).y;
    screen.set(|browser| {
        browser.arrange(|state| state.workspace.set_collapsed(flats, true).unwrap());
    });
    screen.advance(60.0);
    let between = screen.bounds(row("News")).y;
    screen.settle();
    let closed = screen.bounds(row("News")).y;
    assert!(
        closed < between && between < open,
        "{open} {between} {closed}"
    );
}

#[test]
fn tabs_side_by_side_share_a_row_and_each_answers() {
    let mut home = Home::new();
    let map = home.today("https://map.example.com/", "Map");
    let trains = home.today("https://trains.example.com/", "Trains");
    let split = home.split(map, trains);
    let mut screen = screen(home.browser());
    let whole = row("Map and 1 more side by side");
    screen.click(button("Trains").within(&whole));
    screen.middle_click(&whole);
    assert_eq!(
        screen.messages(),
        [
            TabCommand::Activate(trains.into()).into(),
            TabCommand::Close(split.into()).into()
        ]
    );
}

#[test]
fn the_day_starts_with_a_new_tab_and_can_be_cleared_or_sorted() {
    let mut screen = screen(known().browser);
    screen.click(button("New tab"));
    screen.press_key(Key::Escape);
    screen.take_messages();
    screen.hover(role(Role::Heading).named("Today"));
    screen.settle();
    screen.click(button("Sort by site"));
    screen.click(button("Clear"));
    assert_eq!(
        screen.messages(),
        [TabCommand::SortBySite.into(), TabCommand::ClearToday.into()]
    );
}

#[test]
fn a_new_tab_starts_in_the_command_bar() {
    let mut screen = screen(known().browser);
    screen.click(button("New tab"));
    let open = CommandBarCommand::Open(CommandBarMode::NewTab);
    assert_eq!(screen.messages(), [open.into()]);
}

#[test]
fn an_empty_day_has_nothing_to_clear() {
    let screen = screen(Browser::new());
    assert!(!screen.exists(button("Clear")));
}

#[test]
fn hundreds_of_tabs_cost_no_more_than_those_in_sight() {
    let elements = |count: usize| {
        let mut home = Home::new();
        let space = home.space();
        for index in 0..count {
            let place = Destination::Today { space, index };
            let url = format!("https://example.com/{index}");
            home.tab(place, &url, &format!("Tab {index}"));
        }
        let screen = screen(home.browser());
        assert!(screen.exists(row("Tab 3")));
        screen.stats().elements
    };
    let (some, many) = (elements(100), elements(500));
    assert!(many <= some + 8, "{some} then {many}");
}

#[test]
fn a_long_list_opens_on_the_tab_on_screen() {
    let mut home = Home::new();
    let space = home.space();
    let tabs: Vec<_> = (0..300)
        .map(|index| {
            let place = Destination::Today { space, index };
            home.tab(place, "https://example.com/", &format!("Tab {index}"))
        })
        .collect();
    let mut browser = home.browser();
    browser.activate(tabs[250]);
    wake(&mut browser, &[tabs[250]], |_| {});
    let mut screen = screen(browser);
    screen.settle();
    assert!(screen.find(row("Tab 250")).visible);
}

#[test]
fn a_row_changes_place_from_the_keyboard_and_keeps_it() {
    let known = known();
    let mut screen = screen(known.browser);
    reach_the_list(&mut screen);
    let place = |screen: &Screen| {
        let rows = screen.find_all(role(Role::TreeItem));
        let mut names = rows.into_iter().map(|row| row.name);
        names.position(|name| name == "Talk")
    };
    let before = place(&screen);
    screen.press_key((Modifiers::ALT, Key::ArrowUp));
    assert!(place(&screen) < before, "{:?}", place(&screen));
    assert!(screen.is_focused(row("Talk")));
    screen.press_key((Modifiers::ALT, Key::ArrowDown));
    assert_eq!(place(&screen), before);
}
