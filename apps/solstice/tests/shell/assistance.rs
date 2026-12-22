//! What screen readers are told, and what they do.

use crate::support::Bench;
use accesskit_consumer::{FilterResult, NodeRef, Tree, TreeChangeHandler};
use solstice_app::WindowInput;
use solstice_application::Command;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::ports::engine::EngineEvent;
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::omnibox::CommandBarMode;
use solstice_engine::{PageDescription, Telling};
use solstice_platform::AccessibilityRequest;
use solstice_ui::accesskit::{self, Action, ActionRequest, NodeId, Rect, Role, TreeId};

const PAGE: &str = "https://example.com/";

/// A screen reader, which knows what it was told and nothing else.
struct Reader {
    tree: Tree,
}

struct Indifferent;

impl TreeChangeHandler for Indifferent {
    fn node_added(&mut self, _node: &NodeRef<'_>) {}
    fn node_updated(&mut self, _old: &NodeRef<'_>, _new: &NodeRef<'_>) {}
    fn focus_moved(&mut self, _old: Option<&NodeRef<'_>>, _new: Option<&NodeRef<'_>>) {}
    fn node_removed(&mut self, _node: &NodeRef<'_>) {}
}

impl Reader {
    /// Starts to listen to the window.
    fn listen(bench: &mut Bench) -> Self {
        ask(bench, AccessibilityRequest::Tree);
        let mut said = take_said(bench).into_iter();
        let mut reader = Self {
            tree: Tree::new(said.next().expect("an answer"), true),
        };
        for update in said {
            reader
                .tree
                .update_and_process_changes(update, &mut Indifferent);
        }
        reader
    }

    fn hear(&mut self, bench: &mut Bench) {
        for update in take_said(bench) {
            self.tree
                .update_and_process_changes(update, &mut Indifferent);
        }
    }

    /// Everything there is to read, in order.
    fn words(&self) -> Vec<String> {
        fn read(node: NodeRef<'_>, words: &mut Vec<String>) {
            words.extend(node.label().or_else(|| node.value()));
            for child in node.filtered_children(|_| FilterResult::Include) {
                read(child, words);
            }
        }
        let mut words = Vec::new();
        read(self.tree.state().root(), &mut words);
        words
    }

    fn reads(&self, text: &str) -> bool {
        self.words().iter().any(|word| word == text)
    }

    fn focus(&self) -> Option<String> {
        self.tree.state().focus()?.label()
    }
}

fn ask(bench: &mut Bench, request: AccessibilityRequest) {
    let window = bench.window_id();
    let browser = &mut bench.browser;
    let input = WindowInput::Accessibility(request);
    browser.shell.input(&mut browser.host, window, input);
    bench.settle();
}

fn command(bench: &mut Bench, command: impl Into<Command>) {
    let window = bench.window_id();
    let browser = &mut bench.browser;
    browser
        .shell
        .command(&mut browser.host, window, command.into());
    bench.settle();
}

fn take_said(bench: &mut Bench) -> Vec<accesskit::TreeUpdate> {
    let window = bench.window_id();
    let window = bench.browser.host.windows.get_mut(&window);
    std::mem::take(&mut window.expect("it is open").said)
}

/// A page with one button.
fn page(tab: TabId, root: u64, button: &str) -> PageDescription {
    let id = |number| NodeId(tab.0 * 100 + number);
    let mut document = accesskit::Node::new(Role::RootWebArea);
    document.set_children(vec![id(root + 1)]);
    document.set_bounds(Rect::new(0.0, 0.0, 800.0, 600.0));
    let mut only = accesskit::Node::new(Role::Button);
    only.set_label(button);
    only.set_bounds(Rect::new(10.0, 20.0, 110.0, 60.0));
    PageDescription {
        root: id(root),
        nodes: vec![(id(root), document), (id(root + 1), only)],
        focus: id(root + 1),
    }
}

fn describe(bench: &Bench, tab: TabId, description: PageDescription) {
    bench
        .engine
        .borrow_mut()
        .descriptions
        .insert(tab, description);
}

fn action(action: Action, node: u64) -> AccessibilityRequest {
    AccessibilityRequest::Action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: NodeId(node),
        data: None,
    })
}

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
    let tab = bench.open(PAGE);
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

