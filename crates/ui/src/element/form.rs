//! Questions answered in one go.
//!
//! A field given to [`TextField::kept`](super::TextField::kept) belongs to the closest form
//! around: the toolkit keeps its text, and the application hears nothing of it before it is sent.
//! What is typed in a password field therefore never goes through the state of the application.

use super::Element;
use std::fmt;
use std::rc::Rc;

/// Makes a message from what was typed.
pub(crate) type Send<M> = Rc<dyn Fn(&Entries) -> M>;

/// What the fields of a form hold at the moment it is sent.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Entries {
    texts: Vec<(&'static str, String)>,
}

impl Entries {
    pub(crate) fn add(&mut self, name: &'static str, text: String) {
        self.texts.push((name, text));
    }

    /// The text of a field; empty when the form has none of that name.
    pub fn text(&self, name: &str) -> &str {
        let mut texts = self.texts.iter();
        texts
            .find(|(known, _)| *known == name)
            .map_or("", |(_, text)| text)
    }
}

/// Names only: some of the texts are passwords.
impl fmt::Debug for Entries {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.texts.iter().map(|(name, _)| name))
            .finish()
    }
}

impl<M> Element<M> {
    /// Makes the element a form: `make` receives the texts of the fields inside when a button
    /// that [`Self::sends`] is used, or when Enter is pressed in one of the fields.
    pub fn on_send(mut self, make: impl Fn(&Entries) -> M + 'static) -> Self {
        self.handlers().send = Some(Rc::new(make));
        self
    }

    /// A click, Enter or Space on the element sends the form around it.
    pub fn sends(mut self) -> Self {
        self.handlers().sends = true;
        self
    }
}
