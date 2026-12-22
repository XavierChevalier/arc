//! From a node as Chromium describes it to one that assistive technologies understand.

use super::report::{Attributes, Description};
use super::roles::role;
use accesskit::{
    Action, AriaCurrent, AutoComplete, HasPopup, Invalid, Live, Node, Orientation, Role,
    SortDirection, Toggled,
};

/// Whether what it holds says the same again: the lines of a text, or what is typed in a field.
pub(super) fn is_leaf(node: &Description) -> bool {
    let tag = node.attributes.text("htmlTag");
    matches!(node.role.as_str(), "staticText" | "lineBreak")
        || matches!(tag, Some("input" | "textarea"))
}

/// Without its children and its place.
pub(super) fn node(description: &Description) -> Node {
    if description.is("ignored") {
        // It only holds others.
        return Node::new(Role::GenericContainer);
    }
    let mut node = Node::new(field(description).unwrap_or_else(|| role(&description.role)));
    let attributes = &description.attributes;
    words(attributes, &mut node);
    states(description, &mut node);
    kind(attributes, &mut node);
    order(attributes, &mut node);
    amount(attributes, &mut node);
    actions(description, &mut node);
    node
}

/// Fields are told by what they are for.
fn field(description: &Description) -> Option<Role> {
    if description.role != "textField" {
        return None;
    }
    if description.is("protected") {
        return Some(Role::PasswordInput);
    }
    if description.is("multiline") {
        return Some(Role::MultilineTextInput);
    }
    match description.attributes.text("inputType")? {
        "email" => Some(Role::EmailInput),
        "tel" => Some(Role::PhoneNumberInput),
        "url" => Some(Role::UrlInput),
        "number" => Some(Role::NumberInput),
        _ => None,
    }
}

fn words(attributes: &Attributes, node: &mut Node) {
    type Tell = fn(&mut Node, &str);
    const WORDS: [(&str, Tell); 8] = [
        ("description", |node, text| node.set_description(text)),
        ("value", |node, text| node.set_value(text)),
        ("placeholder", |node, text| node.set_placeholder(text)),
        ("roleDescription", |node, text| {
            node.set_role_description(text);
        }),
        ("language", |node, text| node.set_language(text)),
        ("keyShortcuts", |node, text| {
            node.set_keyboard_shortcut(text);
        }),
        ("accessKey", |node, text| node.set_access_key(text)),
        ("url", |node, text| node.set_url(text)),
    ];
    for (name, tell) in WORDS {
        if let Some(text) = attributes.text(name) {
            tell(node, text);
        }
    }
    if let Some(name) = attributes.text("name") {
        // The words of a text are what it is worth, not how it is called.
        if node.role() == Role::Label {
            node.set_value(name);
        } else {
            node.set_label(name);
        }
    }
}

fn states(description: &Description, node: &mut Node) {
    let attributes = &description.attributes;
    if description.is("invisible") {
        node.set_hidden();
    }
    if description.is("expanded") {
        node.set_expanded(true);
    } else if description.is("collapsed") {
        node.set_expanded(false);
    }
    if description.is("required") {
        node.set_required();
    }
    if description.is("multiselectable") {
        node.set_multiselectable();
    }
    if description.is("visited") {
        node.set_visited();
    }
    if description.is("vertical") {
        node.set_orientation(Orientation::Vertical);
    } else if description.is("horizontal") {
        node.set_orientation(Orientation::Horizontal);
    }
    match attributes.text("restriction") {
        Some("disabled") => node.set_disabled(),
        Some("readOnly") => node.set_read_only(),
        _ => {}
    }
    if let Some(selected) = attributes.flag("selected") {
        node.set_selected(selected);
    }
    if attributes.is_set("modal") {
        node.set_modal();
    }
    if attributes.is_set("busy") {
        node.set_busy();
    }
    if attributes.is_set("liveAtomic") {
        node.set_live_atomic();
    }
}

