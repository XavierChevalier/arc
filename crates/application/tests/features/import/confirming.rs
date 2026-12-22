//! Adding what was read.

use super::*;
use solstice_application::effect::Effect;

#[test]
fn bookmarks_go_in_a_folder_pinned_in_the_current_space() {
    let mut browser = Browser::new();
    let open = browser.open("https://example.com/");
    let file = bookmark_file(&[
        ("Bread", &["https://rye.example/", "https://spelt.example/"]),
        ("", &["https://nameless.example/"]),
    ]);
    import(&mut browser, &file);
    let expected = "ImportedFolder\n  \
         Bread\n    https://rye.example/\n    https://spelt.example/\n  \
         New folder\n    https://nameless.example/\n";
    let workspace = &browser.state().workspace;
    assert_eq!(outline(workspace, &current(&browser).pinned), expected);
    assert!(only_folder(&browser).collapsed);
    assert_eq!(browser.active_tab(), Some(open));
    assert_eq!(browser.state().import.ready, None);
    let toast = browser.window().toasts.last().unwrap();
    assert_eq!(toast.message, Message::BookmarksImported { tabs: 3 });
}

#[test]
fn the_folder_comes_before_what_was_pinned() {
    let mut browser = Browser::new();
    let pinned = browser.open("https://example.com/");
    browser.send(TabCommand::TogglePin(pinned.into()));
    let file = bookmark_file(&[("Bread", &["https://rye.example/"])]);
    import(&mut browser, &file);
    let last = current(&browser).pinned.last().copied();
    assert_eq!(
        (current(&browser).pinned.len(), last),
        (2, Some(pinned.into()))
    );
}

#[test]
fn imported_tabs_wait_to_be_opened() {
    let mut browser = Browser::new();
    let file = bookmark_file(&[("Bread", &["https://rye.example/"])]);
    import(&mut browser, &file);
    assert_eq!(browser.state().pages.len(), 0);
    let tab = browser.state().workspace.tabs().next().unwrap();
    assert_eq!(tab.home_url.as_deref(), Some("https://rye.example/"));
}

#[test]
fn spaces_become_spaces_and_their_shared_tiles_favourites() {
    let mut browser = Browser::new();
    import(&mut browser, &sidebar_file(&["Work", "", "Home"], 2));
    let state = browser.state();
    let names: Vec<_> = state.workspace.spaces().iter().map(|s| &s.name).collect();
    // "Home" is already there, and a space needs a name.
    assert_eq!(names, ["Home", "Work", "NewSpace", "Home 2"]);
    let work = &state.workspace.spaces()[1];
    assert_eq!(outline(&state.workspace, &work.pinned), "Tab of Work\n");
    assert_ne!(work.theme, state.workspace.spaces()[2].theme);
    assert_eq!(state.workspace.profiles()[0].favorites.len(), 2);
    assert_eq!(current(&browser).name, "Home");
    assert_eq!(current(&browser).pinned, []);
    let toast = browser.window().toasts.last().unwrap();
    assert_eq!(toast.message, Message::BookmarksImported { tabs: 5 });
}

#[test]
fn tiles_beyond_the_limit_go_in_the_folder() {
    let mut browser = Browser::new();
    for index in 0..3 {
        let tab = browser.open(&format!("https://mine{index}.example/"));
        let space = browser.window().space;
        browser.arrange(|state| {
            state.workspace.toggle_favorite(tab, space).unwrap();
        });
    }
    import(&mut browser, &sidebar_file(&["Work"], 12));
    let favorites = &browser.state().workspace.profiles()[0].favorites;
    assert_eq!(favorites.len(), MAX_FAVORITES);
    assert_eq!(only_folder(&browser).children.len(), 3);
}

#[test]
fn the_history_joins_that_of_the_profile() {
    let mut browser = Browser::new();
    let file = bookmark_file(&[("Bread", &["https://rye.example/"])]);
    let ask = start_reading(&mut browser);
    let bytes = file.into_bytes();
    browser.storage(StorageEvent::FileRead { ask, bytes });
    let visit = solstice_domain::importing::ImportedVisit {
        url: "https://rye.example/".into(),
        title: "Rye".into(),
        visited_at: browser.now(),
        visit_count: 4,
    };
    browser.arrange(|state| {
        let ready = state.import.ready.as_mut().unwrap();
        ready.history.push(visit.clone());
    });
    browser.take_effects();
    browser.send(ImportCommand::Confirm);
    let expected = Effect::History(HistoryRequest::Import {
        profile: current(&browser).profile,
        visits: vec![visit],
    });
    assert!(browser.take_effects().contains(&expected));
}

#[test]
fn a_file_without_history_leaves_the_history_alone() {
    let mut browser = Browser::new();
    let file = bookmark_file(&[("Bread", &["https://rye.example/"])]);
    import(&mut browser, &file);
    let effects = browser.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::History(_))));
}

#[test]
fn what_is_imported_from_a_private_window_is_kept() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let file = bookmark_file(&[("Bread", &["https://rye.example/"])]);
    import(&mut browser, &file);
    let state = browser.state();
    assert_eq!(state.private.as_ref().unwrap().tab_count(), 0);
    assert_eq!(state.workspace.tab_count(), 1);
}

/// A chain of folders this deep, each holding a link before the next folder.
fn nested(depth: usize) -> String {
    let mut html = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<DL><p>\n");
    for level in 0..depth {
        write!(
            html,
            "<DT><H3>Level {level}</H3>\n<DL><p>\n\
             <DT><A HREF=\"https://level{level}.example/\">Link {level}</A>\n"
        )
        .unwrap();
    }
    html.push_str(&"</DL><p>\n".repeat(depth + 1));
    html
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    #[test]
    fn no_link_is_lost_however_deep_the_folders_are(depth in 1_usize..12) {
        let mut browser = Browser::new();
        import(&mut browser, &nested(depth));
        let workspace = &browser.state().workspace;
        prop_assert_eq!(workspace.tab_count(), depth);
        prop_assert_eq!(workspace.violations(), []);
        prop_assert_eq!(workspace.folders().count(), (depth + 1).min(MAX_FOLDER_DEPTH));
        // In the order of the file, from top to bottom.
        let folder: FolderId = only_folder(&browser).id;
        let titles: Vec<_> = workspace
            .tabs_in(folder)
            .into_iter()
            .map(|tab: TabId| workspace.tab(tab).unwrap().title.clone())
            .collect();
        let expected: Vec<_> = (0..depth).map(|level| format!("Link {level}")).collect();
        prop_assert_eq!(titles, expected);
    }
}
