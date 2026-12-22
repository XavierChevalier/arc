use crate::locks::lock;
use crate::mapping::address::site_origin;
use crate::mapping::files::{choice, extensions};
use crate::page::{Life, Page};
use crate::questions::{Question, Topic};
use crate::strings::{list, string};
use cef::{
    Browser, CefString, CefStringList, DialogHandler, FileDialogCallback, FileDialogMode,
    ImplDialogHandler, ImplJsdialogHandler, JsdialogCallback, JsdialogHandler, JsdialogType,
    WrapDialogHandler, WrapJsdialogHandler, rc::Rc, wrap_dialog_handler, wrap_jsdialog_handler,
};
use solstice_application::ports::engine::{DialogKind, EngineEvent};
use std::os::raw::c_int;
use std::sync::Arc;

/// A page can write anything in a dialog; nobody reads more than this.
const LONGEST_MESSAGE: usize = 4096;

wrap_jsdialog_handler! {
    pub(crate) struct Dialogs {
        page: Arc<Page>,
    }

    impl JsdialogHandler {
        fn on_jsdialog(
            &self,
            _browser: Option<&mut Browser>,
            origin_url: Option<&CefString>,
            dialog_type: JsdialogType,
            message_text: Option<&CefString>,
            default_prompt_text: Option<&CefString>,
            callback: Option<&mut JsdialogCallback>,
            _suppress_message: Option<&mut c_int>,
        ) -> c_int {
            let Some(callback) = callback else { return 0 };
            let question = Question::Dialog(callback.clone());
            let request = self.page.shared.questions.ask(self.page.key, question);
            let kind = match dialog_type {
                JsdialogType::CONFIRM => DialogKind::Confirm,
                JsdialogType::PROMPT => DialogKind::Prompt,
                _ => DialogKind::Alert,
            };
            let origin = site_origin(&string(origin_url)).unwrap_or_default();
            let cut = |text| string(text).chars().take(LONGEST_MESSAGE).collect();
            let (message, default_text) = (cut(message_text), cut(default_prompt_text));
            self.page.report(move |tab| EngineEvent::DialogAsked {
                request,
                tab,
                kind,
                origin,
                message,
                default_text,
            });
            1
        }

        fn on_before_unload_dialog(
            &self,
            _browser: Option<&mut Browser>,
            _message_text: Option<&CefString>,
            _is_reload: c_int,
            callback: Option<&mut JsdialogCallback>,
        ) -> c_int {
            let Some(callback) = callback else { return 0 };
            let question = Question::LeavePage(callback.clone());
            let request = self.page.shared.questions.ask(self.page.key, question);
            self.page.report(move |tab| EngineEvent::LeavePageAsked { request, tab });
            1
        }

        /// The page went elsewhere: its dialogs no longer make sense.
        fn on_reset_dialog_state(&self, _browser: Option<&mut Browser>) {
            let gone = |topic| matches!(topic, Topic::Dialog | Topic::LeavePage);
            self.page.shared.questions.withdraw(self.page.key, gone);
        }
    }
}

wrap_dialog_handler! {
    pub(crate) struct FileDialogs {
        page: Arc<Page>,
    }

    impl DialogHandler {
        fn on_file_dialog(
            &self,
            _browser: Option<&mut Browser>,
            mode: FileDialogMode,
            _title: Option<&CefString>,
            default_file_path: Option<&CefString>,
            _accept_filters: Option<&mut CefStringList>,
            accept_extensions: Option<&mut CefStringList>,
            _accept_descriptions: Option<&mut CefStringList>,
            callback: Option<&mut FileDialogCallback>,
        ) -> c_int {
            let Some(callback) = callback else { return 0 };
            let question = Question::Files(callback.clone());
            let request = self.page.shared.questions.ask(self.page.key, question);
            let choice = choice(mode, &string(default_file_path));
            let extensions = extensions(list(accept_extensions));
            self.page.report(move |tab| EngineEvent::FilesAsked {
                request,
                tab,
                choice,
                extensions,
            });
            1
        }
    }
}

impl Page {
    /// The user decided to stay on a page that was asked to close.
    pub(crate) fn stay(&self) {
        if self.life() == Life::Closing {
            self.set_life(Life::Open);
        }
        lock(&self.visit).settled();
    }
}
