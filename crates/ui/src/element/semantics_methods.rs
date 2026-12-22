//! The methods that say what an element is.

use super::{Element, Semantics};
use accesskit::Role;
use std::borrow::Cow;
use std::ops::RangeInclusive;

impl<M> Element<M> {
    fn semantics(&mut self) -> &mut Semantics {
        self.semantics.get_or_insert_default()
    }

    /// What the element is. Elements with `on_click` are buttons unless told otherwise.
    pub fn role(mut self, role: Role) -> Self {
        self.semantics().role = Some(role);
        self
    }

    /// The name read aloud and used by tests. Needed when the element shows no text, such as an
    /// icon button.
    pub fn label(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.semantics().label = Some(label.into());
        self
    }

    /// More about the element; its tooltip is used if there is one.
    pub fn description(mut self, description: impl Into<Cow<'static, str>>) -> Self {
        self.semantics().description = Some(description.into());
        self
    }

    /// The current value of a control, as text.
    pub fn value(mut self, value: impl Into<Cow<'static, str>>) -> Self {
        self.semantics().value = Some(value.into());
        self
    }

    /// The position of a switch or a check box.
    pub fn checked(mut self, checked: bool) -> Self {
        self.semantics().checked = Some(checked);
        self
    }

    /// Whether a folder or a menu is open.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.semantics().expanded = Some(expanded);
        self
    }

    /// Makes the element a heading; 1 is the most important level.
    pub fn heading(mut self, level: u32) -> Self {
        let semantics = self.semantics();
        semantics.role = Some(Role::Heading);
        semantics.level = Some(level);
        self
    }

    /// Depth in a tree, starting at 1.
    pub fn level(mut self, level: u32) -> Self {
        self.semantics().level = Some(level);
        self
    }

    /// A quantity shown by the element, for a progress bar for instance.
    pub fn amount(mut self, value: f32, limits: RangeInclusive<f32>) -> Self {
        self.semantics().amount = Some((value, limits));
        self
    }

    /// Rank in a list, from 1, and length of that list. Needed when some rows are not in the view.
    pub fn position(mut self, rank: usize, count: usize) -> Self {
        self.semantics().position = Some((rank, count));
        self
    }

    /// Announces changes of the content without moving the focus. For notifications.
    pub fn live(mut self) -> Self {
        self.semantics().live = true;
        self
    }

    /// The choice the keys act on while a field, or the list itself, keeps the focus. Assistive
    /// technologies read it as if it had the focus.
    pub fn active(mut self, active: bool) -> Self {
        self.semantics().active = active;
        self
    }

    /// Hides decoration from assistive technologies.
    pub fn decorative(mut self) -> Self {
        self.semantics().hidden = true;
        self
    }
}
