use solstice_ui::accesskit::{
    Action, ActionData, ActionRequest, Node, NodeId, TextPosition, TextSelection, TreeId,
    TreeUpdate,
};
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button};
use solstice_ui::{Fonts, Ui};
use std::collections::{HashMap, HashSet};

fn sidebar(open: &bool) -> Element<&'static str> {
    let folder = row()
        .role(Role::TreeItem)
        .key("folder")
        .expanded(*open)
        .level(1)
        .height(30.0)
        .on_click("toggle")
        .on_secondary_click(|_| "menu")
        .child(icon("folder"))
        .child(text("Reading"))
        .child(
            row()
                .label("More")
                .tooltip("More actions")
                .on_click("more")
                .square(20.0),
        );
    column()
        .role(Role::Tree)
        .label("Tabs")
        .child(folder)
        .child(text("Today").heading(2))
        .child(row().child(text("Mute").key("mute").checked(true).role(Role::Switch)))
        .child(text("ornament").decorative())
}

fn nodes(update: &TreeUpdate) -> HashMap<NodeId, &Node> {
    update.nodes.iter().map(|(id, node)| (*id, node)).collect()
}

fn named<'n>(update: &'n TreeUpdate, name: &str) -> Option<(NodeId, &'n Node)> {
    let found = update
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(name));
    found.map(|(id, node)| (*id, node))
}

fn request(target: NodeId, action: Action) -> ActionRequest {
    ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: target,
        data: None,
    }
}

#[test]
fn a_tooltip_that_repeats_the_name_is_not_read_twice() {
    let screen: Harness<(), ()> = Harness::of(|| {
        let one = row().role(Role::Button).label("Copy").tooltip("Copy");
        let other = row()
            .role(Role::Button)
            .label("Paste")
            .tooltip("Paste here");
        row().children([one, other])
    });
    assert_eq!(screen.find("Copy").description, None);
    assert_eq!(
        screen.find("Paste").description.as_deref(),
        Some("Paste here")
    );
}

#[test]
fn the_screen_can_be_read_in_words() {
    let screen = Harness::new(true, sidebar);
    let expected = "\
Tree \"Tabs\"
  TreeItem \"Reading\" open
    Button \"More\"
  Heading \"Today\"
  Switch \"Mute\" on
";
    assert_eq!(screen.dump(), expected);
}

#[test]
fn the_tree_is_complete_and_connected() {
    let mut screen = Harness::new(true, sidebar);
    let update = screen.ui().accessibility_tree();
    let nodes = nodes(&update);
    let root = update.tree.as_ref().unwrap().root;
    let mut reached = HashSet::new();
    let mut pending = vec![root];
    while let Some(id) = pending.pop() {
        assert!(reached.insert(id), "{id:?} has two parents");
        pending.extend(nodes[&id].children());
    }
    assert_eq!(reached.len(), update.nodes.len());
    assert_eq!(update.focus, root);
}

#[test]
fn elements_tell_their_state_and_what_they_can_do() {
    let mut screen = Harness::new(false, sidebar);
    let update = screen.ui().accessibility_tree();
    let (_, folder) = named(&update, "Reading").unwrap();
    assert_eq!(folder.is_expanded(), Some(false));
    assert_eq!(folder.level(), Some(1));
    assert!(folder.supports_action(Action::Click));
    assert!(folder.supports_action(Action::ShowContextMenu));
    assert!((folder.bounds().unwrap().height() - 30.0).abs() < 0.01);
    let (_, more) = named(&update, "More").unwrap();
    assert_eq!(more.description(), Some("More actions"));
}

#[test]
fn assistive_technologies_can_act() {
    let mut screen = Harness::new(false, sidebar);
    let update = screen.ui().accessibility_tree();
    let (folder, _) = named(&update, "Reading").unwrap();
    let act = |screen: &mut Harness<bool, &'static str>, action| {
        let response = screen.ui().accessibility_action(&request(folder, action));
        response.messages
    };
    assert_eq!(act(&mut screen, Action::Click), ["toggle"]);
    assert_eq!(act(&mut screen, Action::ShowContextMenu), ["menu"]);
    assert_eq!(act(&mut screen, Action::Focus), [] as [&str; 0]);
    assert_eq!(screen.ui().accessibility_tree().focus, folder);
}

