//! The menu that a page opens at the pointer.

#![expect(
    clippy::panic,
    reason = "a test that goes wrong should stop at once"
)]

use super::situations::{on_page, on_window, reading, two_panes};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::browsing::{PageCommand, PageMenu};
use solstice_application::features::find::FindCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::ports::engine::{ContextTarget, EditCommand};
use solstice_application::state::WindowKind;
use solstice_domain::geometry::Point;
use solstice_domain::ids::TabId;
use solstice_domain::page::Disposition;
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::role;

fn at(x: f32, y: f32) -> ContextTarget {
    ContextTarget {
        position: Point::new(x, y),
        ..ContextTarget::default()
    }
}

fn link(url: &str) -> ContextTarget {
    ContextTarget {
        link: Some(url.into()),
        ..at(200.0, 100.0)
    }
}

fn open(browser: Browser, tab: TabId, target: ContextTarget) -> Screen {
    let mut browser = browser;
    on_window(&mut browser, |window| {
        window.page_menu = Some(PageMenu { tab, target });
    });
    let mut screen = screen(browser);
    screen.settle();
    screen
}

fn menu(target: ContextTarget) -> (Screen, TabId) {
    let (browser, tab) = reading();
    (open(browser, tab, target), tab)
}

fn items(screen: &Screen) -> Vec<String> {
    let items = screen.find_all(role(Role::MenuItem));
    items.into_iter().map(|item| item.name).collect()
}

/// Opens the menu, chooses the item, and says what that asks. The menu closes at each choice.
fn choose(target: &ContextTarget, item: &str) -> Command {
    let (mut screen, _) = menu(target.clone());
    screen.click(role(Role::MenuItem).named(item));
    screen.take_messages().remove(0)
}

/// The same, for what is asked of the page itself.
fn asked(target: &ContextTarget, item: &str) -> PageCommand {
    match choose(target, item) {
        Command::Page(_, command) => command,
        other => panic!("not for the page: {other:?}"),
    }
}

#[test]
fn it_opens_at_the_pointer() {
    let (browser, tabs) = two_panes();
    let pane = browser.state().layout(browser.window()).panes[1].rect;
    let screen = open(browser, tabs[1], at(50.0, 80.0));
    let menu = screen.bounds(role(Role::Menu));
    assert!((menu.x - (pane.x + 50.0)).abs() < 4.0, "{menu:?}");
    assert!((menu.y - (pane.y + 80.0)).abs() < 6.0, "{menu:?}");
}

#[test]
fn it_stays_in_the_window() {
    let (screen, _) = menu(at(980.0, 770.0));
    let menu = screen.bounds(role(Role::Menu));
    assert!(menu.x + menu.width <= WINDOW.width && menu.y + menu.height <= WINDOW.height);
}

#[test]
fn an_empty_place_offers_what_concerns_the_page() {
    let place = at(10.0, 10.0);
    let (screen, tab) = menu(place.clone());
    let page = |command| Command::Page(tab, command);
    let expected = [
        (
            "Reload",
            page(PageCommand::Reload {
                ignore_cache: false,
            }),
        ),
        ("Find in page", FindCommand::Open.into()),
        ("Copy address of page", TabCommand::CopyAddress(tab).into()),
        ("Print", page(PageCommand::Print)),
        ("Save as PDF", page(PageCommand::SavePdf)),
        ("View source", page(PageCommand::ViewSource)),
        ("Inspect", page(PageCommand::ToggleDevTools)),
    ];
    for (item, command) in expected {
        assert_eq!(choose(&place, item), command, "{item}");
    }
    let nothing_there = ["Copy", "Copy link", "Save picture", "Paste"];
    let offered = items(&screen);
    assert!(
        nothing_there
            .iter()
            .all(|item| !offered.iter().any(|name| name == item))
    );
}

#[test]
fn going_back_is_offered_when_there_is_somewhere_to_go() {
    let (mut browser, tab) = reading();
    on_page(&mut browser, tab, |page| page.can_go_back = true);
    let screen = open(browser, tab, at(10.0, 10.0));
    let item = |name: &str| screen.find(role(Role::MenuItem).named(name));
    assert!(!item("Back").disabled);
    assert!(item("Forward").disabled);
}

#[test]
fn a_link_opens_wherever_one_likes() {
    let url = "https://tram.example/";
    let to = |disposition| {
        let url = url.into();
        PageCommand::OpenLink { url, disposition }
    };
    let expected = [
        ("Open in a new tab", to(Disposition::NewTab)),
        ("Open in the background", to(Disposition::BackgroundTab)),
        ("Preview", to(Disposition::Preview)),
        ("Open side by side", to(Disposition::Split)),
        ("Open in a mini window", to(Disposition::MiniWindow)),
        ("Download linked file", PageCommand::Download(url.into())),
        ("Copy link", PageCommand::CopyText(url.into())),
    ];
    for (item, command) in expected {
        assert_eq!(asked(&link(url), item), command, "{item}");
    }
    let (screen, _) = menu(link(url));
    assert!(
        !items(&screen).contains(&"Reload".to_owned()),
        "the page can wait"
    );
}

