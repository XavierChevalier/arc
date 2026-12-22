//! Files that come from pages.

use crate::act::launch;
use crate::elements::button;
use crate::page::paper;
use solstice_testkit::web_server::{Response, Site};
use solstice_ui::input::Modifiers;
use std::fs;
use std::path::Path;

pub(crate) fn a_file_offered_by_a_page_arrives_in_the_downloads(directory: &Path) {
    let link = "<a class=all href=/list>take it</a>";
    let site = Site::new()
        .page("/", paper("Shop", [120, 120, 200], link))
        .fixed(
            "/list",
            Response::text("bread, cheese").download("list.txt"),
        );
    let mut session = launch(directory, site);
    session.visit("/", "Shop");
    session.click_page(100.0, 100.0);
    let file = session.root.join("home/Downloads/list.txt");
    let content = session.wait("the file", |_| fs::read_to_string(&file).ok());
    assert_eq!(content, "bread, cheese");
    session.press(Modifiers::CONTROL, 'j');
    session.find(button("Open list.txt"));
    session.quit();
}