#[test]
fn an_action_on_something_gone_is_ignored() {
    let mut screen = Harness::new(false, sidebar);
    let response = screen
        .ui()
        .accessibility_action(&request(NodeId(12345), Action::Click));
    assert!(response.messages.is_empty());
}

#[test]
fn an_icon_button_without_a_label_is_named_by_its_tooltip() {
    let screen = Harness::of(|| column().child(icon("reload").tooltip("Reload").on_click(())));
    assert!(screen.exists(button("Reload")));
}

fn note(text: &str) -> Harness<String, String> {
    let view = |text: &String| {
        let field = text_field(text.clone())
            .multiline()
            .placeholder("Notes")
            .on_change(|text| text);
        column()
            .align(Align::Start)
            .child(field.element().label("Note").width(200.0))
    };
    Harness::new(text.to_owned(), view).on_message(|state, text| *state = text)
}

fn words(text: &str) -> ActionData {
    ActionData::Value(text.into())
}

/// Reads the text as a screen reader does.
#[test]
fn a_screen_reader_can_follow_the_text_of_a_field() {
    let mut screen = note("Hi e\u{301}te\u{301}\nsecond");
    screen.click("Note");
    screen.press_key((Modifiers::CONTROL, Key::Home));
    for _ in 0..4 {
        screen.press_key((Modifiers::SHIFT, Key::ArrowRight));
    }
    let tree = accesskit_consumer::Tree::new(screen.ui().accessibility_tree(), true);
    let field = tree.state().focus().unwrap();
    let selection = field.text_selection().unwrap();
    assert_eq!(
        selection.text(),
        "Hi e\u{301}",
        "an accent is no letter of its own"
    );

    screen.press_key((Modifiers::CONTROL, Key::Home));
    screen.press_key((Modifiers::SHIFT, Key::ArrowDown));
    let tree = accesskit_consumer::Tree::new(screen.ui().accessibility_tree(), true);
    let state = tree.state();
    let field = state.focus().unwrap();
    assert_eq!(field.label().as_deref(), Some("Note"));
    assert!(field.supports_text_ranges());
    assert_eq!(
        field.document_range().text(),
        "Hi e\u{301}te\u{301}\nsecond"
    );
    let selection = field.text_selection().unwrap();
    assert_eq!(selection.text(), "Hi e\u{301}te\u{301}\n");
    let boxes = selection.bounding_boxes();
    let width = boxes[0].width();
    assert!(width > 20.0 && width < 60.0, "{boxes:?}");
}

#[test]
fn a_screen_reader_can_write_and_select() {
    let mut screen = note("one two");
    let update = screen.ui().accessibility_tree();
    let (_, node) = named(&update, "Note").unwrap();
    let run = node.children()[0];
    let position = |character_index| TextPosition {
        node: run,
        character_index,
    };
    let selection = TextSelection {
        anchor: position(4),
        focus: position(7),
    };
    let selection = ActionData::SetTextSelection(selection);
    screen.assist("Note", Action::SetTextSelection, Some(selection));
    screen.assist("Note", Action::ReplaceSelectedText, Some(words("three")));
    assert_eq!(screen.state(), "one three");
    screen.assist("Note", Action::SetValue, Some(words("new")));
    assert_eq!(screen.state(), "new");
}

#[test]
fn an_empty_field_tells_its_hint() {
    let mut screen = note("");
    let update = screen.ui().accessibility_tree();
    let (_, node) = named(&update, "Note").unwrap();
    assert_eq!(
        (node.placeholder(), node.value()),
        (Some("Notes"), Some(""))
    );
    let tree = accesskit_consumer::Tree::new(update, true);
    assert!(tree.state().root().is_focused());
}

