use super::*;
use proptest::prelude::*;
use serde_json::{Value, json};

fn site(title: &str, path: &str) -> ImportedNode {
    ImportedNode::Link {
        title: title.into(),
        url: format!("https://example.com/{path}"),
    }
}

fn folder(name: &str, children: Vec<ImportedNode>) -> ImportedNode {
    ImportedNode::Folder {
        name: name.into(),
        children,
    }
}

fn read(format: ImportFormat, content: &str) -> ImportedData {
    parse_import(format, content).unwrap()
}

fn chromium(roots: &Value) -> Vec<ImportedNode> {
    let file = json!({"checksum": "x", "roots": roots, "version": 1});
    read(ImportFormat::ChromiumBookmarks, &file.to_string()).bookmarks
}

fn html(body: &str) -> Vec<ImportedNode> {
    let file = format!("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<H1>Menu</H1>\n{body}");
    read(ImportFormat::BookmarksHtml, &file).bookmarks
}

fn sidebar(container: &Value) -> ImportedData {
    let file = json!({"sidebar": {"containers": [{"global": {}}, container]}, "version": 1});
    read(ImportFormat::SidebarJson, &file.to_string())
}

fn tab(id: &str, title: &Value) -> Value {
    json!({"id": id, "title": title, "childrenIds": [], "data": {"tab": {
        "savedURL": format!("https://example.com/{id}"), "savedTitle": "Saved", "timeLastActive": 7,
    }}})
}

mod chromium_bookmarks {
    use super::*;

    #[test]
    fn the_bar_comes_first_and_other_roots_become_folders() {
        let link = |name: &str, path: &str| json!({"type": "url", "name": name, "url": format!("https://example.com/{path}")});
        let nodes = chromium(&json!({
            "other": {"type": "folder", "name": "Other bookmarks", "children": [link("C", "c")]},
            "synced": {"type": "folder", "name": "Mobile bookmarks", "children": []},
            "bookmark_bar": {"type": "folder", "name": "Bookmarks bar", "children": [
                link("A", "a"),
                {"type": "folder", "name": "Work", "children": [link("B", "b")]},
            ]},
        }));
        let expected = [
            site("A", "a"),
            folder("Work", vec![site("B", "b")]),
            folder("Other bookmarks", vec![site("C", "c")]),
        ];
        assert_eq!(nodes, expected);
    }

    #[test]
    fn what_no_tab_could_open_is_skipped() {
        let nodes = chromium(&json!({"bookmark_bar": {"children": [
            {"type": "url", "name": "Script", "url": "javascript:void(0)"},
            {"type": "url", "name": "Settings", "url": "chrome://settings"},
            {"type": "url", "name": "Broken", "url": "nowhere"},
            {"type": "url", "name": 3},
            {"type": "separator"},
            null,
            {"type": "url", "name": " ", "url": "https://example.com/kept"},
        ]}}));
        assert_eq!(nodes, [site("https://example.com/kept", "kept")]);
    }

    #[test]
    fn folders_nested_beyond_reason_are_left_out() {
        let link = json!({"type": "url", "name": "Deep", "url": "https://example.com/"});
        let nested = (0..50).fold(
            link,
            |child, _| json!({"type": "folder", "name": "f", "children": [child]}),
        );
        let nodes = chromium(&json!({"bookmark_bar": {"children": [nested]}}));
        assert_eq!(depth(&nodes), node::MAX_DEPTH);
    }
}

fn depth(nodes: &[ImportedNode]) -> usize {
    let below = |node: &ImportedNode| match node {
        ImportedNode::Link { .. } => 0,
        ImportedNode::Folder { children, .. } => 1 + depth(children),
    };
    nodes.iter().map(below).max().unwrap_or(0)
}

mod bookmarks_html {
    use super::*;

    #[test]
    fn folders_and_links_keep_their_structure() {
        let nodes = html(
            r#"<DL><p>
            <DT><H3 ADD_DATE="1" PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3>
            <DL><p>
                <DT><A HREF="https://example.com/a" ICON="data:image/png;base64,xx">A &amp; B</A>
                <DD>A description
                <DT><H3 FOLDED>Work</H3>
                <DL><p>
                    <DT><A HREF="https://example.com/b">B</A>
                </DL><p>
                <HR>
            </DL><p>
            <DT><A HREF="https://example.com/c"></A>
        </DL><p>"#,
        );
        let expected = [
            site("A & B", "a"),
            folder("Work", vec![site("B", "b")]),
            site("https://example.com/c", "c"),
        ];
        assert_eq!(nodes, expected);
    }

    #[test]
    fn a_file_cut_short_gives_what_it_has() {
        let nodes = html(
            "<dl><dt><h3>Work</h3><dl><dt><a href=https://example.com/a>A<dt><a href='https://example.com/b'>B",
        );
        assert_eq!(
            nodes,
            [folder("Work", vec![site("A", "a"), site("B", "b")])]
        );
    }

