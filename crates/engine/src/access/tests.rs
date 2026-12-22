use super::*;
use accesskit::{Action, Point, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate};
use accesskit_consumer::{FilterResult, NodeRef as Read, Tree, TreeChangeHandler};
use proptest::prelude::*;
use serde_json::{Value, json};

const WINDOW: NodeId = NodeId(1);

/// Someone who reads the page, in a window that holds nothing else.
struct Reader {
    access: Access,
    tree: Tree,
    numbers: u32,
    scale: f64,
}

struct Indifferent;

impl TreeChangeHandler for Indifferent {
    fn node_added(&mut self, _node: &Read<'_>) {}
    fn node_updated(&mut self, _old: &Read<'_>, _new: &Read<'_>) {}
    fn focus_moved(&mut self, _old: Option<&Read<'_>>, _new: Option<&Read<'_>>) {}
    fn node_removed(&mut self, _node: &Read<'_>) {}
}

fn window(page: Option<&PageDescription>) -> TreeUpdate {
    let mut node = Node::new(Role::Window);
    node.set_children(page.map(|page| page.root).into_iter().collect::<Vec<_>>());
    let nodes = page.map(|page| page.nodes.clone()).unwrap_or_default();
    TreeUpdate {
        nodes: std::iter::once((WINDOW, node)).chain(nodes).collect(),
        tree: Some(TreeInfo::new(WINDOW)),
        tree_id: TreeId::ROOT,
        focus: page.map_or(WINDOW, |page| page.focus),
    }
}

impl Reader {
    fn new() -> Self {
        Self {
            access: Access::default(),
            tree: Tree::new(window(None), true),
            numbers: 0,
            scale: 1.0,
        }
    }

    fn of(report: &Value) -> Self {
        let mut reader = Self::new();
        reader.hear(report);
        reader
    }

    fn hear(&mut self, report: &Value) {
        let numbers = &mut self.numbers;
        self.access.hear(report.to_string().as_bytes(), || {
            *numbers += 1;
            *numbers
        });
        if let Some(page) = self.access.tell(Telling::Changes, self.scale) {
            let update = window(Some(&page));
            self.tree
                .update_and_process_changes(update, &mut Indifferent);
        }
    }

    fn find(&self, name: &str) -> Option<Read<'_>> {
        fn within<'a>(node: Read<'a>, name: &str) -> Option<Read<'a>> {
            if node.label().or_else(|| node.value()).as_deref() == Some(name) {
                return Some(node);
            }
            let mut children = node.filtered_children(|_| FilterResult::Include);
            children.find_map(|child| within(child, name))
        }
        within(self.tree.state().root(), name)
    }

    fn area(&self, name: &str) -> Rect {
        self.find(name)
            .and_then(|node| node.bounding_box())
            .unwrap()
    }
}

fn node(id: i64, role: &str, name: &str, children: &[i64]) -> Value {
    json!({
        "id": id,
        "role": role,
        "state": [],
        "location": { "x": 0, "y": 0, "width": 100, "height": 20 },
        "child_ids": children,
        "attributes": { "name": name },
    })
}

fn placed(mut node: Value, container: i64, [x, y, width, height]: [i64; 4]) -> Value {
    node["offset_container_id"] = json!(container);
    node["location"] = json!({ "x": x, "y": y, "width": width, "height": height });
    node
}

fn with(mut node: Value, name: &str, value: Value) -> Value {
    node["attributes"][name] = value;
    node
}

/// The first description of a document.
fn document(name: &str, around: &str, focus: i64, nodes: &[Value]) -> Value {
    json!({
        "ax_tree_id": name,
        "updates": [{
            "has_tree_data": true,
            "tree_data": {
                "focus_id": focus,
                "focused_tree_id": "page",
                "parent_tree_id": around,
            },
            "root_id": nodes[0]["id"],
            "nodes": nodes,
        }],
    })
}

fn change(name: &str, nodes: &[Value]) -> Value {
    json!({ "ax_tree_id": name, "updates": [{ "nodes": nodes }] })
}