#[test]
fn a_menu_opens_and_closes_on_demand() {
    let mut screen = Harness::<(), &str>::of(|| {
        let menu = || {
            column()
                .role(Role::Menu)
                .child(row().role(Role::MenuItem).child("Pin"))
        };
        let file = row()
            .label("File")
            .size(50.0, 20.0)
            .popup(menu)
            .context_menu(menu);
        column().child(file)
    });
    let update = screen.ui().accessibility_tree();
    assert_eq!(named(&update, "File").unwrap().1.is_expanded(), Some(false));
    screen.assist("File", Action::Collapse, None);
    assert!(!screen.exists("Pin"));
    screen.assist("File", Action::Expand, None);
    let update = screen.ui().accessibility_tree();
    assert_eq!(named(&update, "File").unwrap().1.is_expanded(), Some(true));
    screen.assist("File", Action::Collapse, None);
    assert!(!screen.exists("Pin"));
    screen.assist("File", Action::ShowContextMenu, None);
    assert!(screen.exists("Pin"));
}

#[test]
fn a_slider_tells_its_limits_and_can_be_set() {
    let view = |value: &f32| {
        let value = Adjustable::new(*value, 0.0..=10.0).step(1.0);
        column().child(
            row()
                .label("Volume")
                .size(50.0, 20.0)
                .adjustable(value, |value| value),
        )
    };
    let mut screen = Harness::new(4.0, view);
    let update = screen.ui().accessibility_tree();
    let (_, node) = named(&update, "Volume").unwrap();
    assert_eq!(node.numeric_value(), Some(4.0));
    assert_eq!(node.max_numeric_value(), Some(10.0));
    screen.assist("Volume", Action::Increment, None);
    screen.assist("Volume", Action::Decrement, None);
    screen.assist(
        "Volume",
        Action::SetValue,
        Some(ActionData::NumericValue(8.2)),
    );
    assert_eq!(screen.messages(), [5.0, 3.0, 8.0]);
}

#[test]
fn a_long_list_tells_where_it_is_and_scrolls_by_pages() {
    let mut screen = Harness::<(), ()>::of(|| {
        let rows = (0..100).map(|id| {
            row()
                .key(id)
                .label(format!("{id}"))
                .height(20.0)
                .shrink(0.0)
        });
        column().child(
            column()
                .label("List")
                .height(100.0)
                .scroll_y()
                .children(rows),
        )
    });
    let update = screen.ui().accessibility_tree();
    let (_, list) = named(&update, "List").unwrap();
    assert_eq!(
        (list.scroll_y(), list.scroll_y_max()),
        (Some(0.0), Some(1900.0))
    );
    screen.assist("List", Action::ScrollDown, None);
    let update = screen.ui().accessibility_tree();
    assert_eq!(named(&update, "List").unwrap().1.scroll_y(), Some(100.0));
    screen.assist("99", Action::ScrollIntoView, None);
    screen.settle();
    assert!(screen.find("99").visible);
}

/// Screen readers ask as soon as they hear of a window, and refuse a tree without a root.
#[test]
fn a_window_that_was_never_drawn_is_described_as_empty() {
    let ui = Ui::<()>::new(Fonts::embedded());
    let tree = accesskit_consumer::Tree::new(ui.accessibility_tree(), true);
    assert_eq!(tree.state().root().children().count(), 0);
}

#[test]
fn the_choice_of_a_field_is_read_as_if_it_had_the_focus() {
    let mut screen = Harness::new(None, |chosen: &Option<usize>| {
        let choices = ["Harbor", "Orchard"].into_iter().enumerate();
        let choices = choices.map(|(index, name)| {
            let option = row().role(Role::ListBoxOption).label(name);
            option.active(*chosen == Some(index)).height(20.0)
        });
        let field = text_field::<()>("").element().key("field").label("Address");
        column()
            .child(field)
            .child(column().role(Role::ListBox).children(choices))
            .child(row().key("button").label("Other").focusable())
    });
    screen.request_focus("field");
    let mut read = |chosen, focus: &'static str| {
        screen.set(|state| *state = chosen);
        screen.request_focus(focus);
        let tree = accesskit_consumer::Tree::new(screen.ui().accessibility_tree(), true);
        tree.state().focus().and_then(|node| node.label())
    };
    assert_eq!(read(None, "field").as_deref(), Some("Address"));
    assert_eq!(read(Some(1), "field").as_deref(), Some("Orchard"));
    assert_eq!(read(Some(1), "button").as_deref(), Some("Other"));
}
