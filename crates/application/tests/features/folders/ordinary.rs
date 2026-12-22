//! Creating and changing folders.

use super::*;

#[test]
fn a_new_folder_waits_for_its_name() {
    let mut browser = Browser::new();
    let (first, _) = folder_of(&mut browser, 0);
    let space = browser.window().space;
    browser.send(FolderCommand::Create { space });
    let created = top_folder(&browser);
    assert_ne!(created, first);
    assert_eq!(folder(&browser, created).name, "New folder");
    assert_eq!(
        browser.window().sidebar.renaming,
        Some(Renaming::Item(created.into()))
    );
}

#[test]
fn selected_tabs_are_gathered_in_the_order_of_the_sidebar() {
    let mut browser = Browser::new();
    let bottom = browser.open("https://one.example/");
    let middle = browser.open("https://two.example/");
    let top = browser.open("https://three.example/");
    browser.send(SidebarCommand::ToggleSelected(bottom.into()));
    browser.send(SidebarCommand::ToggleSelected(top.into()));
    browser.send(FolderCommand::Wrap(vec![bottom.into(), top.into()]));
    let created = top_folder(&browser);
    assert_eq!(
        folder(&browser, created).children,
        [top.into(), bottom.into()]
    );
    assert_eq!(current(&browser).today, [middle.into()]);
    assert!(browser.window().sidebar.selection.is_empty());
    assert_eq!(
        browser.window().sidebar.renaming,
        Some(Renaming::Item(created.into()))
    );
}

#[test]
fn a_folder_that_would_be_too_deep_is_refused_with_an_explanation() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    for _ in 0..MAX_FOLDER_DEPTH {
        browser.send(FolderCommand::Wrap(vec![tab.into()]));
    }
    browser.send(FolderCommand::Wrap(vec![tab.into()]));
    let folders = browser.state().workspace.folders().count();
    assert_eq!(folders, MAX_FOLDER_DEPTH);
    assert_eq!(
        browser.window().toasts.last().unwrap().message,
        Message::Problem(Problem::FolderTooDeep)
    );
}

#[test]
fn favourites_are_gathered_in_the_space_on_screen_after_the_other_tabs() {
    let mut browser = Browser::new();
    let favorite = browser.open("https://one.example/");
    let tab = browser.open("https://two.example/");
    browser.send(TabCommand::ToggleFavorite(favorite));
    browser.send(FolderCommand::Wrap(vec![favorite.into()]));
    let gathered = folder(&browser, top_folder(&browser)).children.clone();
    assert_eq!(gathered, [ItemId::Tab(favorite)]);

    browser.send(TabCommand::ToggleFavorite(favorite));
    browser.send(FolderCommand::Wrap(vec![favorite.into(), tab.into()]));
    let gathered = browser.state().workspace.locate(favorite).unwrap();
    let with_the_other = browser.state().workspace.locate(tab).unwrap();
    assert_eq!(gathered.container, with_the_other.container);
    assert!(with_the_other.index < gathered.index);
}

#[test]
fn folders_of_a_private_window_stay_private() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let space = browser.window().space;
    browser.send(FolderCommand::Create { space });
    let state = browser.state();
    assert_eq!(state.workspace.folders().count(), 0);
    assert_eq!(state.private.as_ref().unwrap().folders().count(), 1);
}

#[test]
fn a_folder_opens_and_closes() {
    let mut browser = Browser::new();
    let (id, _) = folder_of(&mut browser, 1);
    browser.send(FolderCommand::Toggle(id));
    assert!(folder(&browser, id).collapsed);
    browser.send(FolderCommand::Toggle(id));
    assert!(!folder(&browser, id).collapsed);
}

#[test]
fn a_folder_takes_an_icon_and_gives_it_back() {
    let mut browser = Browser::new();
    let (id, _) = folder_of(&mut browser, 0);
    let icon = Some("leaf".to_owned());
    let set = |icon| FolderCommand::SetIcon { folder: id, icon };
    browser.send(set(icon.clone()));
    assert_eq!(folder(&browser, id).icon, icon);
    browser.send(set(None));
    assert_eq!(folder(&browser, id).icon, None);
}