    #[test]
    fn a_heading_without_a_list_names_nothing() {
        let nodes =
            html("<DL><DT><H3>Empty</H3></DL><DL><DT><A HREF='https://example.com/a'>A</A></DL>");
        assert_eq!(nodes, [site("A", "a")]);
    }

    #[test]
    fn lists_nested_beyond_reason_neither_fail_nor_lose_what_follows() {
        let deep = "<DT><H3>f</H3><DL>".repeat(10_000);
        let closing = "</DL>".repeat(10_000);
        let after = "<DT><A HREF='https://example.com/a'>A</A>";
        let nodes = html(&format!("<DL>{deep}{after}{closing}{after}</DL>"));
        assert_eq!(nodes.last(), Some(&site("A", "a")));
        assert_eq!(depth(&nodes), node::MAX_DEPTH);
    }
}

mod sidebar_json {
    use super::*;

    #[test]
    fn spaces_come_with_their_icon_and_pinned_items() {
        let data = sidebar(&json!({
            "spaces": ["s1", {
                "id": "s1", "title": "Home",
                "customInfo": {"iconType": {"emoji_v2": "🏠", "emoji": 127_968}},
                "containerIDs": ["pinned", "p1", "unpinned", "u1"],
            }, "s2", {"id": "s2", "containerIDs": ["unpinned", "u2", "pinned", "p2"]}],
            "items": [
                "p1", {"id": "p1", "childrenIds": ["f", "a"], "data": {"itemContainer": {}}},
                "a", tab("a", &json!("Mine")),
                "f", {"id": "f", "title": "Trip", "childrenIds": ["b", "gone"], "data": {"list": {}}},
                "b", tab("b", &Value::Null),
                "u1", {"id": "u1", "childrenIds": ["c"], "data": {"itemContainer": {}}},
                "c", tab("c", &json!("Temporary")),
                "p2", {"id": "p2", "childrenIds": [], "data": {"itemContainer": {}}},
            ],
        }));
        let home = ImportedSpace {
            name: "Home".into(),
            icon: Some("🏠".into()),
            pinned: vec![folder("Trip", vec![site("Saved", "b")]), site("Mine", "a")],
        };
        let unnamed = ImportedSpace {
            name: String::new(),
            icon: None,
            pinned: vec![],
        };
        assert_eq!(data.spaces, [home, unnamed]);
        assert_eq!(data.bookmarks, []);
    }

    #[test]
    fn shared_tiles_become_bookmarks() {
        let data = sidebar(&json!({
            "topAppsContainerIDs": [{"default": true}, "top"],
            "items": ["top", {"id": "top", "childrenIds": ["a"]}, "a", tab("a", &json!("Mail"))],
        }));
        assert_eq!(data.bookmarks, [site("Mail", "a")]);
    }

    #[test]
    fn a_list_known_only_by_its_items_is_rebuilt_in_order() {
        let child = |id: &str| {
            let mut item = tab(id, &json!(id));
            item["parentID"] = json!("p");
            item
        };
        let data = sidebar(&json!({
            "spaces": ["s", {"newContainerIDs": [{"pinned": {}}, "p", {"unpinned": {}}, "u"]}],
            "items": ["b", child("b"), "a", child("a")],
        }));
        assert_eq!(data.spaces[0].pinned, [site("b", "b"), site("a", "a")]);
    }

    #[test]
    fn the_tabs_of_a_split_are_kept_side_by_side() {
        let data = sidebar(&json!({
            "spaces": [{"title": "S", "containerIDs": ["pinned", "p"]}],
            "items": [
                {"id": "p", "childrenIds": ["split"]},
                {"id": "split", "childrenIds": ["a", "b"], "data": {"splitView": {}}},
                tab("a", &json!("A")), tab("b", &json!("B")),
            ],
        }));
        assert_eq!(data.spaces[0].pinned, [site("A", "a"), site("B", "b")]);
    }

    #[test]
    fn circular_references_come_to_an_end() {
        let list = |id: &str, child: &str| json!({"id": id, "title": id, "childrenIds": [child, child], "data": {"list": {}}});
        let data = sidebar(&json!({
            "spaces": [{"title": "S", "containerIDs": ["pinned", "x"]}],
            "items": [list("x", "y"), list("y", "x")],
        }));
        let expected = folder("y", vec![folder("x", vec![])]);
        assert_eq!(data.spaces[0].pinned, [expected]);
    }

    #[test]
    fn a_very_long_chain_of_folders_does_not_exhaust_the_stack() {
        let items: Vec<_> = (0..20_000)
            .map(|index| {
                json!({"id": index.to_string(), "childrenIds": [(index + 1).to_string()], "data": {"list": {}}})
            })
            .collect();
        let data = sidebar(&json!({
            "spaces": [{"containerIDs": ["pinned", "0"]}], "items": items,
        }));
        assert_eq!(depth(&data.spaces[0].pinned), node::MAX_DEPTH + 1);
    }
}

