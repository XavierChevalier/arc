//! Whom the user is talking to, when the site would rather they did not know.

use crate::stage::situations::{ask, on_stage, open, reading};
use crate::support::{Screen, screen};
use solstice_application::features::prompts::PageQuestion;
use solstice_application::ports::engine::{DialogKind, EngineEvent, RequestId};
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::Role;
use solstice_ui::scene::Command;
use solstice_ui::testing::{Query, button, role};

/// A site that hides behind the name of another: `start`, then more letters than fit anywhere.
fn disguised(start: &str) -> String {
    let filler = "session-0123456789.".repeat(9);
    format!("{start}.{filler}elsewhere.example")
}

/// The letters painted over an element, as the numbers they have in the font.
fn letters(screen: &Screen, place: Query) -> Vec<u16> {
    let place = screen.bounds(place);
    let runs = screen
        .scene()
        .commands
        .iter()
        .filter_map(|command| match command {
            Command::Text(run) => Some(run),
            _ => None,
        });
    let glyphs = runs.flat_map(|run| run.glyphs.iter());
    let inside = glyphs.filter(|glyph| place.contains(glyph.x as f32, glyph.y as f32));
    inside.map(|glyph| glyph.key.glyph_id).collect()
}

fn on(host: &str, toolbar: bool) -> Screen {
    let mut browser = Browser::new();
    open(&mut browser, &format!("https://{host}/"), "Sign in");
    browser.arrange(|state| state.settings.show_toolbar = toolbar);
    screen(browser)
}

#[test]
fn a_long_host_shows_its_end_which_nobody_else_can_have() {
    let pill = || role(Role::Button).containing("Address: ");
    let bar = || on_stage(button("Edit address"));
    for (toolbar, place) in [(false, pill as fn() -> Query), (true, bar)] {
        let shown = letters(&on(&disguised("accounts.bank.example"), toolbar), place());
        let other = letters(&on(&disguised("harmless.shop.example"), toolbar), place());
        assert_eq!(shown, other, "the start of the host is out of sight");
        let owner = letters(&on("elsewhere.example", toolbar), place());
        assert!(shown.ends_with(&owner));
    }
}

#[test]
fn a_question_names_the_end_of_a_long_host() {
    let host = disguised("accounts.bank.example");
    let question = PageQuestion::Dialog {
        request: RequestId(1),
        kind: DialogKind::Alert,
        origin: format!("https://{host}"),
        message: "Your account is locked".into(),
        default_text: String::new(),
    };
    let (mut browser, tab) = reading();
    ask(&mut browser, tab, question);
    let name = screen(browser).find(role(Role::AlertDialog)).name;
    assert!(name.contains(".elsewhere.example says"), "{name}");
    assert!(!name.contains("bank"), "{name}");
}

#[test]
fn a_page_that_covers_the_window_is_named_over_it() {
    let mut browser = Browser::new();
    let tab = open(&mut browser, "https://games.example/", "Game");
    let fullscreen = true;
    browser.report(EngineEvent::FullscreenChanged { tab, fullscreen });
    let screen = screen(browser);
    let named = "games.example covers the whole screen. Press Esc to go back.";
    assert!(screen.exists(named));
    assert!(!screen.exists(button("Edit address")), "nothing else does");
}
