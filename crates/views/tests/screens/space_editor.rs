//! The editor of spaces: name, icon, colours, light and profile, all seen at once in the window.

#![allow(clippy::panic, reason = "a helper that fails fails its test")]

mod colors;
mod pictures;

use crate::sidebar::furnished::{Home, theme};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::spaces::{SpaceCommand, SpaceDraft};
use solstice_application::state::Overlay;
use solstice_domain::theme::Scheme;
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{Harness, Query, button, role};
use solstice_views::{ImageKey, Images, Picture};

/// A browser with two spaces, two profiles, and the editor open on the first space.
fn editing() -> Screen {
    editing_with("first-light")
}

fn editing_with(preset: &str) -> Screen {
    screen(being_edited(preset))
}

fn being_edited(preset: &str) -> Browser {
    let mut home = Home::new();
    let space = home.space();
    home.theme(space, preset);
    let other = home.add_space("Atelier", "flask", "after-rain");
    home.add_profile("Work", &[other]);
    let mut browser = home.browser();
    browser.send(SpaceCommand::StartEditing(space));
    browser
}

fn editor() -> Query {
    role(Role::Dialog).named("Edit space")
}

fn draft(screen: &Screen) -> SpaceDraft {
    match &screen.state().window().overlay {
        Some(Overlay::SpaceEditor(draft)) => (**draft).clone(),
        _ => panic!("the editor is closed"),
    }
}

fn is_open(browser: &Browser) -> bool {
    matches!(browser.window().overlay, Some(Overlay::SpaceEditor(_)))
}

#[test]
fn the_name_is_ready_to_be_typed_over() {
    let mut screen = editing();
    assert!(screen.is_focused(role(Role::TextInput).named("Name")));
    screen.type_text("Garden");
    assert_eq!(draft(&screen).name, "Garden");
}

#[test]
fn enter_keeps_what_was_chosen() {
    let mut screen = editing();
    screen.type_text("Garden");
    screen.press_key(Key::Enter);
    let browser = screen.state();
    assert!(!is_open(browser));
    assert_eq!(browser.state().workspace.spaces()[0].name, "Garden");
}

#[test]
fn escape_gives_the_window_its_name_and_its_colours_back() {
    let mut screen = editing();
    let before = screen.state().state().palette(screen.state().window());
    screen.type_text("Garden");
    screen.click(role(Role::RadioButton).named("Moonless"));
    let browser = screen.state();
    assert_ne!(browser.state().palette(browser.window()), before);
    screen.press_key(Key::Escape);
    let browser = screen.state();
    assert!(!is_open(browser));
    assert_eq!(browser.state().palette(browser.window()), before);
    assert_eq!(browser.state().workspace.spaces()[0].name, "Home");
}

#[test]
fn a_space_needs_a_name() {
    let mut screen = editing();
    let save = button("Save").within(editor());
    assert!(!screen.find(&save).disabled);
    screen.press_key(Key::Backspace);
    assert_eq!(draft(&screen).name, "");
    assert!(screen.find(&save).disabled);
}

#[test]
fn the_sidebar_wears_the_new_name_and_icon_before_they_are_kept() {
    let mut screen = editing();
    screen.type_text("Garden");
    let sidebar = || role(Role::Navigation);
    assert!(screen.exists(role(Role::Heading).named("Garden").within(sidebar())));
    let sun = role(Role::Tab).containing("Garden").within(sidebar());
    assert!(screen.exists(sun));
    assert_eq!(screen.state().state().workspace.spaces()[0].name, "Home");
}

#[test]
fn a_new_space_is_named_after_what_it_is() {
    let mut browser = Browser::new();
    browser.send(SpaceCommand::StartCreating);
    let mut screen = screen(browser);
    let editor = role(Role::Dialog).named("New space");
    assert!(screen.exists(&editor));
    screen.type_text("Garden");
    screen.click(button("Create the space").within(&editor));
    let spaces = screen.state().state().workspace.spaces();
    assert_eq!(spaces.last().unwrap().name, "Garden");
    assert_eq!(screen.state().window().space, spaces.last().unwrap().id);
}

#[test]
fn an_icon_is_a_drawing_or_an_emoji() {
    let mut screen = editing();
    let open = button("Icon").within(editor());
    screen.click(&open);
    screen.click(role(Role::RadioButton).named("Leaf"));
    assert_eq!(draft(&screen).icon, "leaf");
    assert_eq!(screen.find(&open).value.as_deref(), Some("Leaf"));
    screen.settle();
    screen.click(&open);
    screen.click(role(Role::RadioButton).named("\u{1f3a8}"));
    assert_eq!(draft(&screen).icon, "\u{1f3a8}");
}

/// On a computer without any font for emoji.
struct PlainFonts;

impl Images for PlainFonts {
    fn picture(&self, _key: &ImageKey) -> Option<Picture> {
        None
    }

    fn draws(&self, text: &str) -> bool {
        text.is_ascii()
    }
}