#[test]
fn a_file_of_another_kind_is_refused() {
    for content in [
        "",
        "hello",
        "[]",
        "{}",
        "{\"sidebar\": 3}",
        "<html><p>Hi</p></html>",
    ] {
        for format in [
            ImportFormat::ChromiumBookmarks,
            ImportFormat::BookmarksHtml,
            ImportFormat::SidebarJson,
        ] {
            let result = parse_import(format, content);
            assert_eq!(result, Err(ImportError::NotRecognised), "{content}");
        }
        assert_eq!(parse_any_import(content), Err(ImportError::NotRecognised));
    }
}

#[test]
fn the_kind_of_a_file_is_recognised_from_its_content() {
    for (content, format) in [
        ("\u{feff}{\"roots\": {}}", ImportFormat::ChromiumBookmarks),
        ("<DL></DL>", ImportFormat::BookmarksHtml),
        (
            "{\"sidebar\": {\"containers\": []}}",
            ImportFormat::SidebarJson,
        ),
    ] {
        let recognised = parse_any_import(content).map(|(format, _)| format);
        assert_eq!(recognised, Ok(format), "{content}");
    }
}

#[test]
fn an_exported_space_is_a_folder_before_the_bookmarks() {
    let data = ImportedData {
        spaces: vec![ImportedSpace {
            name: "Home".into(),
            icon: Some("🏠".into()),
            pinned: vec![site("<b>\"A\"</b> & co", "a?b=1&c=2")],
        }],
        bookmarks: vec![site("B", "b"), folder("Empty", vec![])],
        history: vec![],
    };
    let html = export_bookmarks_html(&data);
    assert!(html.starts_with("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
    let expected = [
        folder("Home", vec![site("<b>\"A\"</b> & co", "a?b=1&c=2")]),
        site("B", "b"),
        folder("Empty", vec![]),
    ];
    assert_eq!(read(ImportFormat::BookmarksHtml, &html).bookmarks, expected);
}

fn any_node() -> impl Strategy<Value = ImportedNode> {
    let title = "[^\\p{C}\\p{Z}]{1,12}( [^\\p{C}\\p{Z}]{1,8})?";
    let link = (title, "[a-z0-9/?&=]{0,12}").prop_map(|(title, path)| site(&title, &path));
    link.prop_recursive(5, 40, 6, move |inner| {
        (title, proptest::collection::vec(inner, 0..6))
            .prop_map(|(name, children)| folder(&name, children))
    })
}

/// JSON whose keys and values are the ones the readers look for.
fn any_json() -> impl Strategy<Value = Value> {
    let words = vec![
        "a",
        "b",
        "pinned",
        "url",
        "folder",
        "https://example.com/",
        "",
        "id",
        "🏠",
    ];
    let keys = vec![
        "roots",
        "bookmark_bar",
        "children",
        "type",
        "name",
        "url",
        "sidebar",
        "containers",
        "spaces",
        "items",
        "id",
        "childrenIds",
        "parentID",
        "data",
        "tab",
        "list",
        "savedURL",
        "containerIDs",
        "topAppsContainerIDs",
        "title",
        "customInfo",
        "iconType",
        "emoji_v2",
    ];
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<i32>().prop_map(Value::from),
        proptest::sample::select(words).prop_map(Value::from),
    ];
    leaf.prop_recursive(8, 80, 8, move |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 0..8).prop_map(Value::from),
            proptest::collection::vec((proptest::sample::select(keys.clone()), inner), 0..8)
                .prop_map(|fields| fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()),
        ]
    })
}

proptest! {
    #[test]
    fn bookmarks_survive_being_exported(bookmarks in proptest::collection::vec(any_node(), 0..6)) {
        let data = ImportedData { bookmarks, ..ImportedData::default() };
        let html = export_bookmarks_html(&data);
        prop_assert_eq!(read(ImportFormat::BookmarksHtml, &html), data);
    }

    #[test]
    fn arbitrary_json_never_panics(json in any_json()) {
        for file in [
            json!({"roots": json.clone()}),
            json!({"sidebar": {"containers": json.clone()}}),
            json!({"sidebar": {"containers": [json.clone()]}}),
            json!({"sidebar": {"containers": [{"spaces": json.clone(), "items": json.clone()}]}}),
            json,
        ] {
            let _ = parse_any_import(&file.to_string());
        }
    }

    #[test]
    fn a_soup_of_tags_never_panics(
        html in "(<DL>|</DL>|<H3>|</H3>|<A HREF=\"https://a.b/\">|</A>|<DT>|<p>|a|&amp;|<|é){0,60}"
    ) {
        let _ = parse_any_import(&html);
    }
}
