//! What screen readers are told.

use crate::support::Bench;
use solstice_application::ports::engine::EngineEvent;

fn name_of_the_window(bench: &Bench) -> Option<String> {
    let shell = &bench.browser.shell;
    let description = shell.accessibility_tree(bench.window_id()).unwrap();
    let root = description.tree.unwrap().root;
    let mut nodes = description.nodes.into_iter();
    let (_, window) = nodes.find(|(id, _)| *id == root).unwrap();
    window.label().map(str::to_owned)
}

#[test]
fn a_window_is_announced_with_the_title_of_its_page() {
    let mut bench = Bench::new();
    let tab = bench.open("https://example.com/");
    for title in ["Harbor", "Orchard"] {
        bench.report(EngineEvent::TitleChanged {
            tab,
            title: title.into(),
        });
        bench.settle();
        let name = name_of_the_window(&bench).unwrap_or_default();
        assert!(name.contains(title), "{name}");
    }
}