#[test]
fn emoji_that_cannot_be_drawn_are_not_offered() {
    let mut screen = Harness::new(being_edited("first-light"), |browser: &Browser| {
        solstice_views::window(
            browser.state(),
            browser.window_id(),
            &PlainFonts,
            browser.now(),
            0,
        )
    })
    .size(WINDOW.width, WINDOW.height)
    .on_message(Browser::send);
    screen.click(button("Icon").within(editor()));
    assert!(screen.exists(role(Role::RadioButton).named("Leaf")));
    assert!(!screen.exists(role(Role::RadioButton).named("\u{1f3a8}")));
    assert!(!screen.exists(role(Role::TextInput).named("Another emoji")));
}

#[test]
fn any_emoji_can_be_typed_and_words_are_left_out() {
    let mut screen = editing();
    screen.click(button("Icon").within(editor()));
    let field = role(Role::TextInput).named("Another emoji");
    screen.click(&field);
    screen.type_text("a");
    assert_eq!(draft(&screen).icon, "sun");
    screen.type_text("\u{1f98a}");
    assert_eq!(draft(&screen).icon, "\u{1f98a}");
}

#[test]
fn the_profile_is_chosen_among_those_there_are() {
    let mut screen = editing();
    let profile = role(Role::ComboBox).named("Profile");
    assert_eq!(screen.find(&profile).value.as_deref(), Some("Personal"));
    screen.click(&profile);
    screen.click(role(Role::ListBoxOption).named("Work"));
    let work = screen.state().state().workspace.profiles()[1].id;
    assert_eq!(draft(&screen).profile, work);
}

#[test]
fn a_profile_can_be_created_without_leaving_the_editor() {
    let mut screen = editing();
    let profile = role(Role::ComboBox).named("Profile");
    screen.click(&profile);
    screen.click(role(Role::ListBoxOption).named("New profile…"));
    let name = role(Role::TextInput).named("Its name");
    assert!(screen.is_focused(&name));
    screen.type_text("Family");
    assert_eq!(draft(&screen).new_profile.as_deref(), Some("Family"));
    assert_eq!(screen.state().state().workspace.profiles().len(), 2);
    screen.press_key(Key::Enter);
    let workspace = &screen.state().state().workspace;
    let family = workspace.profiles().last().unwrap();
    assert_eq!(family.name, "Family");
    assert_eq!(workspace.spaces()[0].profile, family.id);
}

#[test]
fn choosing_a_profile_again_gives_up_the_new_one() {
    let mut screen = editing();
    let profile = role(Role::ComboBox).named("Profile");
    for choice in ["New profile…", "Work"] {
        screen.click(&profile);
        screen.click(role(Role::ListBoxOption).named(choice));
    }
    assert_eq!(draft(&screen).new_profile, None);
    assert!(!screen.exists(role(Role::TextInput).named("Its name")));
}

#[test]
fn a_sky_changes_the_whole_theme_at_once() {
    let mut screen = editing();
    let moonless = role(Role::RadioButton).named("Moonless");
    screen.click(&moonless);
    assert_eq!(draft(&screen).theme, theme("moonless"));
    assert_eq!(screen.find(&moonless).checked, Some(true));
    let first = role(Role::RadioButton).named("First light");
    assert_eq!(screen.find(first).checked, Some(false));
}

#[test]
fn the_interface_can_be_kept_light_or_dark_whatever_the_colours() {
    let mut screen = editing();
    screen.click(role(Role::RadioButton).named("Dark"));
    let browser = screen.state();
    let palette = browser.state().palette(browser.window());
    assert_eq!(palette.scheme, Scheme::Dark);
}

#[test]
fn the_window_can_still_be_moved_and_the_editor_stays() {
    let mut screen = editing();
    let card = screen.state().state().layout(screen.state().window()).card;
    screen.click_at(card.right() - 20.0, card.bottom() - 20.0);
    let moves = Command::from(solstice_application::features::windows::WindowCommand::StartMoving);
    assert_eq!(screen.messages(), [moves]);
    assert!(is_open(screen.state()));
}

#[test]
fn the_tab_key_goes_around_the_editor_without_leaving_it() {
    let mut screen = editing();
    let mut seen = Vec::new();
    for _ in 0..40 {
        screen.press_key(Key::Tab);
        let focused = screen.focused().unwrap();
        seen.push(focused.name.clone());
        if focused.name == "Name" {
            break;
        }
    }
    let stops = [
        "First light",
        "Colour 1",
        "Brightness of colour 1",
        "Remove colour 1",
        "Direction of the light",
        "Strength",
        "Grain",
        "Auto",
        "Profile",
        "Cancel",
        "Save",
        "Icon",
    ];
    for stop in stops {
        assert!(seen.iter().any(|name| name == stop), "{stop} in {seen:?}");
    }
    assert_eq!(seen.last().map(String::as_str), Some("Name"));
    assert!(!seen.iter().any(|name| name == "Library"));
}
