//! Spaces and profiles.

use super::*;
use solstice_application::features::spaces::{ProfileCommand, SpaceCommand};
use solstice_application::state::{Overlay, Question};
use solstice_domain::ids::{ProfileId, SpaceId};
use solstice_domain::workspace::ArchiveAfter;
use solstice_ui::PointerButton;

/// Two spaces, "Home" and "NewSpace", and two profiles, "Personal" and "Work", which is unused.
pub(super) fn furnished() -> Browser {
    let mut browser = Browser::new();
    browser.send(ProfileCommand::Create {
        name: "Work".into(),
    });
    browser.send(SpaceCommand::StartCreating);
    browser.send(SpaceCommand::SaveDraft);
    browser.send(SettingsCommand::Open(SettingsSection::Spaces));
    browser
}

fn space(screen: &Screen, name: &str) -> SpaceId {
    let mut spaces = screen.state().state().workspace.spaces().iter();
    spaces.find(|space| space.name == name).unwrap().id
}

fn names(screen: &Screen) -> Vec<&str> {
    let spaces = screen.state().state().workspace.spaces().iter();
    spaces.map(|space| space.name.as_str()).collect()
}

fn profile(screen: &Screen, name: &str) -> Option<ProfileId> {
    let mut profiles = screen.state().state().workspace.profiles().iter();
    let found = profiles.find(|profile| profile.name == name)?;
    Some(found.id)
}

#[test]
fn a_space_is_edited_from_its_row() {
    let mut screen = shown(furnished());
    screen.take_messages();
    screen.click(button("Edit NewSpace"));
    let edited = SpaceCommand::StartEditing(space(&screen, "NewSpace"));
    assert_eq!(screen.messages(), [edited.into()]);
}

#[test]
fn a_space_moves_from_its_menu() {
    let mut screen = shown(furnished());
    choose_in_menu(&mut screen, "NewSpace", "Move up");
    assert_eq!(names(&screen), ["NewSpace", "Home"]);
    choose_in_menu(&mut screen, "NewSpace", "Move down");
    assert_eq!(names(&screen), ["Home", "NewSpace"]);
}

#[test]
fn a_space_moves_when_it_is_carried_over_another() {
    let mut screen = shown(furnished());
    // The row begins far on the left of its buttons.
    let [first, last] = ["Edit Home", "Edit NewSpace"].map(|name| screen.bounds(button(name)));
    let [x, y] = [first.x - 200.0, first.center()[1]];
    screen.move_pointer(x, y);
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(x, y + 20.0);
    screen.move_pointer(x, last.bottom());
    screen.release_button(PointerButton::Primary);
    screen.settle();
    assert_eq!(names(&screen), ["NewSpace", "Home"]);
}

#[test]
fn the_ends_of_the_list_have_nowhere_further_to_go() {
    let mut screen = shown(furnished());
    screen.click(button("More about Home"));
    screen.settle();
    let is_disabled = |line: &str| screen.find(role(Role::MenuItem).named(line)).disabled;
    assert!(is_disabled("Move up"));
    assert!(!is_disabled("Move down"));
}

#[test]
fn deleting_a_space_is_asked_twice() {
    let mut screen = shown(furnished());
    choose_in_menu(&mut screen, "NewSpace", "Delete…");
    assert_eq!(names(&screen), ["Home", "NewSpace"]);
    let window = screen.state().window();
    let asked = match &window.overlay {
        Some(Overlay::Confirm(confirmation)) => Some(&confirmation.question),
        _ => None,
    };
    assert!(matches!(asked, Some(Question::DeleteSpace { .. })));
}

#[test]
fn the_last_space_stays() {
    let mut screen = page(SettingsSection::Spaces);
    screen.click(button("More about Home"));
    screen.settle();
    let delete = role(Role::MenuItem).named("Delete…");
    assert!(screen.find(delete).disabled);
}

#[test]
fn a_profile_is_created_with_the_keyboard() {
    let mut screen = shown(furnished());
    screen.click(button("New profile"));
    screen.settle();
    assert!(screen.is_focused(field("Name of the profile")));
    screen.type_text("Club");
    screen.press_key(Key::Enter);
    screen.settle();
    assert!(profile(&screen, "Club").is_some());
    assert!(!screen.exists(field("Name of the profile")));
}

#[test]
fn a_profile_is_renamed_in_its_row() {
    let mut screen = shown(furnished());
    let work = profile(&screen, "Work");
    screen.click(button("Rename Work"));
    screen.settle();
    fill(&mut screen, "Name of the profile", "Office");
    screen.click(button("Save"));
    screen.settle();
    assert_eq!(profile(&screen, "Office"), work);
    assert_eq!(profile(&screen, "Work"), None);
}

#[test]
fn escape_leaves_the_name_as_it_was() {
    let mut screen = shown(furnished());
    screen.click(button("Rename Work"));
    screen.settle();
    screen.type_text("Office");
    screen.press_key(Key::Escape);
    screen.settle();
    assert!(profile(&screen, "Work").is_some());
    assert!(!screen.exists(field("Name of the profile")));
}

#[test]
fn a_profile_can_only_be_deleted_once_no_space_uses_it() {
    let mut screen = shown(furnished());
    assert!(is_said(&screen, "Used by Home, NewSpace"));
    assert!(is_said(&screen, "No space uses it"));
    let used = screen.find(button("Delete Personal"));
    assert!(used.disabled);
    assert!(
        used.description
            .is_some_and(|why| why.contains("uses this profile"))
    );
    screen.take_messages();
    screen.click(button("Delete Work"));
    let work = profile(&screen, "Work").unwrap();
    assert_eq!(screen.messages(), [ProfileCommand::Delete(work).into()]);
}

#[test]
fn each_profile_has_its_own_delay() {
    let mut screen = shown(furnished());
    let list = "When to put away the unused tabs of Work";
    choose(&mut screen, list, "Never");
    let profiles = screen.state().state().workspace.profiles().iter();
    let delays: Vec<_> = profiles.map(|profile| profile.archive_after).collect();
    assert_eq!(delays, [ArchiveAfter::TwelveHours, ArchiveAfter::Never]);
}

#[test]
fn new_spaces_and_new_profiles_start_as_chosen() {
    let mut screen = shown(furnished());
    choose(&mut screen, "Profile of a new space", "Work");
    assert_eq!(settings(&screen).default_profile, profile(&screen, "Work"));
    choose(&mut screen, "Profile of a new space", "The current one");
    assert_eq!(settings(&screen).default_profile, None);
    choose(&mut screen, "Unused tabs of a new profile", "After 30 days");
    let delay = settings(&screen).default_archive_after;
    assert_eq!(delay, ArchiveAfter::ThirtyDays);
}
