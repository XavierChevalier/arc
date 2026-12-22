use crate::page::Page;
use cef::{
    Browser, FindHandler, ImplFindHandler, Rect, WrapFindHandler, rc::Rc, wrap_find_handler,
};
use solstice_application::ports::engine::EngineEvent;
use std::os::raw::c_int;
use std::sync::Arc;

wrap_find_handler! {
    pub(crate) struct Finder {
        page: Arc<Page>,
    }

    impl FindHandler {
        fn on_find_result(
            &self,
            _browser: Option<&mut Browser>,
            _identifier: c_int,
            count: c_int,
            _selection_rect: Option<&Rect>,
            active_match_ordinal: c_int,
            _final_update: c_int,
        ) {
            let total = u32::try_from(count).unwrap_or_default();
            // Chromium answers in several steps, some of which do not know the current match.
            let current = u32::try_from(active_match_ordinal).unwrap_or_default().min(total);
            self.page.report(move |tab| EngineEvent::FindProgress { tab, current, total });
        }
    }
}
