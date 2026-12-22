//! Between Chromium's strings and ours.

use cef::{CefString, CefStringList, CefStringUserfree};
use std::os::raw::c_int;

pub(crate) fn string(text: Option<&CefString>) -> String {
    text.map(ToString::to_string).unwrap_or_default()
}

pub(crate) fn owned(text: &CefStringUserfree) -> String {
    CefString::from(text).to_string()
}

/// Empties the list: a copy of one that belongs to Chromium would point to nowhere.
pub(crate) fn list(list: Option<&mut CefStringList>) -> Vec<String> {
    list.map(|list| std::mem::take(list).into_iter().collect())
        .unwrap_or_default()
}

/// Chromium's booleans are integers.
pub(crate) fn int(value: bool) -> c_int {
    c_int::from(value)
}

/// Text that is worth reporting.
pub(crate) fn non_empty(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_gives_its_texts_in_order() {
        crate::process::load_for_a_test();
        let mut texts = CefStringList::new();
        texts.append("a");
        texts.append("é");
        assert_eq!(list(Some(&mut texts)), ["a", "é"]);
        assert!(list(None).is_empty());
    }
}