#[test]
fn pages_only_describe_themselves_while_someone_listens() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    assert!(!bench.script().describes);
    assert!(take_said(&mut bench).is_empty());
    ask(&mut bench, AccessibilityRequest::Tree);
    assert!(bench.script().describes);
    ask(&mut bench, AccessibilityRequest::Stop);
    assert!(!bench.script().describes);
}

#[test]
fn a_page_is_read_where_it_is_in_the_window() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    describe(&bench, tab, page(tab, 1, "Buy a boat"));
    let reader = Reader::listen(&mut bench);
    assert!(reader.reads("Buy a boat"));
    assert_eq!(reader.focus().as_deref(), Some("Buy a boat"));
    let place = bench.place_of(tab);
    let button = reader.tree.state().focus().unwrap();
    let area = button.bounding_box().unwrap();
    assert!(
        (area.x0 - f64::from(place.x) - 10.0).abs() < 0.01,
        "{area:?}"
    );
    assert!(
        (area.y0 - f64::from(place.y) - 20.0).abs() < 0.01,
        "{area:?}"
    );
}

#[test]
fn a_change_in_a_page_is_told_without_anything_drawn() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    describe(&bench, tab, page(tab, 1, "Buy a boat"));
    let mut reader = Reader::listen(&mut bench);
    let paints = bench.frame().paints;
    let mut change = page(tab, 1, "Sold");
    change.nodes.remove(0);
    describe(&bench, tab, change);
    bench.settle();
    reader.hear(&mut bench);
    assert!(reader.reads("Sold") && !reader.reads("Buy a boat"));
    assert_eq!(bench.frame().paints, paints);
}

#[test]
fn another_document_replaces_the_one_before() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    describe(&bench, tab, page(tab, 1, "Buy a boat"));
    let mut reader = Reader::listen(&mut bench);
    describe(&bench, tab, page(tab, 11, "Thank you"));
    bench.settle();
    reader.hear(&mut bench);
    assert!(reader.reads("Thank you") && !reader.reads("Buy a boat"));
}

#[test]
fn a_page_that_comes_back_is_told_whole_again() {
    let mut bench = Bench::new();
    let first = bench.open(PAGE);
    describe(&bench, first, page(first, 1, "Buy a boat"));
    let mut reader = Reader::listen(&mut bench);
    let second = bench.open("https://example.org/");
    reader.hear(&mut bench);
    assert!(!reader.reads("Buy a boat"));
    bench.engine.borrow_mut().tellings.clear();
    describe(&bench, first, page(first, 1, "Buy a boat"));
    command(&mut bench, TabCommand::Close(ItemId::Tab(second)));
    reader.hear(&mut bench);
    assert!(reader.reads("Buy a boat"));
    let tellings = bench.script().tellings.clone();
    let of_first = tellings.iter().find(|(tab, _)| *tab == first);
    assert_eq!(of_first, Some(&(first, Telling::Everything)));
}

#[test]
fn a_screen_reader_is_told_when_the_page_takes_the_keyboard() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    describe(&bench, tab, page(tab, 1, "Buy a boat"));
    let mut reader = Reader::listen(&mut bench);
    command(&mut bench, CommandBarCommand::Open(CommandBarMode::NewTab));
    reader.hear(&mut bench);
    assert_ne!(reader.focus().as_deref(), Some("Buy a boat"));
    command(&mut bench, CommandBarCommand::Close);
    reader.hear(&mut bench);
    assert_eq!(reader.focus().as_deref(), Some("Buy a boat"));
}

#[test]
fn what_is_done_to_a_page_goes_to_the_page() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    describe(&bench, tab, page(tab, 1, "Buy a boat"));
    Reader::listen(&mut bench);
    let button = tab.0 * 100 + 2;
    ask(&mut bench, action(Action::Click, button));
    let acts = bench.script().acts.clone();
    let expected = matches!(&acts[..], [(on, request)]
        if *on == tab && request.action == Action::Click && request.target_node.0 == button);
    assert!(expected, "{acts:?}");
}
