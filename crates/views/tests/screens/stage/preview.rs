//! A page floating over the card.

use super::situations::{STORY, ask, on_window, preview, reading, split, two_panes};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::find::FindCommand;
use solstice_application::features::preview::PreviewCommand;
use solstice_application::features::prompts::{Departure, PageQuestion};
use solstice_application::ports::engine::RequestId;
use solstice_domain::ids::TabId;

use solstice_domain::workspace::{MAX_PANES, SplitSide};
use solstice_ui::prelude::{Key, Role};
use solstice_ui::scene::Command as Drawing;
use solstice_ui::testing::{button, key, role};

const RECIPE: &str = "https://recipes.example/pasteis";

fn previewing() -> (Screen, TabId, TabId) {
    let (mut browser, under) = reading();
    let over = preview(&mut browser, RECIPE, "Pastéis de nata");
    let mut screen = screen(browser);
    screen.settle();
    (screen, under, over)
}

#[test]
fn the_page_floats_where_the_layout_wants_it() {
    let (screen, _, over) = previewing();
    let browser = screen.state();
    let wanted = browser.state().preview_rect(browser.window());
    let surfaces = &screen.frame().surfaces;
    let page = surfaces.iter().find(|page| page.surface == over.0).unwrap();
    assert!((page.rect.x - wanted.x).abs() < 1.0 && (page.rect.width - wanted.width).abs() < 1.0);
    assert!(screen.exists(role(Role::Dialog).named("Preview: Pastéis de nata")));
}

/// How much smaller than usual something is drawn, once everything is at rest.
fn smallest_scale(screen: &Screen) -> f32 {
    let scales = screen.scene().commands.iter().map(|command| match command {
        Drawing::Push(layer) => layer.scale,
        _ => 1.0,
    });
    scales.fold(1.0, f32::min)
}

#[test]
fn the_card_steps_back_and_returns() {
    let (mut screen, ..) = previewing();
    let away = smallest_scale(&screen);
    assert!((0.9..0.99).contains(&away), "{away}");
    screen.set(|browser| on_window(browser, |window| window.preview = None));
    screen.settle();
    assert!((smallest_scale(&screen) - 1.0).abs() < 0.001);
}

#[test]
fn its_buttons_close_keep_and_split() {
    let (mut screen, ..) = previewing();
    screen.click(button("Keep as a tab"));
    screen.click(button("Open side by side"));
    screen.click(button("Close preview"));
    let expected = [
        PreviewCommand::Keep,
        PreviewCommand::KeepInSplit(SplitSide::Right),
        PreviewCommand::Close,
    ];
    assert_eq!(screen.messages(), expected.map(Command::from));
}

#[test]
fn the_words_looked_for_in_it_are_typed_in_it() {
    let (mut screen, ..) = previewing();
    screen.set(|browser| browser.send(FindCommand::Open));
    screen.settle();
    let preview = role(Role::Dialog).containing("Preview");
    assert!(screen.exists(role(Role::Search).within(preview)));
    screen.type_text("n");
    let typed = Command::from(FindCommand::SetQuery("n".into()));
    assert_eq!(screen.messages(), [typed]);
}

#[test]
fn a_press_beside_it_closes_it() {
    let (mut screen, ..) = previewing();
    let browser = screen.state();
    let card = browser.state().layout(browser.window()).card;
    screen.click_at(card.x + 12.0, card.y + card.height / 2.0);
    assert_eq!(screen.messages(), [Command::from(PreviewCommand::Close)]);
}

#[test]
fn a_press_in_it_goes_to_the_page() {
    let (mut screen, _, over) = previewing();
    let browser = screen.state();
    let area = browser.state().preview_rect(browser.window());
    screen.click_at(area.x + 60.0, area.y + 60.0);
    assert_eq!(screen.messages(), []);
    let events = screen.take_passthrough();
    assert!(!events.is_empty());
    assert!(events.iter().all(|event| event.surface == over.0));
}

#[test]
fn escape_closes_it_when_the_page_does_not_have_the_keyboard() {
    let (mut screen, ..) = previewing();
    screen.request_focus("preview-close");
    screen.press_key(Key::Escape);
    assert_eq!(screen.messages(), [Command::from(PreviewCommand::Close)]);
}

#[test]
fn a_full_split_has_no_room_for_it() {
    let pages: Vec<_> = [
        "https://a.example/",
        "https://b.example/",
        "https://c.example/",
        "https://d.example/",
    ]
    .map(|url| (url, "Page"))
    .into();
    let (mut browser, _) = split(SplitSide::Right, &pages[..MAX_PANES]);
    preview(&mut browser, RECIPE, "Pastéis de nata");
    let mut full = screen(browser);
    full.settle();
    assert!(!full.exists(button("Open side by side")));
    let (mut browser, _) = two_panes();
    preview(&mut browser, STORY, "Again");
    let mut roomy = screen(browser);
    roomy.settle();
    assert!(roomy.exists(button("Open side by side")));
}

#[test]
fn the_page_can_ask_its_questions_there() {
    let (mut browser, _) = reading();
    let over = preview(&mut browser, RECIPE, "Pastéis de nata");
    let request = RequestId(1);
    ask(
        &mut browser,
        over,
        PageQuestion::LeavePage {
            request,
            departure: Departure::Elsewhere,
        },
    );
    let mut screen = screen(browser);
    screen.settle();
    let question = screen.bounds(role(Role::AlertDialog));
    let browser = screen.state();
    let area = browser.state().preview_rect(browser.window());
    assert!(question.x > area.x && question.x + question.width < area.x + area.width);
}

#[test]
fn the_page_that_is_kept_grows_from_where_it_was() {
    let (mut browser, under) = reading();
    browser.send(PreviewCommand::Open { url: RECIPE.into() });
    let over = browser.window().preview.as_ref().expect("a preview").tab;
    browser.load(over, RECIPE, "Pastéis de nata");
    let mut screen = screen(browser);
    screen.settle();
    let floating = screen.bounds(role(Role::Dialog));
    screen.click(button("Keep as a tab"));
    let pane = screen.bounds(key(("pane", over.0)));
    assert!(
        (pane.x - floating.x).abs() < 20.0,
        "{floating:?} then {pane:?}"
    );
    assert!(
        (pane.width - floating.width).abs() < 40.0,
        "{floating:?} then {pane:?}"
    );
    assert!(
        !screen.dump_layout().contains("#preview"),
        "the page is there twice"
    );
    screen.settle();
    let card = screen.state().state().layout(screen.state().window()).card;
    assert!((screen.bounds(key(("pane", over.0))).width - card.width).abs() < 0.6);
    assert_ne!(over, under);
}
