use crate::locks::lock;
use crate::mapping::cursor::cursor;
use crate::mapping::text::{clean, one_line};
use crate::page::Page;
use crate::strings::{int, list, non_empty, string};
use cef::{
    Browser, CefString, CefStringList, CursorInfo, CursorType, DisplayHandler, Frame,
    ImplDisplayHandler, ImplFrame, LogSeverity, WrapDisplayHandler, rc::Rc, wrap_display_handler,
};
use solstice_application::ports::engine::EngineEvent;
use std::os::raw::c_int;
use std::sync::Arc;

/// Pointer picture in the format of the system, which we do not use.
#[cfg(target_os = "linux")]
type SystemCursor = std::os::raw::c_ulong;
#[cfg(target_os = "macos")]
type SystemCursor = *mut u8;

const LONGEST_TITLE: usize = 1024;
const LONGEST_HELP: usize = 512;

wrap_display_handler! {
    pub(crate) struct Display {
        page: Arc<Page>,
    }

    impl DisplayHandler {
        fn on_address_change(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            url: Option<&CefString>,
        ) {
            if frame.is_some_and(|frame| frame.is_main() == 1) {
                let address = string(url);
                self.page.note_site_of(&address);
                self.page.address_changed(&address);
                self.page.stay_muted();
            }
        }

        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            let title = clean(&string(title), LONGEST_TITLE);
            self.page.report(|tab| EngineEvent::TitleChanged { tab, title });
        }

        fn on_favicon_urlchange(
            &self,
            _browser: Option<&mut Browser>,
            icon_urls: Option<&mut CefStringList>,
        ) {
            if let Some(url) = list(icon_urls).into_iter().next() {
                lock(&self.page.visit).icon_found();
                self.page.report(|tab| EngineEvent::FaviconChanged { tab, url: Some(url) });
            }
        }

        fn on_fullscreen_mode_change(&self, _browser: Option<&mut Browser>, fullscreen: c_int) {
            let fullscreen = fullscreen == 1;
            self.page.report(move |tab| EngineEvent::FullscreenChanged { tab, fullscreen });
        }

        /// Returning 1 tells that the text is shown by us.
        fn on_tooltip(
            &self,
            _browser: Option<&mut Browser>,
            text: Option<&mut CefString>,
        ) -> c_int {
            let text = non_empty(one_line(&string(text.as_deref()), LONGEST_HELP));
            self.page.report(|tab| EngineEvent::TooltipChanged { tab, text });
            1
        }

        /// The status text is the address of the link under the pointer.
        fn on_status_message(&self, _browser: Option<&mut Browser>, value: Option<&CefString>) {
            let url = non_empty(string(value));
            self.page.report(|tab| EngineEvent::LinkHovered { tab, url });
        }

        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            _level: LogSeverity,
            _message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: c_int,
        ) -> c_int {
            // What pages write may be personal: it does not belong in our log.
            1
        }

        fn on_loading_progress_change(&self, _browser: Option<&mut Browser>, progress: f64) {
            let progress = progress.clamp(0.0, 1.0) as f32;
            self.page.report(move |tab| EngineEvent::Progress { tab, progress });
        }

        fn on_cursor_change(
            &self,
            _browser: Option<&mut Browser>,
            _cursor: SystemCursor,
            type_: CursorType,
            _custom_cursor_info: Option<&CursorInfo>,
        ) -> c_int {
            lock(&self.page.view).cursor = cursor(type_);
            int(true)
        }
    }
}
