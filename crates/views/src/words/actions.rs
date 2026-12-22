//! Labels of the actions.

use super::Words;
use std::borrow::Cow;

impl Words {
    /// The label of an action, from its key in the catalogue of the domain.
    pub fn action(self, label_key: &str, number: Option<u8>) -> Cow<'static, str> {
        let _ = number;
        Cow::Owned(label_key.trim_start_matches("action.").replace('-', " "))
    }
}
