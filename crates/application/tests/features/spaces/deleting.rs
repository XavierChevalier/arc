//! Deleting spaces.

use super::*;

#[test]
fn a_space_with_tabs_is_deleted_only_once_the_user_agrees() {
    let (mut browser, [_, work, _], [_, work_tab, _]) = three_spaces();
    browser.send(SpaceCommand::Delete(work));
    let Some(Overlay::Confirm(confirmation)) = &browser.window().overlay else {
        panic!("nothing was asked");
    };
    let expected = Question::DeleteSpace {
        name: "Work".into(),
        tabs: 1,
    };
    assert_eq!(confirmation.question, expected);

    browser.send(Command::Confirm(false));
    assert_eq!(spaces(&browser), ["Home", "Work", "Travel"]);

    browser.send(SpaceCommand::Delete(work));
    browser.send(Command::Confirm(true));
    assert_eq!(spaces(&browser), ["Home", "Travel"]);
    assert_eq!(browser.engine().page(work_tab), None);
    assert_eq!(browser.state().workspace.archive()[0].tab.id, work_tab);
}

#[test]
fn an_empty_space_goes_without_a_question() {
    let mut browser = Browser::new();
    let work = add_space(&mut browser, "Work");
    browser.send(SpaceCommand::Delete(work));
    assert_eq!(spaces(&browser), ["Home"]);
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn the_last_space_stays_and_the_user_is_told_why() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    browser.send(SpaceCommand::Delete(browser.window().space));
    assert_eq!(spaces(&browser), ["Home"]);
    assert_eq!(browser.window().overlay, None);
    assert_eq!(problems(&browser), [&Message::Problem(Problem::LastSpace)]);
}

#[test]
fn every_window_that_showed_the_space_falls_back_to_its_neighbour() {
    let (mut browser, [home, work, travel], [home_tab, work_tab, travel_tab]) = three_spaces();
    let first = browser.window_id();
    browser.send(SpaceCommand::Switch(travel));
    browser.send(WindowCommand::New);
    let second = browser.window_id();
    browser.activate(home_tab);
    browser.activate(work_tab);
    browser.activate(travel_tab);
    browser.send(WindowCommand::New);
    browser.send(SpaceCommand::Switch(home));
    let third = browser.window_id();

    browser.send(SpaceCommand::Delete(travel));
    browser.send(Command::Confirm(true));
    let shown = |id| {
        let window = browser.state().window(id).unwrap();
        (window.space, browser.state().active_tab(window))
    };
    // The last space has its neighbour before it.
    assert_eq!(shown(first), (work, Some(work_tab)));
    assert_eq!(shown(second), (work, Some(work_tab)));
    assert_eq!(shown(third).0, home);
    assert_eq!(browser.window_id(), third);
}

#[test]
fn a_mini_window_sends_its_page_to_the_neighbour_from_then_on() {
    let mut browser = Browser::new();
    let home = browser.window().space;
    let work = add_space(&mut browser, "Work");
    let main = browser.window_id();
    browser.send(WindowCommand::NewMini);
    let mini = browser.window_id();
    browser.arrange(|state| {
        state.windows.get_mut(&mini).unwrap().space = work;
    });
    browser.send_from(main, SpaceCommand::Delete(work));
    assert_eq!(browser.state().window(mini).unwrap().space, home);
}

#[test]
fn the_space_that_follows_takes_over() {
    let (mut browser, [home, work, _], [_, work_tab, _]) = three_spaces();
    browser.send(SpaceCommand::Delete(home));
    browser.send(Command::Confirm(true));
    assert_eq!(browser.window().space, work);
    assert_eq!(browser.active_tab(), Some(work_tab));
}
