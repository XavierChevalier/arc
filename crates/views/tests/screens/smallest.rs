//! The smallest window that can be made, with its sidebar: nothing sticks out of the card.

use crate::library::visit;
use crate::sidebar::scenes::{empty, in_french, lived_in};
use crate::stage::situations::{on_page, reading};
use crate::support::{Screen, screen};
use solstice_application::Event;
use solstice_application::event::WindowEvent;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::spaces::SpaceCommand;
use solstice_domain::geometry::Size;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::page::PageError;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{Query, key, role};

const SMALLEST: Size = Size {
    width: 480.0,
    height: 320.0,
};

const PAGES: [&str; 17] = [
    "solstice://settings/general",
    "solstice://settings/appearance",
    "solstice://settings/spaces",
    "solstice://settings/search",
    "solstice://settings/links",
    "solstice://settings/shortcuts",
    "solstice://settings/privacy",
    "solstice://settings/passwords",
    "solstice://settings/downloads",
    "solstice://settings/import",
    "solstice://settings/about",
    "solstice://library/archive",
    "solstice://library/history",
    "solstice://library/downloads",
    "solstice://library/boards",
    "solstice://library/notes",
    "solstice://library/tweaks",
];

fn small(browser: Browser) -> Screen {
    let mut browser = in_french(browser);
    let resized = WindowEvent::Resized {
        size: SMALLEST,
        scale: 1.0,
    };
    browser.handle(Event::Window(browser.window_id(), resized));
    let mut screen = screen(browser).size(SMALLEST.width, SMALLEST.height);
    screen.advance(1_500.0);
    screen
}

/// The controls that cross an edge of the card, from left to right.
fn sticking_out(screen: &Screen, within: &Query) -> Vec<String> {
    let state = screen.state();
    let card = state.state().layout(state.window()).card;
    let roles = [
        Role::Button,
        Role::Switch,
        Role::ComboBox,
        Role::TextInput,
        Role::Heading,
        Role::ListBoxOption,
    ];
    let found = roles.into_iter().map(|it| role(it).within(within.clone()));
    let found = found.flat_map(|query| screen.find_all(query));
    let out = found.filter(|it| it.bounds.x < card.x || it.bounds.right() > card.x + card.width);
    out.map(|it| format!("{} at {:?}", it.name, it.bounds))
        .collect()
}

fn stage() -> Query {
    role(Role::Main)
}

#[test]
fn the_pages_of_the_browser_fit() {
    let out = PAGES.into_iter().flat_map(|address| {
        let mut browser = lived_in("first-light");
        visit(&mut browser, address);
        let out = sticking_out(&small(browser), &stage());
        out.into_iter().map(move |out| format!("{address}: {out}"))
    });
    let out: Vec<_> = out.collect();
    assert!(out.is_empty(), "{out:#?}");
}

#[test]
fn an_empty_space_fits() {
    let screen = small(empty("first-light"));
    let out = sticking_out(&screen, &stage());
    assert!(out.is_empty(), "{out:#?}");
}

#[test]
fn a_page_that_cannot_be_opened_fits() {
    let (mut browser, tab) = reading();
    on_page(&mut browser, tab, |page| {
        page.error = Some(PageError {
            url: "https://a-name-without-any-pause-in-it-whatsoever.example".into(),
            code: -105,
            name: "ERR_NAME_NOT_RESOLVED".into(),
        });
    });
    let out = sticking_out(&small(browser), &stage());
    assert!(out.is_empty(), "{out:#?}");
}

#[test]
fn the_editor_of_a_space_fits() {
    let mut browser = lived_in("first-light");
    browser.send(SpaceCommand::StartEditing(browser.window().space));
    let out = sticking_out(&small(browser), &key("space-editor"));
    assert!(out.is_empty(), "{out:#?}");
}

#[test]
fn the_command_bar_tells_the_names_before_anything_else() {
    let mut browser = lived_in("first-light");
    browser.send(CommandBarCommand::Open(CommandBarMode::NewTab));
    let screen = small(browser);
    let layout = screen.dump_layout();
    // `text "Mail" [300 100 120x18]`
    let width = |words: &str| {
        let line = layout
            .lines()
            .find(|line| line.contains(&format!("text {words:?}")));
        let size = line.and_then(|line| line.rsplit(' ').next());
        let width = size.and_then(|size| size.split('x').next());
        width.and_then(|width| width.parse::<f32>().ok())
    };
    let rows = screen.find_all(role(Role::ListBoxOption));
    assert!(!rows.is_empty());
    for row in rows {
        let shown = width(&row.name).unwrap_or_default();
        assert!(shown > 25.0, "{}: {shown}", row.name);
    }
}