#[test]
fn a_page_is_read_with_its_roles_and_its_words() {
    let reader = Reader::of(&document(
        "page",
        "",
        3,
        &[
            node(1, "rootWebArea", "Shop", &[2, 3]),
            node(2, "heading", "Boats", &[]),
            with(
                node(3, "checkBox", "Red", &[]),
                "checkedState",
                json!("true"),
            ),
        ],
    ));
    assert_eq!(reader.find("Boats").unwrap().role(), Role::Heading);
    assert_eq!(reader.find("Red").unwrap().toggled(), Some(Toggled::True));
    let focus = reader.tree.state().focus().unwrap();
    assert_eq!(focus.label().as_deref(), Some("Red"));
}

#[test]
fn only_what_changed_is_told_again() {
    let mut access = Access::default();
    let first = document(
        "page",
        "",
        1,
        &[
            node(1, "rootWebArea", "Shop", &[2, 3]),
            node(2, "heading", "Boats", &[]),
            node(3, "button", "Buy", &[]),
        ],
    );
    access.hear(first.to_string().as_bytes(), || 1);
    assert_eq!(access.tell(Telling::Changes, 1.0).unwrap().nodes.len(), 3);
    assert_eq!(access.tell(Telling::Changes, 1.0), None);
    let second = change("page", &[node(3, "button", "Sold", &[])]);
    access.hear(second.to_string().as_bytes(), || 2);
    let told = access.tell(Telling::Changes, 1.0).unwrap();
    assert_eq!(told.nodes.len(), 1);
    assert_eq!(told.nodes[0].1.label(), Some("Sold"));
    assert_eq!(
        access.tell(Telling::Everything, 1.0).unwrap().nodes.len(),
        3
    );
}

#[test]
fn a_sharper_screen_moves_nothing() {
    let button = placed(node(2, "button", "Buy", &[]), 1, [20, 40, 100, 60]);
    let first = document(
        "page",
        "",
        1,
        &[node(1, "rootWebArea", "Shop", &[2]), button.clone()],
    );
    let mut reader = Reader::of(&first);
    // Chromium counts in pixels of the screen, and says the root again.
    let again = document(
        "page",
        "",
        1,
        &[
            node(1, "rootWebArea", "Shop", &[2]),
            placed(button, 1, [40, 80, 200, 120]),
        ],
    );
    reader.scale = 2.0;
    reader.hear(&again);
    assert_eq!(reader.area("Buy"), Rect::new(20.0, 40.0, 120.0, 100.0));
}

#[test]
fn the_document_of_a_frame_is_read_inside_the_frame() {
    let frame = placed(node(2, "iframe", "Map", &[]), 1, [50, 60, 300, 200]);
    let frame = with(frame, "childTreeId", json!("inner"));
    let outer = document(
        "page",
        "",
        1,
        &[node(1, "rootWebArea", "Shop", &[2]), frame],
    );
    let inside = placed(node(8, "button", "Zoom", &[]), 7, [5, 6, 40, 20]);
    let inner = document(
        "inner",
        "page",
        0,
        &[node(7, "rootWebArea", "Map of the port", &[8]), inside],
    );
    // Chromium says them in any order.
    for order in [[&outer, &inner], [&inner, &outer]] {
        let mut reader = Reader::new();
        for report in order {
            reader.hear(report);
        }
        assert_eq!(reader.area("Zoom").origin(), Point::new(55.0, 66.0));
    }
}

#[test]
fn what_scrolls_moves_what_it_holds() {
    let list = placed(node(2, "list", "Boats", &[3]), 1, [10, 100, 200, 100]);
    let item = placed(node(3, "listItem", "Red boat", &[]), 2, [0, 300, 200, 20]);
    let mut reader = Reader::of(&document(
        "page",
        "",
        1,
        &[node(1, "rootWebArea", "Shop", &[2]), list.clone(), item],
    ));
    assert_eq!(reader.area("Red boat").origin(), Point::new(10.0, 400.0));
    let scrolled = with(with(list, "scrollY", json!(250)), "scrollX", json!(0));
    reader.hear(&change("page", &[scrolled]));
    assert_eq!(reader.area("Red boat").origin(), Point::new(10.0, 150.0));
    assert_eq!(reader.area("Boats").origin(), Point::new(10.0, 100.0));
}

