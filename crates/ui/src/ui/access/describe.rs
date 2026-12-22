//! One element, in the words of accesskit.

use crate::element::Opening;
use crate::geometry::Point;
use crate::scene::Rect;
use crate::semantics::{accessible_value, is_expanded};
use crate::tree::Node;
use accesskit::{Action, HasPopup, Live, Role, Toggled};

pub(super) fn state<M>(node: &Node<M>, access: &mut accesskit::Node) {
    if node.flags.disabled {
        access.set_disabled();
    }
    if node.flags.focus_trap {
        access.set_modal();
    }
    let description = node.semantics.as_ref().and_then(|s| s.description.clone());
    if let Some(description) = description.or_else(|| node.tooltip.clone()) {
        access.set_description(description.as_ref());
    }
    let selectable = matches!(
        access.role(),
        Role::Tab | Role::ListBoxOption | Role::TreeItem | Role::ListItem | Role::Row
    );
    if selectable || node.flags.selected {
        access.set_selected(node.flags.selected);
    }
    if let Some(value) = accessible_value(node) {
        access.set_value(value.as_ref());
    }
    if let Some(expanded) = is_expanded(node) {
        access.set_expanded(expanded);
    }
    let Some(semantics) = &node.semantics else {
        return;
    };
    if let Some(checked) = semantics.checked {
        access.set_toggled(Toggled::from(checked));
    }
    if let Some((value, limits)) = &semantics.amount {
        access.set_numeric_value((*value).into());
        access.set_min_numeric_value((*limits.start()).into());
        access.set_max_numeric_value((*limits.end()).into());
    }
    if let Some(level) = semantics.level {
        access.set_level(level as usize);
    }
    if let Some((rank, count)) = semantics.position {
        access.set_position_in_set(rank);
        access.set_size_of_set(count);
    }
    if semantics.live {
        access.set_live(Live::Polite);
    }
}

pub(super) fn popups<M>(node: &Node<M>, access: &mut accesskit::Node) {
    let mut popups = node.popups.iter();
    if popups.any(|popup| popup.opening != Opening::Context) {
        access.set_has_popup(match access.role() {
            Role::ComboBox => HasPopup::Listbox,
            _ => HasPopup::Menu,
        });
    }
}

pub(super) fn actions<M>(node: &Node<M>, access: &mut accesskit::Node) {
    if node.can_focus() {
        access.add_action(Action::Focus);
        access.add_action(Action::Blur);
    }
    access.add_action(Action::ScrollIntoView);
    if node.flags.disabled {
        return;
    }
    let handlers = node.handlers.as_ref();
    if node.activates() {
        access.add_action(Action::Click);
    }
    if access.is_expanded().is_some() && node.activates() {
        access.add_action(Action::Expand);
        access.add_action(Action::Collapse);
    }
    let menu = node
        .popups
        .iter()
        .any(|popup| popup.opening == Opening::Context);
    if menu || handlers.is_some_and(|handlers| handlers.secondary_click.is_some()) {
        access.add_action(Action::ShowContextMenu);
    }
    if let Some(adjust) = handlers.and_then(|handlers| handlers.adjust.as_ref()) {
        let value = adjust.value;
        access.set_numeric_value(value.value.into());
        access.set_min_numeric_value(value.min.into());
        access.set_max_numeric_value(value.max.into());
        access.set_numeric_value_step(value.step.into());
        for action in [Action::Increment, Action::Decrement, Action::SetValue] {
            access.add_action(action);
        }
    }
}

pub(super) fn scroll(position: Point, limit: Point, access: &mut accesskit::Node) {
    access.set_clips_children();
    if limit.y > 0.0 {
        access.set_scroll_y(position.y.into());
        access.set_scroll_y_min(0.0);
        access.set_scroll_y_max(limit.y.into());
        access.add_action(Action::ScrollUp);
        access.add_action(Action::ScrollDown);
    }
    if limit.x > 0.0 {
        access.set_scroll_x(position.x.into());
        access.set_scroll_x_min(0.0);
        access.set_scroll_x_max(limit.x.into());
        access.add_action(Action::ScrollLeft);
        access.add_action(Action::ScrollRight);
    }
}

pub(super) fn bounds(rect: Rect) -> accesskit::Rect {
    accesskit::Rect {
        x0: rect.x.into(),
        y0: rect.y.into(),
        x1: rect.right().into(),
        y1: rect.bottom().into(),
    }
}
