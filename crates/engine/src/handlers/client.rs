use super::dialogs::{Dialogs, FileDialogs};
use super::display::Display;
use super::download::Downloads;
use super::find::Finder;
use super::life_span::LifeSpan;
use super::load::Loading;
use super::menu::Menu;
use super::navigation::Navigation;
use super::permission::Permissions;
use super::view::{Focus, Screen};
use crate::page::Page;
use cef::{
    Client, ContextMenuHandler, DialogHandler, DisplayHandler, DownloadHandler, FindHandler,
    FocusHandler, ImplClient, JsdialogHandler, KeyboardHandler, LifeSpanHandler, LoadHandler,
    PermissionHandler, RenderHandler, RequestHandler, WrapClient, rc::Rc, wrap_client,
};
use std::sync::Arc;

wrap_client! {
    // Everything Chromium tells about one page.
    pub(crate) struct PageClient {
        page: Arc<Page>,
    }

    impl Client {
        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(Menu::new(self.page.clone()))
        }

        fn dialog_handler(&self) -> Option<DialogHandler> {
            Some(FileDialogs::new(self.page.clone()))
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(Display::new(self.page.clone()))
        }

        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(Downloads::new(self.page.clone()))
        }

        fn find_handler(&self) -> Option<FindHandler> {
            Some(Finder::new(self.page.clone()))
        }

        fn focus_handler(&self) -> Option<FocusHandler> {
            Some(Focus::new(self.page.clone()))
        }

        fn permission_handler(&self) -> Option<PermissionHandler> {
            Some(Permissions::new(self.page.clone()))
        }

        fn jsdialog_handler(&self) -> Option<JsdialogHandler> {
            Some(Dialogs::new(self.page.clone()))
        }

        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            #[cfg(target_os = "macos")]
            return Some(super::keyboard::Keyboard::new());
            #[cfg(not(target_os = "macos"))]
            return None;
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(LifeSpan::new(self.page.clone()))
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(Loading::new(self.page.clone()))
        }

        fn render_handler(&self) -> Option<RenderHandler> {
            Some(Screen::new(self.page.clone()))
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(Navigation::new(self.page.clone()))
        }
    }
}
