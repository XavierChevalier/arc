use super::Tokens;
use super::button::picto;
use super::surface::{panel, separator, unfolding};
use crate::element::{ArrowKeys, Element, row, text};
use crate::style::{LayoutStyle, PaintStyle, TextStyle};
use accesskit::Role;
use std::borrow::Cow;
use std::rc::Rc;

type Words = Cow<'static, str>;
type Items<M> = Rc<dyn Fn() -> Vec<MenuItem<M>>>;

enum Kind<M> {
    Choice(M),
    Submenu(Items<M>),
    Heading,
    Separator,
}

/// One line of a [`menu`].
#[must_use = "an item only shows in a menu"]
pub struct MenuItem<M> {
    kind: Kind<M>,
    label: Words,
    icon: Option<&'static str>,
    keys: Option<Words>,
    checked: Option<bool>,
    danger: bool,
    disabled: bool,
}

impl<M> std::fmt::Debug for MenuItem<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MenuItem")
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

impl<M> MenuItem<M> {
    fn of(kind: Kind<M>, label: Words) -> Self {
        Self {
            kind,
            label,
            icon: None,
            keys: None,
            checked: None,
            danger: false,
            disabled: false,
        }
    }

    /// Sends `message` and closes the menu.
    pub fn new(label: impl Into<Words>, message: M) -> Self {
        Self::of(Kind::Choice(message), label.into())
    }

    /// Opens another menu beside this one.
    pub fn submenu(label: impl Into<Words>, items: impl Fn() -> Vec<Self> + 'static) -> Self {
        Self::of(Kind::Submenu(Rc::new(items)), label.into())
    }

    /// Names the items below.
    pub fn heading(label: impl Into<Words>) -> Self {
        Self::of(Kind::Heading, label.into())
    }

    pub fn separator() -> Self {
        Self::of(Kind::Separator, Words::default())
    }

    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon = Some(name);
        self
    }

    /// The shortcut that does the same thing, spelled for the system in use.
    pub fn keys(mut self, keys: impl Into<Words>) -> Self {
        self.keys = Some(keys.into());
        self
    }

    /// Shows a tick, or the room for one.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Destroys something.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn pictured(&self) -> bool {
        self.icon.is_some() || self.checked.is_some()
    }
}

/// Things to do, for [`Element::popup`], [`Element::context_menu`] or [`Element::submenu`]. The
/// arrows, the first letters and the pointer all find their way in it; a choice closes it.
pub fn menu<M: Clone + 'static>(
    tokens: &Tokens,
    items: impl IntoIterator<Item = MenuItem<M>>,
) -> Element<M> {
    let items: Vec<_> = items.into_iter().collect();
    let pictured = items.iter().any(MenuItem::pictured);
    let lines = items.into_iter().enumerate();
    let lines = lines.map(|(rank, item)| line(tokens, item, pictured).key(("item", rank as u64)));
    sheet(tokens).role(Role::Menu).children(lines)
}

/// The panel of a menu or of a list of choices.
pub(super) fn sheet<M>(tokens: &Tokens) -> Element<M> {
    unfolding(panel(tokens))
        .arrow_keys(ArrowKeys::VERTICAL)
        .min_width(180.0)
        .max_width(360.0)
        .padding(5.0)
        .scroll_y()
}

/// The box of an item that the pointer or the arrows are on.
pub(super) fn item<M>(tokens: &Tokens) -> Element<M> {
    let colors = tokens.colors;
    row()
        .height(tokens.shapes.control_height - 2.0)
        .shrink(0.0)
        .gap(8.0)
        .padding_x(8.0)
        .radius(tokens.shapes.control_radius)
        .focus_on_hover()
        .when_focused(|s| s.fill(colors.pressed))
        .when_open(|s| s.fill(colors.hover))
        .when_disabled(|s| s.color(colors.text_disabled))
}

fn line<M: Clone + 'static>(tokens: &Tokens, line: MenuItem<M>, pictured: bool) -> Element<M> {
    let colors = tokens.colors;
    let side = tokens.shapes.icon;
    let picture = match (line.icon, line.checked) {
        (Some(name), _) => picto(tokens, name),
        (None, Some(true)) => picto(tokens, "check"),
        _ => row().square(side).shrink(0.0),
    };
    let role = match line.checked {
        Some(_) => Role::MenuItemCheckBox,
        None => Role::MenuItem,
    };
    let words = text(line.label.clone()).single_line().fill_space();
    let element = item(tokens)
        .role(role)
        .label(line.label.clone())
        .when_some(line.checked, Element::checked)
        .when(line.danger, |item| item.color(colors.danger))
        .children(pictured.then_some(picture))
        .child(words)
        .when_some(line.keys, |item, keys| {
            let hint = text(keys.clone())
                .single_line()
                .color(colors.text_muted)
                .shrink(0.0);
            item.description(keys)
                .child(hint.margin_left(16.0).decorative())
        })
        .disabled(line.disabled);
    match line.kind {
        Kind::Choice(message) => element.on_click(message).dismisses(),
        Kind::Submenu(items) => {
            let tokens = *tokens;
            element
                .child(picto(&tokens, "chevron-right").margin_right(-4.0))
                .submenu(move || menu(&tokens, items()))
        }
        Kind::Heading => text(line.label)
            .typeset(tokens.fonts.label, colors.text_muted)
            .single_line()
            .padding_x(8.0)
            .padding_top(8.0)
            .padding_bottom(4.0)
            .shrink(0.0)
            .heading(3),
        Kind::Separator => separator(tokens).margin_y(5.0),
    }
}
