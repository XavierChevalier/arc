//! Going from one space to another.

use super::*;

#[test]
fn each_space_comes_back_on_the_tab_it_was_left_on() {
    let (mut browser, [home, work, _], [home_tab, work_tab, _]) = three_spaces();
    browser.open("https://home.example/other");
    browser.activate(home_tab);
    browser.send(SpaceCommand::Switch(work));
    assert_eq!(browser.active_tab(), Some(work_tab));
    assert_eq!(browser.engine().visible_pages(), [work_tab]);
    browser.send(SpaceCommand::Switch(home));
    assert_eq!(browser.active_tab(), Some(home_tab));
}

#[test]
fn a_tab_that_was_unloaded_loads_again() {
    let (mut browser, [_, work, _], [_, work_tab, _]) = three_spaces();
    browser.arrange(|state| {
        state.pages.remove(&work_tab);
    });
    browser.send(SpaceCommand::Switch(work));
    assert_eq!(browser.engine().visible_pages(), [work_tab]);
}

#[test]
fn a_tab_that_went_elsewhere_does_not_come_back() {
    let (mut browser, [home, work, _], [_, work_tab, _]) = three_spaces();
    browser.arrange(|state| {
        let destination = Destination::Today {
            space: home,
            index: 0,
        };
        state.workspace.move_item(work_tab, destination).unwrap();
    });
    browser.send(SpaceCommand::Switch(work));
    assert_eq!(browser.window().space, work);
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn a_favourite_stays_on_screen_in_the_spaces_that_share_it() {
    let (mut browser, [home, work, _], [home_tab, ..]) = three_spaces();
    browser.arrange(|state| {
        state.workspace.toggle_favorite(home_tab, home).unwrap();
    });
    browser.send(SpaceCommand::Switch(work));
    browser.activate(home_tab);
    browser.send(SpaceCommand::Switch(home));
    browser.send(SpaceCommand::Switch(work));
    assert_eq!(browser.window().space, work);
    assert_eq!(browser.active_tab(), Some(home_tab));
}

#[test]
fn neighbours_follow_the_horizon_and_stop_at_both_ends() {
    let (mut browser, [home, work, travel], _) = three_spaces();
    let mut path = Vec::new();
    for command in [
        SpaceCommand::Previous,
        SpaceCommand::Next,
        SpaceCommand::Next,
        SpaceCommand::Next,
        SpaceCommand::Previous,
    ] {
        browser.send(command);
        path.push(browser.window().space);
    }
    assert_eq!(path, [home, work, travel, travel, work]);
}

#[test]
fn windows_go_from_space_to_space_independently() {
    let (mut browser, [home, work, _], _) = three_spaces();
    let first = browser.window_id();
    browser.send(WindowCommand::New);
    browser.send(SpaceCommand::Switch(work));
    let state = browser.state();
    assert_eq!(state.window(first).unwrap().space, home);
    assert_eq!(browser.window().space, work);
}

#[test]
fn an_unknown_space_is_ignored() {
    let (mut browser, [home, ..], [home_tab, ..]) = three_spaces();
    browser.send(SpaceCommand::Switch(SpaceId(999)));
    assert_eq!(browser.window().space, home);
    assert_eq!(browser.active_tab(), Some(home_tab));
}

#[test]
fn a_mini_window_stays_out_of_spaces() {
    let (mut browser, [_, work, _], _) = three_spaces();
    browser.send(WindowCommand::NewMini);
    let before = browser.window().space;
    browser.send(SpaceCommand::Switch(work));
    browser.send(SpaceCommand::Next);
    browser.send(SpaceCommand::Swipe(400.0));
    browser.send(SpaceCommand::EndSwipe(0.0));
    assert_eq!(browser.window().space, before);
    assert_eq!(browser.window().sidebar.swipe, None);
}

#[test]
fn a_film_that_covered_the_window_gives_it_back_to_the_next_space() {
    let (mut browser, [home, work, _], [home_tab, ..]) = three_spaces();
    browser.send(SpaceCommand::Switch(home));
    let window = browser.window_id();
    browser.report(EngineEvent::FullscreenChanged {
        tab: home_tab,
        fullscreen: true,
    });
    browser.take_effects();
    browser.send(SpaceCommand::Switch(work));
    let effects = browser.take_effects();
    let exit = Effect::Engine(EngineRequest::ExitFullscreen { tab: home_tab });
    let restore = Effect::Window(window, WindowRequest::SetFullscreen(false));
    assert!(effects.contains(&exit) && effects.contains(&restore));
}

#[test]
fn a_name_being_changed_is_given_up_with_the_space() {
    let (mut browser, [_, work, _], [tab, ..]) = three_spaces();
    browser.send(SidebarCommand::StartRenaming(Renaming::Item(tab.into())));
    browser.send(SpaceCommand::Switch(work));
    assert_eq!(browser.window().sidebar.renaming, None);
}
