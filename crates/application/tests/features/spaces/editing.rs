//! Creating, changing and moving spaces.

use super::*;
use solstice_application::features::settings::SettingsCommand;

#[test]
fn a_new_space_is_suggested_ready_to_be_saved() {
    let mut browser = Browser::new();
    browser.send(SpaceCommand::StartCreating);
    let suggested = draft(&browser).clone();
    assert_eq!(suggested.name, "NewSpace");
    assert_eq!(suggested.profile, current(&browser).profile);
    assert!(Preset::matching(&suggested.theme).is_some());
    assert_ne!(suggested.theme, current(&browser).theme);
    assert_ne!(suggested.icon, current(&browser).icon);
    assert_eq!(spaces(&browser), ["Home"]);
}

#[test]
fn a_new_space_uses_the_profile_chosen_for_them() {
    let mut browser = Browser::new();
    let work = add_profile(&mut browser, "Work");
    let mut settings = (*browser.state().settings).clone();
    settings.default_profile = Some(work);
    browser.send(SettingsCommand::Replace(Box::new(settings)));
    browser.send(SpaceCommand::StartCreating);
    assert_eq!(draft(&browser).profile, work);
}

#[test]
fn suggestions_are_not_repeated_until_every_sky_is_taken() {
    let mut browser = Browser::new();
    for _ in 1..PRESETS.len() {
        browser.send(SpaceCommand::StartCreating);
        browser.send(SpaceCommand::SaveDraft);
    }
    let spaces = browser.state().workspace.spaces();
    let same = |a: &Space, b: &Space| a.name == b.name || a.theme == b.theme;
    for (index, space) in spaces.iter().enumerate() {
        let twin = spaces[..index].iter().find(|other| same(other, space));
        assert_eq!(twin, None);
    }
    browser.send(SpaceCommand::StartCreating);
    browser.send(SpaceCommand::SaveDraft);
    assert_eq!(browser.state().workspace.spaces().len(), PRESETS.len() + 1);
}

#[test]
fn the_window_wears_the_colours_of_the_draft_until_it_is_cancelled() {
    let mut browser = Browser::new();
    let before = browser.state().palette(browser.window());
    browser.send(SpaceCommand::StartEditing(browser.window().space));
    assert_eq!(browser.state().palette(browser.window()), before);
    change_draft(&mut browser, |draft| draft.theme = PRESETS[7].theme());
    assert_ne!(browser.state().palette(browser.window()), before);
    browser.send(SpaceCommand::CancelDraft);
    assert_eq!(browser.state().palette(browser.window()), before);
    assert_eq!(current(&browser).theme, PRESETS[0].theme());
}

#[test]
fn a_new_space_opens_empty_after_the_others() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    let space = add_space(&mut browser, "Work");
    assert_eq!(spaces(&browser), ["Home", "Work"]);
    assert_eq!(browser.window().space, space);
    assert_eq!(browser.window().overlay, None);
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn a_space_keeps_its_tabs_when_its_look_changes() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    browser.send(SpaceCommand::StartEditing(browser.window().space));
    change_draft(&mut browser, |draft| {
        draft.name = "Den".into();
        draft.icon = "moon".into();
        draft.theme = PRESETS[3].theme();
    });
    browser.send(SpaceCommand::SaveDraft);
    let space = current(&browser);
    assert_eq!((space.name.as_str(), space.icon.as_str()), ("Den", "moon"));
    assert_eq!(space.theme, PRESETS[3].theme());
    assert_eq!(space.today, [tab.into()]);
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn a_blank_name_is_explained_and_the_editor_stays() {
    let mut browser = Browser::new();
    browser.send(SpaceCommand::StartCreating);
    change_draft(&mut browser, |draft| draft.name = "  ".into());
    browser.send(SpaceCommand::SaveDraft);
    assert_eq!(draft(&browser).name, "  ");
    assert_eq!(problems(&browser), [&Message::Problem(Problem::BlankName)]);
    assert_eq!(spaces(&browser), ["Home"]);
}

#[test]
fn a_space_can_come_with_a_profile_of_its_own() {
    let mut browser = Browser::new();
    let personal = current(&browser).profile;
    browser.send(SpaceCommand::StartCreating);
    change_draft(&mut browser, |draft| {
        draft.name = "Work".into();
        draft.new_profile = Some("Office".into());
    });
    browser.send(SpaceCommand::SaveDraft);
    let profiles = browser.state().workspace.profiles();
    let office = profiles.iter().find(|profile| profile.name == "Office");
    assert_eq!(profiles.len(), 2);
    assert_eq!(Some(current(&browser).profile), office.map(|it| it.id));
    assert_ne!(current(&browser).profile, personal);
}

