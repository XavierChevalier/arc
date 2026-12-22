//! The first launch, step by step, and what comes from another browser.

mod import;

use crate::library::{at_night, card, in_french};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::import::{WelcomeCommand, WelcomeStep};
use solstice_application::ports::system::DefaultBrowser;
use solstice_application::state::State;
use solstice_domain::theme::{Appearance, PRESETS};
use solstice_testkit::browser::Browser;
use solstice_testkit::golden::assert_golden;
use solstice_ui::testing::{button, label, role};
use solstice_ui::{Key, Role};

/// The welcome page after so many steps.
fn step(count: usize) -> Browser {
    let mut browser = Browser::first_launch();
    for _ in 0..count {
        browser.send(WelcomeCommand::Next);
    }
    browser
}

fn title(screen: &Screen, words: &str) -> bool {
    screen.exists(role(Role::Heading).named(words))
}

fn state(screen: &Screen) -> &State {
    screen.state().state()
}

#[test]
fn enter_alone_goes_from_the_first_step_to_the_last() {
    let mut screen = screen(step(0));
    for words in [
        "Welcome to Solstice",
        "Choose your first sky",
        "Bring what matters",
        "What sites may know",
        "The day is yours",
    ] {
        assert!(title(&screen, words), "{words}: {}", screen.dump());
        screen.set(import::browsers_found);
        screen.press_key(Key::Enter);
        screen.settle();
    }
    assert_eq!(state(&screen).workspace.tab_count(), 0);
}

#[test]
fn each_step_says_how_far_it_is() {
    let screen = screen(step(2));
    let progress = role(Role::ProgressIndicator).named("Step 3 of 5");
    assert!(screen.exists(progress));
}

#[test]
fn a_step_can_be_seen_again() {
    let mut screen = screen(step(2));
    screen.click(button("Back").within(solstice_ui::testing::key("steps")));
    assert_eq!(state(&screen).welcome, WelcomeStep::Colors);
}

#[test]
fn the_tour_can_be_skipped_at_once() {
    let mut screen = screen(step(0));
    screen.click(button("Skip"));
    let finish: Command = WelcomeCommand::Finish.into();
    assert_eq!(screen.messages(), [finish]);
    assert!(!title(&screen, "Welcome to Solstice"));
}

#[test]
fn choosing_a_sky_paints_the_space_at_once() {
    let mut screen = screen(step(1));
    let names = role(Role::RadioButton).within(role(Role::RadioGroup).named("Skies"));
    assert_eq!(screen.find_all(names).len(), PRESETS.len());
    screen.click(role(Role::RadioButton).named("Clear noon"));
    let space = state(&screen)
        .workspace
        .space(screen.state().window().space);
    assert_eq!(space.unwrap().theme, PRESETS[2].theme());
    let chosen = screen.find(role(Role::RadioButton).named("Clear noon"));
    assert_eq!(chosen.checked, Some(true));
}

#[test]
fn the_browser_can_be_dark_from_the_start() {
    let mut screen = screen(step(1));
    screen.click(role(Role::RadioButton).named("Dark"));
    assert_eq!(state(&screen).settings.appearance, Appearance::Dark);
}

#[test]
fn protections_are_shown_as_they_are_and_can_be_changed() {
    let mut screen = screen(step(3));
    let trackers = role(Role::Switch).named("Block trackers");
    assert_eq!(screen.find(trackers.clone()).checked, Some(true));
    screen.click(trackers);
    assert!(!state(&screen).settings.block_trackers);
}

#[test]
fn the_last_step_tells_the_shortcuts_of_the_user() {
    let screen = screen(step(4));
    let shortcuts = state(&screen).keymap.shortcuts_of("new-tab");
    let platform = state(&screen).environment.platform;
    assert!(screen.exists(label(shortcuts[0].label(platform))));
}

#[test]
fn becoming_the_default_browser_is_offered_until_it_is_done() {
    let mut browser = step(4);
    browser.arrange(|state| state.default_browser = DefaultBrowser::No);
    let mut screen = screen(browser);
    let offer = button("Make it the default");
    assert!(screen.exists(offer.clone()));
    screen.set(|browser| browser.arrange(|state| state.default_browser = DefaultBrowser::Yes));
    screen.settle();
    assert!(!screen.exists(offer));
}

#[test]
fn hello_looks_like_its_reference() {
    assert_golden("screens/welcome-hello", &card(step(0), 1.0));
}

#[test]
fn the_choice_of_a_sky_looks_like_its_reference() {
    assert_golden("screens/welcome-colors", &card(step(1), 1.0));
}

#[test]
fn the_choice_of_a_sky_at_night_looks_like_its_reference() {
    let mut browser = step(1);
    in_french(&mut browser);
    at_night(&mut browser);
    assert_golden("screens/welcome-colors-night", &card(browser, 1.0));
}

#[test]
fn the_protections_look_like_their_reference() {
    let mut browser = step(3);
    in_french(&mut browser);
    assert_golden("screens/welcome-privacy", &card(browser, 1.0));
}

#[test]
fn the_last_step_looks_like_its_reference() {
    assert_golden("screens/welcome-ready", &card(step(4), 1.0));
}

mod shots {
    use super::*;
    use crate::library::shots::shoot;

    #[test]
    fn moving() {
        let Some(folder) = crate::library::shots::wanted("moving") else {
            return;
        };
        let fonts = solstice_ui::Fonts::embedded();
        let mut browser = step(0);
        import::browsers_found(&mut browser);
        let mut screen = crate::support::screen_with(fonts.clone(), browser);
        screen.settle();
        for (rank, (click, millis)) in [
            (true, 60.0),
            (false, 90.0),
            (false, 150.0),
            (true, 100.0),
            (true, 60.0),
            (false, 150.0),
        ]
        .into_iter()
        .enumerate()
        {
            if click {
                screen.press_key(Key::Enter);
            }
            screen.advance(millis);
            crate::support::draw(&screen, &fonts, &[], 1.0)
                .save(folder.join(format!("moving-{rank}.png")))
                .unwrap();
        }
        let mut browser = step(1);
        in_french(&mut browser);
        import::browsers_found(&mut browser);
        browser.arrange(|state| {
            let (_, window) = state.windows.iter_mut().next().unwrap();
            window.size = solstice_domain::geometry::Size::new(720.0, 560.0);
        });
        let mut screen = crate::support::screen_with(fonts.clone(), browser).size(720.0, 560.0);
        for rank in 0..4 {
            screen.settle();
            crate::support::draw(&screen, &fonts, &[], 1.0)
                .save(folder.join(format!("small-{rank}.png")))
                .unwrap();
            screen.press_key(Key::Enter);
        }
    }

    #[test]
    fn shots() {
        for (rank, name) in ["hello", "colors", "import", "privacy", "ready"]
            .into_iter()
            .enumerate()
        {
            shoot(&format!("welcome-{name}"), || {
                let mut browser = step(rank);
                import::browsers_found(&mut browser);
                browser
            });
        }
        shoot("import-page", import::section);
        shoot("import-ready", import::read);
        shoot("import-refused", || import::refused(import::NOT_A_FILE));
        shoot("import-empty", || {
            let mut browser = import::section();
            browser.storage(solstice_application::event::StorageEvent::BrowsersFound(
                Vec::new(),
            ));
            browser
        });
    }
}