#[test]
fn what_is_placed_elsewhere_than_under_its_parent_is_where_it_shows() {
    // A menu that floats over the page, written inside a box that scrolls.
    let place = |x, y| json!({ "x": x, "y": y, "width": 200, "height": 100 });
    let mut list = with(node(2, "list", "Boats", &[3, 4]), "scrollY", json!(250));
    list["location"] = place(10, 100);
    let item = placed(node(3, "listItem", "Red boat", &[]), 2, [0, 300, 200, 20]);
    let floating = placed(node(4, "menu", "Sort", &[]), 1, [30, 40, 80, 90]);
    let reader = Reader::of(&document(
        "page",
        "",
        1,
        &[node(1, "rootWebArea", "Shop", &[2]), list, item, floating],
    ));
    let area = reader.area("Sort");
    assert_eq!((area.x0, area.y0), (30.0, 40.0));
}

#[test]
fn a_new_page_replaces_the_one_before() {
    let mut reader = Reader::of(&document(
        "page",
        "",
        1,
        &[node(1, "rootWebArea", "Shop", &[])],
    ));
    reader.hear(&document(
        "next",
        "",
        1,
        &[node(1, "rootWebArea", "Thanks", &[])],
    ));
    assert!(reader.find("Thanks").is_some() && reader.find("Shop").is_none());
}

#[test]
fn what_cannot_be_seen_only_holds_the_rest() {
    let mut wrapper = node(2, "paragraph", "ignored words", &[3]);
    wrapper["state"] = json!(["ignored"]);
    let button = with(
        node(3, "button", "Buy", &[]),
        "defaultActionVerb",
        json!("press"),
    );
    let reader = Reader::of(&document(
        "page",
        "",
        1,
        &[node(1, "rootWebArea", "Shop", &[2]), wrapper, button],
    ));
    assert!(reader.find("ignored words").is_none());
    let button = reader.find("Buy").unwrap();
    assert!(button.data().supports_action(Action::Click));
}

/// Anything Chromium could say, and much that it would not.
fn update() -> impl Strategy<Value = Value> {
    let id = 1..9_i64;
    let nodes = prop::collection::vec(
        (
            id.clone(),
            prop::collection::vec(1..9_i64, 0..4),
            prop::option::of(1..9_i64),
            prop::option::of(prop::sample::select(vec!["page", "inner", "other"])),
        ),
        0..6,
    );
    let name = prop::sample::select(vec!["page", "inner", "other"]);
    (
        name,
        nodes,
        0..9_i64,
        0..9_i64,
        prop::option::of((prop::sample::select(vec!["", "page", "inner"]), 0..9_i64)),
    )
        .prop_map(|(name, nodes, root, clear, data)| {
            let nodes = nodes.into_iter().map(|(id, children, container, frame)| {
                let mut node = node(id, "group", "x", &children);
                if let Some(container) = container {
                    node["offset_container_id"] = json!(container);
                }
                if let Some(frame) = frame {
                    node["attributes"]["childTreeId"] = json!(frame);
                }
                node
            });
            let mut update = json!({
                "nodes": nodes.collect::<Vec<_>>(),
                "root_id": root,
                "node_id_to_clear": clear,
            });
            if let Some((around, focus)) = data {
                update["tree_data"] =
                    json!({ "parent_tree_id": around, "focus_id": focus, "focused_tree_id": name });
            }
            json!({ "ax_tree_id": name, "updates": [update] })
        })
}

/// The names of a node and of everything it holds.
fn outline(node: Read<'_>) -> Value {
    let children = node.children().map(outline).collect::<Vec<_>>();
    json!([node.locate().0.0, children])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    /// Those who read stop the program when a node is missing, or has two parents.
    #[test]
    fn whatever_chromium_says_can_be_read(reports in prop::collection::vec(update(), 1..12)) {
        let mut reader = Reader::new();
        for report in &reports {
            reader.hear(report);
        }
    }

    /// Whoever followed the changes knows as much as whoever comes last.
    #[test]
    fn changes_add_up_to_the_whole(reports in prop::collection::vec(update(), 1..12)) {
        let mut reader = Reader::new();
        for report in &reports {
            reader.hear(report);
        }
        let Some(whole) = reader.access.tell(Telling::Everything, 1.0) else {
            return Ok(());
        };
        let late = Tree::new(window(Some(&whole)), true);
        prop_assert_eq!(outline(reader.tree.state().root()), outline(late.state().root()));
    }
}
