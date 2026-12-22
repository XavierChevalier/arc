//! With the keyboard alone, from a page to what is around and back.

use crate::support::Bench;
use solstice_application::Command;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_application::features::splits::SplitCommand;
use solstice_application::ports::engine::EngineEvent;
use solstice_domain::ids::TabId;
use solstice_domain::workspace::SplitSide;
use solstice_ui::accesskit::Role;
use solstice_ui::input::{Input, Key, KeyInput, Modifiers};

/// What has the keyboard: its role and its name.
fn focused(bench: &Bench) -> (Role, String) {
    let shell = &bench.browser.shell;
    let tree = shell.accessibility_tree(bench.window_id()).unwrap();
    let mut nodes = tree.nodes.iter();
    let (_, node) = nodes.find(|(id, _)| *id == tree.focus).unwrap();
    (node.role(), node.label().unwrap_or_default().to_owned())
}

fn is_in_page(bench: &Bench, tab: TabId) -> bool {
    let shell = &bench.browser.shell;
    let state = shell.state();
    focused(bench).0 == Role::WebView && state.active_tab(bench.window()) == Some(tab)
}

fn press(bench: &mut Bench, modifiers: Modifiers, key: Key) {
    let key = KeyInput::new((modifiers, key));
    bench.input(Input::KeyDown(key.clone()));
    bench.input(Input::KeyUp(key));
    bench.settle();
}

fn step(bench: &mut Bench) {
    press(bench, Modifiers::NONE, Key::Function(6));
}

fn step_back(bench: &mut Bench) {
    press(bench, Modifiers::SHIFT, Key::Function(6));
}

fn send(bench: &mut Bench, command: impl Into<Command>) {
    let window = bench.window_id();
    let browser = &mut bench.browser;
    browser
        .shell
        .command(&mut browser.host, window, command.into());
    bench.settle();
}

fn titled(bench: &mut Bench, url: &str, title: &str) -> TabId {
    let tab = bench.open(url);
    let title = title.into();
    bench.report(EngineEvent::TitleChanged { tab, title });
    bench.settle();
    tab
}

#[test]
fn a_key_goes_from_the_page_to_its_row_and_back() {
    let mut bench = Bench::new();
    let tab = titled(&mut bench, "https://example.com/", "Harbor");
    assert!(is_in_page(&bench, tab));
    step(&mut bench);
    let (role, name) = focused(&bench);
    assert_eq!(role, Role::TreeItem);
    assert!(name.contains("Harbor"), "{name}");
    while focused(&bench).0 != Role::WebView {
        step(&mut bench);
    }
    step_back(&mut bench);
    assert_ne!(focused(&bench).0, Role::WebView);
}

#[test]
fn a_key_goes_through_every_pane_before_the_sidebar() {
    let mut bench = Bench::new();
    let left = bench.open("https://left.example/");
    let right = bench.open("https://right.example/");
    let split = SplitCommand::With {
        target: right.into(),
        tab: left,
        side: SplitSide::Left,
    };
    send(&mut bench, split);
    send(&mut bench, SplitCommand::FocusPane(left));
    while !is_in_page(&bench, left) {
        step(&mut bench);
    }
    step(&mut bench);
    assert!(is_in_page(&bench, right));
    step(&mut bench);
    assert_eq!(focused(&bench).0, Role::TreeItem);
    step_back(&mut bench);
    assert!(is_in_page(&bench, right));
}

#[test]
fn a_hidden_sidebar_comes_for_the_keyboard_and_goes_with_it() {
    let mut bench = Bench::new();
    let tab = bench.open("https://example.com/");
    send(&mut bench, SidebarCommand::Toggle);
    assert!(is_in_page(&bench, tab));
    step(&mut bench);
    assert_eq!(focused(&bench).0, Role::TreeItem);
    assert!(bench.window().sidebar.peeking);
    while !is_in_page(&bench, tab) {
        step(&mut bench);
    }
    assert!(!bench.window().sidebar.peeking);
}

#[test]
fn the_tab_key_goes_out_of_a_page_at_both_ends() {
    let mut bench = Bench::new();
    let tab = bench.open("https://example.com/");
    for backwards in [false, true] {
        bench.report(EngineEvent::KeyboardReleased { tab, backwards });
        bench.settle();
        assert!(!is_in_page(&bench, tab), "backwards: {backwards}");
        let back = if backwards {
            Modifiers::NONE
        } else {
            Modifiers::SHIFT
        };
        press(&mut bench, back, Key::Tab);
        assert!(is_in_page(&bench, tab), "backwards: {backwards}");
    }
}
