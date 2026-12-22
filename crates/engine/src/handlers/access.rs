use crate::page::Page;
use crate::strings::owned;
use cef::{
    AccessibilityHandler, ImplAccessibilityHandler, JsonWriterOptions, Value,
    WrapAccessibilityHandler, rc::Rc, wrap_accessibility_handler, write_json,
};
use std::sync::Arc;

wrap_accessibility_handler! {
    // What the page says to assistive technologies.
    pub(crate) struct Narrator {
        page: Arc<Page>,
    }

    impl AccessibilityHandler {
        fn on_accessibility_tree_change(&self, value: Option<&mut Value>) {
            let text = owned(&write_json(value, JsonWriterOptions::DEFAULT));
            self.page.hear_access(&text);
        }

        fn on_accessibility_location_change(&self, value: Option<&mut Value>) {
            let text = owned(&write_json(value, JsonWriterOptions::DEFAULT));
            self.page.hear_moves(&text);
        }
    }
}
