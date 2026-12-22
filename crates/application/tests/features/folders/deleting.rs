//! Deleting folders.

use super::*;

fn delete(folder: FolderId, content: FolderContent) -> FolderCommand {
    FolderCommand::Delete { folder, content }
}

#[test]
fn the_tabs_can_stay_and_nothing_is_asked() {
    let mut browser = Browser::new();
    let (id, tabs) = folder_of(&mut browser, 3);
    browser.send(delete(id, FolderContent::Keep));
    let kept: Vec<ItemId> = tabs.iter().copied().map(ItemId::from).collect();
    assert_eq!(current(&browser).pinned, kept);
    assert_eq!(browser.window().overlay, None);
    assert_eq!(browser.active_tab(), Some(tabs[2]));
}

#[test]
fn several_tabs_go_to_the_archive_only_once_the_user_agrees() {
    let mut browser = Browser::new();
    let (id, tabs) = folder_of(&mut browser, 2);
    let outside = browser.open("https://outside.example/");
    browser.activate(tabs[0]);
    browser.send(delete(id, FolderContent::Archive));
    let Some(Overlay::Confirm(confirmation)) = &browser.window().overlay else {
        panic!("nothing was asked");
    };
    let expected = Question::DeleteFolder {
        name: "New folder".into(),
        tabs: 2,
    };
    assert_eq!(confirmation.question, expected);
    assert_eq!(browser.state().workspace.tab_count(), 3);

    browser.send(Command::Confirm(true));
    let state = browser.state();
    assert_eq!(state.workspace.tab_count(), 1);
    assert_eq!(state.workspace.archive().len(), 2);
    assert_eq!(browser.engine().page(tabs[0]), None);
    // The tab on screen left: the one before it comes back.
    assert_eq!(browser.active_tab(), Some(outside));
    assert_eq!(browser.engine().visible_pages(), [outside]);
    assert_eq!(browser.window().recent, [outside]);
}

#[test]
fn a_single_tab_goes_without_a_question() {
    let mut browser = Browser::new();
    let (id, tabs) = folder_of(&mut browser, 1);
    browser.send(delete(id, FolderContent::Archive));
    assert_eq!(browser.window().overlay, None);
    assert_eq!(browser.state().workspace.archive()[0].tab.id, tabs[0]);
    assert_eq!(browser.active_tab(), None);
}
