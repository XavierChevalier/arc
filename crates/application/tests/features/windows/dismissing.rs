//! Escape closes one thing at a time.

use solstice_application::Command;
use solstice_application::features::find::FindCommand;
use solstice_application::features::preview::PreviewCommand;
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::tweaks::TweakCommand;
use solstice_application::ports::engine::{ContextTarget, EngineEvent};
use solstice_application::state::{Overlay, Window};
use solstice_domain::ids::TabId;
use solstice_testkit::browser::Browser;

/// What Escape could close, from the top.
fn open_things(browser: &Browser, tab: TabId) -> Vec<&'static str> {
    let window = browser.window();
    let find = &browser.state().page(tab).unwrap().page.find;
    [
        ("menu", window.page_menu.is_some()),
        ("overlay", window.overlay.is_some()),
        ("preview", window.preview.is_some()),
        ("find", find.is_some()),
        ("renaming", window.sidebar.renaming.is_some()),
        ("selection", !window.sidebar.selection.is_empty()),
        ("fullscreen", window.covering_tab.is_some()),
    ]
    .into_iter()
    .filter_map(|(name, is_open)| is_open.then_some(name))
    .collect()
}

fn arrange(browser: &mut Browser, change: impl FnOnce(&mut Window)) {
    let window = browser.window_id();
    browser.arrange(|state| change(state.windows.get_mut(&window).unwrap()));
}

#[test]
fn things_close_one_by_one_from_the_top() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    browser.report(EngineEvent::FullscreenChanged {
        tab,
        fullscreen: true,
    });
    arrange(&mut browser, |window| {
        window.sidebar.selection = [tab.into()].into_iter().collect();
        window.sidebar.renaming = Some(Renaming::Item(tab.into()));
    });
    browser.send(FindCommand::Open);
    let url = "https://link.example/".into();
    browser.send(PreviewCommand::Open { url });
    arrange(&mut browser, |window| {
        window.overlay = Some(Overlay::SitePanel);
    });
    let target = ContextTarget::default();
    browser.report(EngineEvent::ContextMenu { tab, target });

    let mut left = open_things(&browser, tab);
    assert_eq!(left.len(), 7);
    while !left.is_empty() {
        browser.send(Command::Dismiss);
        left.remove(0);
        assert_eq!(open_things(&browser, tab), left);
    }
    browser.take_effects();
    browser.send(Command::Dismiss);
    assert_eq!(browser.take_effects(), []);
}

#[test]
fn a_hidden_sidebar_leaves_with_the_name_that_was_not_changed() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    browser.send(SidebarCommand::Toggle);
    browser.send(SidebarCommand::StartRenaming(Renaming::Item(tab.into())));
    browser.send(Command::Dismiss);
    let layout = browser.state().layout(browser.window());
    assert_eq!(layout.sidebar, None);
}

#[test]
fn escape_first_ends_the_choice_of_an_element_to_hide() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    browser.send(TweakCommand::Edit(tab));
    browser.send(TweakCommand::StartPicking);
    browser.send(Command::Dismiss);
    let editor = browser.window().tweak_editor.as_ref().unwrap();
    assert!(!editor.picking);
}

#[test]
fn the_search_in_a_preview_closes_before_the_preview() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    let url = "https://link.example/".into();
    browser.send(PreviewCommand::Open { url });
    let floating = browser.window().preview.unwrap().tab;
    browser.send(FindCommand::Open);
    browser.send(Command::Dismiss);
    assert_eq!(open_things(&browser, floating), ["preview"]);
    browser.send(Command::Dismiss);
    assert_eq!(browser.window().preview, None);
}
