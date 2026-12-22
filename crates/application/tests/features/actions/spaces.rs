//! Spaces and folders.

use super::*;

#[test]
fn there_is_somewhere_to_go_only_where_a_space_is() {
    let mut browser = Browser::new();
    let home = browser.window().space;
    for id in [
        ids::NEXT_SPACE,
        ids::PREVIOUS_SPACE,
        ids::DELETE_SPACE,
        ids::GO_TO_SPACE[0],
    ] {
        assert_eq!(command(&browser, id), None, "{id}");
    }
    add_space(&mut browser);
    assert_eq!(command(&browser, ids::NEXT_SPACE), None);
    assert_eq!(command(&browser, ids::GO_TO_SPACE[1]), None);
    assert_eq!(command(&browser, ids::GO_TO_SPACE[2]), None);
    let previous = SpaceCommand::Previous;
    assert_eq!(
        command(&browser, ids::PREVIOUS_SPACE),
        Some(previous.into())
    );
    let switch = SpaceCommand::Switch(home);
    assert_eq!(command(&browser, ids::GO_TO_SPACE[0]), Some(switch.into()));
}

#[test]
fn a_new_folder_gathers_the_selected_rows() {
    let mut browser = Browser::new();
    let one = browser.open("https://one.example/");
    let two = browser.open("https://two.example/");
    let space = browser.window().space;
    let create = FolderCommand::Create { space };
    assert_eq!(command(&browser, ids::NEW_FOLDER), Some(create.into()));
    browser.send(SidebarCommand::ToggleSelected(one.into()));
    browser.send(SidebarCommand::ToggleSelected(two.into()));
    browser.send(Command::Action(ids::NEW_FOLDER));
    let folder = browser.state().workspace.folders().next().unwrap();
    assert_eq!(folder.children, [two.into(), one.into()]);
}
