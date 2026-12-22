use accesskit::Role;
use std::borrow::Cow;
use std::ops::RangeInclusive;

/// What an element is for people who do not see the screen, and for tests.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Semantics {
    pub role: Option<Role>,
    pub label: Option<Cow<'static, str>>,
    pub description: Option<Cow<'static, str>>,
    pub value: Option<Cow<'static, str>>,
    pub checked: Option<bool>,
    pub expanded: Option<bool>,
    /// A number, and its limits.
    pub amount: Option<(f32, RangeInclusive<f32>)>,
    pub level: Option<u32>,
    /// Rank from 1, and number of elements in the whole list, visible or not.
    pub position: Option<(usize, usize)>,
    /// Changes are announced without moving the focus.
    pub live: bool,
    /// The keys act on it while something else keeps the focus.
    pub active: bool,
    /// Decoration: skipped along with its descendants.
    pub hidden: bool,
}

/// Roles read as one thing: their texts make their name instead of being visited one by one.
pub(crate) fn named_by_content(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::DefaultButton
            | Role::Link
            | Role::Tab
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::MenuListOption
            | Role::ListBoxOption
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::Heading
            | Role::TreeItem
            | Role::ListItem
            | Role::Row
            | Role::Tooltip
    )
}
