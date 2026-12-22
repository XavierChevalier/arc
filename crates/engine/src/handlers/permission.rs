use crate::locks::lock;
use crate::mapping::address::site_origin;
use crate::mapping::permission::{captured, prompted, remembered_as};
use crate::page::Page;
use crate::questions::{Question, Topic};
use crate::strings::string;
use cef::{
    Browser, CefString, ContentSettingValues, Frame, ImplBrowserHost, ImplMediaAccessCallback,
    ImplPermissionHandler, ImplPermissionPromptCallback, ImplRequestContext, MediaAccessCallback,
    PermissionHandler, PermissionPromptCallback, PermissionRequestResult, WrapPermissionHandler,
    rc::Rc, wrap_permission_handler,
};
use solstice_application::ports::engine::{EngineEvent, RequestId};
use solstice_domain::permissions::PermissionKind;
use std::os::raw::c_int;
use std::sync::Arc;
use std::time::Instant;

wrap_permission_handler! {
    pub(crate) struct Permissions {
        page: Arc<Page>,
    }

    impl PermissionHandler {
        fn on_request_media_access_permission(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut MediaAccessCallback>,
        ) -> c_int {
            let Some(callback) = callback else { return 0 };
            let kinds = captured(requested_permissions);
            if kinds.is_empty() {
                callback.cancel();
            } else {
                let question = Question::Capture {
                    callback: callback.clone(),
                    mask: requested_permissions,
                };
                self.page.ask_permission(question, &string(requesting_origin), kinds);
            }
            1
        }

        fn on_show_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            _prompt_id: u64,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> c_int {
            let Some(callback) = callback else { return 0 };
            let kinds = prompted(requested_permissions);
            if kinds.is_empty() {
                callback.cont(PermissionRequestResult::DENY);
            } else {
                let origin = string(requesting_origin);
                let question = Question::Permission {
                    callback: callback.clone(),
                    origin: origin.clone(),
                    kinds: kinds.clone(),
                };
                self.page.ask_permission(question, &origin, kinds);
            }
            1
        }
    }
}

impl Page {
    fn ask_permission(&self, question: Question, origin: &str, permissions: Vec<PermissionKind>) {
        let request = self.shared.questions.ask(self.key, question);
        let origin = site_origin(origin).unwrap_or_else(|| origin.to_owned());
        let user_gesture = lock(&self.visit).has_gesture(Instant::now());
        self.report(move |tab| EngineEvent::PermissionAsked {
            request,
            tab,
            origin,
            permissions,
            user_gesture,
        });
    }

    pub(crate) fn answer_permission(&self, request: RequestId, allow: bool) {
        match self.shared.questions.take(request, Topic::Permission) {
            Some((
                _,
                Question::Permission {
                    callback,
                    origin,
                    kinds,
                },
            )) => {
                if allow {
                    lock(&self.visit).granted.push((origin, kinds));
                    callback.cont(PermissionRequestResult::ACCEPT);
                } else {
                    // Dismissed rather than denied: Chromium would remember a denial, and the
                    // user could not change their mind in our settings.
                    callback.cont(PermissionRequestResult::DISMISS);
                }
            }
            Some((_, Question::Capture { callback, mask })) => {
                if allow {
                    callback.cont(mask);
                } else {
                    callback.cancel();
                }
            }
            _ => {}
        }
    }

    /// Makes Chromium ask again next time. What the user decided is kept by the application, which
    /// answers for them, and must be able to change its mind.
    pub(crate) fn forget_permissions(&self) {
        let granted = std::mem::take(&mut lock(&self.visit).granted);
        let Some(context) = self.host().and_then(|host| host.request_context()) else {
            return;
        };
        for (origin, kinds) in granted {
            let origin = CefString::from(origin.as_str());
            for setting in kinds.into_iter().filter_map(remembered_as) {
                context.set_content_setting(
                    Some(&origin),
                    Some(&origin),
                    setting,
                    ContentSettingValues::DEFAULT,
                );
            }
        }
    }
}
