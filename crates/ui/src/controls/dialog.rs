use super::Tokens;
use super::surface::panel;
use crate::element::{Element, Presence, column, row, text};
use crate::motion;
use crate::style::{Justify, LayoutStyle, PaintStyle};
use accesskit::Role;
use std::borrow::Cow;

/// Above the view, below the menus it may open itself.
const LAYER: i16 = 900;

/// A question that waits for an answer, over the whole window; see [`dialog`].
#[derive(Debug)]
#[must_use = "a dialog only shows once it is in the view"]
pub struct Dialog<M> {
    tokens: Tokens,
    title: Cow<'static, str>,
    cancel: M,
    width: f32,
    body: Vec<Element<M>>,
    actions: Vec<Element<M>>,
}

/// A dialog keeps the focus until it goes away, and gives it back then. `cancel` is sent by Escape
/// and by a press outside. Add it as long as it must be shown, and as a child of the element that
/// fills the window: it covers its parent.
pub fn dialog<M>(tokens: &Tokens, title: impl Into<Cow<'static, str>>, cancel: M) -> Dialog<M> {
    Dialog {
        tokens: *tokens,
        title: title.into(),
        cancel,
        width: 400.0,
        body: Vec::new(),
        actions: Vec::new(),
    }
}

impl<M> Dialog<M> {
    /// Adds an element under the title.
    pub fn body(mut self, element: impl Into<Element<M>>) -> Self {
        self.body.push(element.into());
        self
    }

    /// Adds a button at the bottom. The most likely one comes last.
    pub fn action(mut self, button: Element<M>) -> Self {
        self.actions.push(button);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl<M: Clone> Dialog<M> {
    pub fn element(self) -> Element<M> {
        let tokens = self.tokens;
        let away = Presence::fade().scale(0.96).slide(0.0, 10.0).with_parent();
        let title = text(self.title.clone())
            .typeset(tokens.fonts.title, tokens.colors.text)
            .heading(1);
        let actions = row().wrap().gap(8.0).justify(Justify::End).margin_top(8.0);
        let actions = (!self.actions.is_empty()).then(|| actions.children(self.actions));
        // A long body scrolls; the title and the buttons stay.
        let body = column()
            .gap(10.0)
            .shrink(1.0)
            .min_height(0.0)
            .scroll_y()
            .children(self.body);
        let card = panel(&tokens)
            .role(Role::Dialog)
            .label(self.title)
            .focus_trap()
            .on_escape(self.cancel.clone())
            .on_press_outside(self.cancel)
            .width(self.width)
            .max_width(crate::percent(100.0))
            .max_height(crate::percent(100.0))
            .padding(20.0)
            .gap(10.0)
            .presence(away, motion::PANELS)
            .child(title)
            .child(body)
            .children(actions);
        column()
            .absolute()
            .inset(0.0)
            .layer(LAYER)
            .padding(16.0)
            .centered()
            .fill(tokens.colors.scrim)
            .presence(Presence::fade(), motion::FADE)
            .child(card)
    }
}

impl<M: Clone> From<Dialog<M>> for Element<M> {
    fn from(dialog: Dialog<M>) -> Self {
        dialog.element()
    }
}