#[test]
fn no_profile_is_created_for_a_space_that_is_refused() {
    let mut browser = Browser::new();
    browser.send(SpaceCommand::StartCreating);
    change_draft(&mut browser, |draft| {
        draft.name = " ".into();
        draft.new_profile = Some("Office".into());
    });
    browser.send(SpaceCommand::SaveDraft);
    browser.send(SpaceCommand::CancelDraft);
    assert_eq!(browser.state().workspace.profiles().len(), 1);
}

#[test]
fn a_draft_cannot_be_turned_towards_another_space() {
    let mut browser = Browser::new();
    let home = browser.window().space;
    add_space(&mut browser, "Work");
    browser.send(SpaceCommand::StartEditing(home));
    change_draft(&mut browser, |draft| {
        draft.space = None;
        draft.name = "Den".into();
    });
    browser.send(SpaceCommand::SaveDraft);
    assert_eq!(spaces(&browser), ["Den", "Work"]);
}

#[test]
fn a_change_without_an_editor_is_ignored() {
    let mut browser = Browser::new();
    browser.send(SpaceCommand::StartCreating);
    let stray = Box::new(draft(&browser).clone());
    browser.send(SpaceCommand::CancelDraft);
    browser.send(SpaceCommand::Draft(stray));
    browser.send(SpaceCommand::SaveDraft);
    assert_eq!(browser.window().overlay, None);
    assert_eq!(spaces(&browser), ["Home"]);
}

#[test]
fn private_and_mini_windows_do_not_create_spaces() {
    for window in [WindowCommand::NewPrivate, WindowCommand::NewMini] {
        let mut browser = Browser::new();
        browser.send(window);
        let before = browser.window().overlay.clone();
        browser.send(SpaceCommand::StartCreating);
        assert_eq!(browser.window().overlay, before);
    }
}

#[test]
fn a_space_is_renamed_from_the_sidebar() {
    let mut browser = Browser::new();
    let space = browser.window().space;
    browser.send(SidebarCommand::StartRenaming(Renaming::Space(space)));
    browser.send(SpaceCommand::Rename {
        space,
        name: " Den ".into(),
    });
    assert_eq!(spaces(&browser), ["Den"]);
    assert_eq!(browser.window().sidebar.renaming, None);
}

#[test]
fn spaces_are_reordered() {
    let (mut browser, [_, _, travel], _) = three_spaces();
    browser.send(SpaceCommand::Move {
        space: travel,
        index: 0,
    });
    assert_eq!(spaces(&browser), ["Travel", "Home", "Work"]);
}

#[test]
fn live_pages_load_again_when_their_space_changes_profile() {
    let mut browser = Browser::new();
    let hidden = browser.open("https://one.example/");
    browser.arrange(|state| {
        let page = &mut state.pages.get_mut(&hidden).unwrap().page;
        page.zoom = 1.5;
        page.muted = true;
    });
    let shown = browser.open("https://two.example/");
    let work = add_profile(&mut browser, "Work");
    browser.send(SpaceCommand::StartEditing(browser.window().space));
    change_draft(&mut browser, |draft| draft.profile = work);
    browser.send(SpaceCommand::SaveDraft);
    for tab in [hidden, shown] {
        let page = browser.engine().page(tab).unwrap();
        assert_eq!(page.storage, StorageKind::Persistent(work));
    }
    assert_eq!(browser.engine().visible_pages(), [shown]);
    let page = browser.engine().page(shown).unwrap();
    assert_eq!(page.url, "https://two.example/");
    // What the user chose for a tab is not lost on the way.
    let page = browser.engine().page(hidden).unwrap();
    assert_eq!((page.zoom, page.muted), (1.5, true));
}

#[test]
fn a_space_can_be_painted_without_its_editor() {
    let mut browser = Browser::new();
    let space = browser.window().space;
    let theme = PRESETS[6].theme();
    let paint = SpaceCommand::Paint {
        space,
        theme: theme.clone(),
    };
    browser.send(paint);
    assert_eq!(current(&browser).theme, theme);
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn a_space_renamed_to_nothing_keeps_its_name_and_the_user_is_told_why() {
    let mut browser = Browser::new();
    let space = current(&browser).id;
    let name = " ".into();
    browser.send(SpaceCommand::Rename { space, name });
    assert_eq!(current(&browser).name, "Home");
    assert_eq!(problems(&browser), [&Message::Problem(Problem::BlankName)]);
}

#[test]
fn a_new_space_does_not_ask_for_a_profile_that_was_deleted() {
    let mut browser = Browser::new();
    let known = current(&browser).profile;
    browser.arrange(|state| state.settings.default_profile = Some(ProfileId(9_999)));
    browser.send(SpaceCommand::StartCreating);
    assert_eq!(draft(&browser).profile, known);
}