fn kind(attributes: &Attributes, node: &mut Node) {
    match attributes.text("checkedState") {
        Some("true") => node.set_toggled(Toggled::True),
        Some("false") => node.set_toggled(Toggled::False),
        Some("mixed") => node.set_toggled(Toggled::Mixed),
        _ => {}
    }
    match attributes.text("liveStatus") {
        Some("polite") => node.set_live(Live::Polite),
        Some("assertive") => node.set_live(Live::Assertive),
        _ => {}
    }
    // CEF does not name these.
    match attributes.count("haspopup") {
        Some(1 | 2) => node.set_has_popup(HasPopup::Menu),
        Some(3) => node.set_has_popup(HasPopup::Listbox),
        Some(4) => node.set_has_popup(HasPopup::Tree),
        Some(5) => node.set_has_popup(HasPopup::Grid),
        Some(6) => node.set_has_popup(HasPopup::Dialog),
        _ => {}
    }
    match attributes.text("invalidState") {
        Some("true" | "other") => node.set_invalid(Invalid::True),
        Some("grammar") => node.set_invalid(Invalid::Grammar),
        Some("spelling") => node.set_invalid(Invalid::Spelling),
        _ => {}
    }
    match attributes.text("ariaCurrentState") {
        Some("true") => node.set_aria_current(AriaCurrent::True),
        Some("page") => node.set_aria_current(AriaCurrent::Page),
        Some("step") => node.set_aria_current(AriaCurrent::Step),
        Some("location") => node.set_aria_current(AriaCurrent::Location),
        Some("date") => node.set_aria_current(AriaCurrent::Date),
        Some("time") => node.set_aria_current(AriaCurrent::Time),
        _ => {}
    }
    match attributes.text("sortDirection") {
        Some("ascending") => node.set_sort_direction(SortDirection::Ascending),
        Some("descending") => node.set_sort_direction(SortDirection::Descending),
        Some("other") => node.set_sort_direction(SortDirection::Other),
        _ => {}
    }
    match attributes.text("autoComplete") {
        Some("inline") => node.set_auto_complete(AutoComplete::Inline),
        Some("list") => node.set_auto_complete(AutoComplete::List),
        Some("both") => node.set_auto_complete(AutoComplete::Both),
        _ => {}
    }
}

/// Levels, and places among others.
fn order(attributes: &Attributes, node: &mut Node) {
    type Tell = fn(&mut Node, usize);
    const COUNTS: [(&str, Tell); 9] = [
        ("hierarchicalLevel", Node::set_level),
        ("posInSet", Node::set_position_in_set),
        ("setSize", Node::set_size_of_set),
        ("tableRowCount", Node::set_row_count),
        ("tableColumnCount", Node::set_column_count),
        ("tableCellRowIndex", Node::set_row_index),
        ("tableCellColumnIndex", Node::set_column_index),
        ("tableCellRowSpan", Node::set_row_span),
        ("tableCellColumnSpan", Node::set_column_span),
    ];
    for (name, tell) in COUNTS {
        if let Some(count) = attributes.count(name) {
            tell(node, count);
        }
    }
}

fn amount(attributes: &Attributes, node: &mut Node) {
    type Tell = fn(&mut Node, f64);
    const NUMBERS: [(&str, Tell); 10] = [
        ("valueForRange", Node::set_numeric_value),
        ("minValueForRange", Node::set_min_numeric_value),
        ("maxValueForRange", Node::set_max_numeric_value),
        ("stepValueForRange", Node::set_numeric_value_step),
        ("scrollX", Node::set_scroll_x),
        ("scrollXMin", Node::set_scroll_x_min),
        ("scrollXMax", Node::set_scroll_x_max),
        ("scrollY", Node::set_scroll_y),
        ("scrollYMin", Node::set_scroll_y_min),
        ("scrollYMax", Node::set_scroll_y_max),
    ];
    for (name, tell) in NUMBERS {
        if let Some(number) = attributes.number(name) {
            tell(node, number);
        }
    }
}

/// What [`super::actions`] knows how to do.
fn actions(description: &Description, node: &mut Node) {
    let attributes = &description.attributes;
    node.add_action(Action::ScrollIntoView);
    let goes_down = attributes.number("scrollYMax") > attributes.number("scrollYMin");
    let goes_right = attributes.number("scrollXMax") > attributes.number("scrollXMin");
    if goes_down {
        node.add_action(Action::ScrollUp);
        node.add_action(Action::ScrollDown);
    }
    if goes_right {
        node.add_action(Action::ScrollLeft);
        node.add_action(Action::ScrollRight);
    }
    let restriction = attributes.text("restriction");
    if restriction == Some("disabled") {
        return;
    }
    if description.is("focusable") {
        node.add_action(Action::Focus);
    }
    let verb = attributes.text("defaultActionVerb");
    // Whatever is in something that can be pressed says so.
    if verb.is_some_and(|verb| !matches!(verb, "none" | "clickAncestor")) {
        node.add_action(Action::Click);
    }
    if restriction == Some("readOnly") {
        return;
    }
    let is_amount = matches!(node.role(), Role::Slider | Role::SpinButton);
    if is_amount || description.is("editable") && description.is("focusable") {
        node.add_action(Action::SetValue);
    }
    if is_amount {
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
    }
}
