//! Places to type.

use super::{Content, Element, TextContent, column, row};
use crate::input::Cursor;
use crate::scene::Color;
use crate::style::{LayoutStyle, PaintStyle, TextStyle};
use accesskit::Role;
use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

type Report<M> = Box<dyn Fn(String) -> M>;

/// What the view says about a text field. The rest, such as the caret, is kept by the `Ui`.
#[expect(clippy::struct_excessive_bools, reason = "independent switches")]
pub(crate) struct Field<M> {
    pub value: String,
    pub placeholder: Cow<'static, str>,
    pub completion: String,
    pub multiline: bool,
    pub masked: bool,
    pub read_only: bool,
    pub select_on_focus: bool,
    /// Its name in the form around it, if the toolkit keeps the text.
    pub kept: Option<&'static str>,
    /// `value` is only what to start from; see [`TextField::in_place`].
    pub in_place: bool,
    pub change: Option<Report<M>>,
    pub submit: Option<Report<M>>,
    pub colors: FieldColors,
}

/// Colours that differ from what is deduced from the colour of the text.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FieldColors {
    pub hint: Option<Color>,
    pub selection: Option<Color>,
    pub caret: Option<Color>,
}

/// The text of a field as it is on screen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FieldText {
    pub content: TextContent,
    pub selection: Range<usize>,
    /// Being composed with an input method.
    pub underline: Range<usize>,
    pub caret: Option<usize>,
    pub colors: FieldColors,
}

impl<M> fmt::Debug for Field<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("Field");
        if !self.masked {
            debug.field("value", &self.value);
        }
        debug.finish_non_exhaustive()
    }
}

impl<M> Field<M> {
    pub(crate) fn is_editable(&self) -> bool {
        (self.change.is_some() || self.kept.is_some() || self.in_place) && !self.read_only
    }
}

/// A place to type, on its way to becoming an [`Element`]. Made by [`text_field`].
#[must_use = "a field shows up only once turned into an element"]
pub struct TextField<M> {
    field: Field<M>,
    cancel: Option<M>,
}

/// A place to type the text `value`.
///
/// The view decides of the text: [`TextField::on_change`] sends what it would become, and the next
/// view must hold it. Everything else is taken care of: caret, selection, clipboard, undo, input
/// methods.
///
/// ```
/// use solstice_ui::prelude::*;
/// use solstice_ui::testing::{Harness, role};
///
/// let mut screen = Harness::new(String::new(), |name: &String| {
///     let field = text_field(name).placeholder("Name").on_change(|name| name);
///     row().child(field.element().label("Name").fill_space())
/// })
/// .on_message(|name, new_name| *name = new_name);
///
/// screen.click(role(Role::TextInput));
/// screen.type_text("Léa");
/// assert_eq!(screen.state(), "Léa");
/// ```
pub fn text_field<M>(value: impl Into<String>) -> TextField<M> {
    TextField {
        field: Field {
            value: value.into(),
            placeholder: Cow::Borrowed(""),
            completion: String::new(),
            multiline: false,
            masked: false,
            read_only: false,
            select_on_focus: false,
            kept: None,
            in_place: false,
            change: None,
            submit: None,
            colors: FieldColors::default(),
        },
        cancel: None,
    }
}

impl<M> TextField<M> {
    /// Receives the whole text each time the user changes it. Without it the text can only be
    /// selected and copied.
    pub fn on_change(mut self, make: impl Fn(String) -> M + 'static) -> Self {
        self.field.change = Some(Box::new(make));
        self
    }

    /// Leaves the text to the toolkit: the value given is only what it starts from, and what the
    /// user makes of it is handed over by [`Element::on_send`] under this name.
    pub fn kept(mut self, name: &'static str) -> Self {
        self.field.kept = Some(name);
        self
    }

    /// Receives the text when the user presses Enter; in several lines, Enter with Command or
    /// Control.
    pub fn on_submit(mut self, make: impl Fn(String) -> M + 'static) -> Self {
        self.field.submit = Some(Box::new(make));
        self
    }

    /// Sent by Escape.
    pub fn on_cancel(mut self, message: M) -> Self {
        self.cancel = Some(message);
        self
    }

    /// Shown while the text is empty. Not a label: it disappears.
    pub fn placeholder(mut self, words: impl Into<Cow<'static, str>>) -> Self {
        self.field.placeholder = words.into();
        self
    }

    /// The likely end of the text, shown after the caret. Right and Tab accept it. It stays hidden
    /// after an erasure, until the user types again.
    pub fn completion(mut self, rest: impl Into<String>) -> Self {
        self.field.completion = rest.into();
        self
    }

    /// Several lines. The field grows with its text, up to its maximum height if it has one.
    pub fn multiline(mut self) -> Self {
        self.field.multiline = true;
        self
    }

    /// Hides the letters. The text can neither be copied nor completed.
    pub(crate) fn is_multiline(&self) -> bool {
        self.field.multiline
    }

    pub fn password(mut self, hidden: bool) -> Self {
        self.field.masked = hidden;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.field.read_only = read_only;
        self
    }

    /// Selects the whole text when the field gets the focus: the next letter replaces it.
    pub fn select_all_on_focus(mut self) -> Self {
        self.field.select_on_focus = true;
        self
    }

    /// To change a name where it is shown. The element remembers what is typed by itself, `value`
    /// being only what to start from, and going elsewhere submits it as Enter does.
    pub fn in_place(mut self) -> Self {
        self.field.in_place = true;
        self
    }

    /// The colour of the placeholder and of the completion.
    pub fn hint_color(mut self, color: Color) -> Self {
        self.field.colors.hint = Some(color);
        self
    }

    pub fn selection_color(mut self, color: Color) -> Self {
        self.field.colors.selection = Some(color);
        self
    }

    pub fn caret_color(mut self, color: Color) -> Self {
        self.field.colors.caret = Some(color);
        self
    }

    /// The field, ready to be styled.
    pub fn element(self) -> Element<M> {
        let Self { field, cancel } = self;
        let text = Element::new(Content::Field(FieldText {
            content: TextContent::default(),
            selection: 0..0,
            underline: 0..0,
            caret: None,
            colors: field.colors,
        }));
        // Room for the caret after the last letter.
        let text = text.grow(1.0).padding_right(2.0).ignore_pointer();
        let element = if field.multiline {
            column().scroll_y().child(text)
        } else {
            row().scroll_x().child(text.single_line())
        };
        let role = match (field.masked, field.multiline) {
            (true, _) => Role::PasswordInput,
            (_, true) => Role::MultilineTextInput,
            _ => Role::TextInput,
        };
        let mut element = element.role(role).focusable().cursor(Cursor::Text);
        element.field = Some(Box::new(field));
        match cancel {
            Some(message) => element.on_escape(message),
            None => element,
        }
    }
}

impl<M> From<TextField<M>> for Element<M> {
    fn from(field: TextField<M>) -> Self {
        field.element()
    }
}

impl<M> fmt::Debug for TextField<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TextField").field(&self.field).finish()
    }
}