#[test]
fn a_link_that_is_not_a_page_can_only_be_copied() {
    for url in [
        "mailto:ada@example.com",
        "javascript:void(0)",
        "tel:+351210000000",
    ] {
        let (screen, _) = menu(link(url));
        assert_eq!(items(&screen), ["Copy link", "Inspect"], "{url}");
    }
}

#[test]
fn a_mini_window_has_no_split_to_offer() {
    let (mut browser, tab) = reading();
    on_window(&mut browser, |window| {
        window.kind = WindowKind::Mini;
        window.mini_tab = Some(tab);
    });
    let screen = open(browser, tab, link("https://tram.example/"));
    assert!(!items(&screen).contains(&"Open side by side".to_owned()));
}

#[test]
fn a_picture_can_be_opened_saved_and_pointed_to() {
    let url = "https://tram.example/28.png";
    let picture = ContextTarget {
        image: Some(url.to_owned()),
        ..at(10.0, 10.0)
    };
    let open = PageCommand::OpenLink {
        url: url.into(),
        disposition: Disposition::NewTab,
    };
    let expected = [
        ("Open picture in a new tab", open),
        ("Save picture", PageCommand::Download(url.into())),
        ("Copy address of picture", PageCommand::CopyText(url.into())),
    ];
    for (item, command) in expected {
        assert_eq!(asked(&picture, item), command, "{item}");
    }
    let image = Some("data:image/png;base64,AAAA".to_owned());
    let (screen, _) = menu(ContextTarget {
        image,
        ..at(10.0, 10.0)
    });
    assert_eq!(items(&screen), ["Save picture", "Inspect"]);
}

#[test]
fn a_selection_is_quoted_and_searched() {
    let words = "the yellow\n tram  number twenty eight climbs the hill";
    let selected = ContextTarget {
        selection: Some(words.to_owned()),
        ..at(10.0, 10.0)
    };
    let search = "Search for “the yellow tram number twent…”";
    let expected = PageCommand::SearchSelection(words.into());
    assert_eq!(asked(&selected, search), expected);
    let copy = PageCommand::Edit(EditCommand::Copy);
    assert_eq!(asked(&selected, "Copy"), copy);
}

#[test]
fn a_field_offers_to_edit_its_text() {
    let field = ContextTarget {
        editable: true,
        ..at(10.0, 10.0)
    };
    let expected = [
        ("Undo", EditCommand::Undo),
        ("Redo", EditCommand::Redo),
        ("Paste", EditCommand::Paste),
        ("Paste without style", EditCommand::PasteAsPlainText),
        ("Select all", EditCommand::SelectAll),
    ];
    for (item, command) in expected {
        assert_eq!(asked(&field, item), PageCommand::Edit(command), "{item}");
    }
    let (screen, _) = menu(field.clone());
    assert!(screen.find(role(Role::MenuItem).named("Cut")).disabled);
    let selection = Some("tram".to_owned());
    let selected = ContextTarget { selection, ..field };
    assert_eq!(asked(&selected, "Cut"), PageCommand::Edit(EditCommand::Cut));
    let (screen, _) = menu(selected);
    let copies = items(&screen).iter().filter(|name| *name == "Copy").count();
    assert_eq!(copies, 1);
}

#[test]
fn a_misspelled_word_comes_with_better_ones() {
    let field = ContextTarget {
        editable: true,
        misspelled: Some("tramm".into()),
        spelling_suggestions: vec!["tram".into(), "trams".into()],
        ..at(10.0, 10.0)
    };
    let (screen, _) = menu(field.clone());
    assert_eq!(items(&screen)[0], "tram", "before anything else");
    let replace = PageCommand::ReplaceMisspelled("tram".into());
    assert_eq!(asked(&field, "tram"), replace);
    let (screen, _) = menu(ContextTarget {
        spelling_suggestions: Vec::new(),
        ..field
    });
    assert!(
        screen
            .find(role(Role::MenuItem).named("No suggestion"))
            .disabled
    );
}

#[test]
fn escape_and_a_press_elsewhere_close_it() {
    let ways: [fn(&mut Screen); 2] = [
        |screen| {
            screen.press_key(Key::Escape);
        },
        |screen| screen.click_at(1200.0, 700.0),
    ];
    for leave in ways {
        let (mut screen, tab) = menu(at(10.0, 10.0));
        leave(&mut screen);
        let close = Command::Page(tab, PageCommand::CloseMenu);
        assert_eq!(screen.messages(), [close]);
        screen.settle();
        assert!(!screen.exists(role(Role::Menu)));
    }
}

#[test]
fn the_arrows_walk_through_it() {
    let (mut screen, tab) = menu(link("https://tram.example/"));
    screen.press_key(Key::ArrowDown);
    screen.press_key(Key::ArrowDown);
    screen.press_key(Key::Enter);
    let open = PageCommand::OpenLink {
        url: "https://tram.example/".into(),
        disposition: Disposition::BackgroundTab,
    };
    assert_eq!(screen.messages().first(), Some(&Command::Page(tab, open)));
}
