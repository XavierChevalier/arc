//! Orders about one page.

use crate::devtools::Slot;
use crate::locks::lock;
use crate::mapping::address::{devtools_address, user_may_open};
use crate::page::{Life, Page, Role};
use crate::questions::{Question, Topic};
use crate::strings::int;
use cef::{
    CefString, Frame, ImplAuthCallback, ImplBrowser, ImplBrowserHost, ImplCallback, ImplFrame,
    ImplJsdialogCallback,
};
use solstice_application::ports::engine::{EditCommand, EngineEvent, EngineRequest, RequestId};
use solstice_domain::ids::TabId;
use solstice_domain::page::Disposition;
use std::sync::Arc;

/// The page an order is about, for orders about a page.
pub(crate) fn target(request: &EngineRequest) -> Option<TabId> {
    use EngineRequest as R;
    match request {
        R::Open { tab, .. }
        | R::Close { tab }
        | R::Navigate { tab, .. }
        | R::Back { tab }
        | R::Forward { tab }
        | R::Reload { tab, .. }
        | R::Stop { tab }
        | R::SetVisible { tab, .. }
        | R::Resize { tab, .. }
        | R::Focus { tab, .. }
        | R::SetZoom { tab, .. }
        | R::SetMuted { tab, .. }
        | R::SetColorScheme { tab, .. }
        | R::KeepOnSite { tab, .. }
        | R::IsolateVideo { tab, .. }
        | R::Find { tab, .. }
        | R::StopFinding { tab }
        | R::Print { tab }
        | R::SavePdf { tab, .. }
        | R::Download { tab, .. }
        | R::ViewSource { tab }
        | R::ToggleDevTools { tab }
        | R::Capture { tab, .. }
        | R::TogglePlayback { tab }
        | R::ExitFullscreen { tab }
        | R::StartPicking { tab }
        | R::StopPicking { tab }
        | R::FillCredentials { tab, .. }
        | R::Edit { tab, .. }
        | R::ReplaceMisspelled { tab, .. } => Some(*tab),
        _ => None,
    }
}

/// Whether the order makes the page go away.
fn moves(request: &EngineRequest) -> bool {
    use EngineRequest as R;
    matches!(
        request,
        R::Navigate { .. } | R::Back { .. } | R::Forward { .. } | R::Reload { .. }
    )
}

impl Page {
    pub(crate) fn obey(self: &Arc<Self>, request: EngineRequest) {
        let Some(request) = self.present(request) else {
            return;
        };
        if self.life() == Life::Opening {
            lock(&self.waiting).push(request);
            return;
        }
        let Some(request) = self.travel(request) else {
            return;
        };
        let Some(request) = self.use_tool(request) else {
            return;
        };
        self.act(request);
    }

    /// How the page is shown. Works before the browser exists.
    fn present(self: &Arc<Self>, request: EngineRequest) -> Option<EngineRequest> {
        match request {
            EngineRequest::SetVisible { visible, .. } => self.set_visible(visible),
            EngineRequest::Resize { size, scale, .. } => self.resize(size, scale),
            EngineRequest::Focus { focused, .. } => self.set_focused(focused),
            EngineRequest::SetZoom { factor, .. } => self.set_zoom(factor),
            EngineRequest::SetMuted { muted, .. } => self.set_muted(muted),
            EngineRequest::SetColorScheme { dark, .. } => self.set_color_scheme(dark),
            EngineRequest::KeepOnSite { site, .. } => self.keep_on_site(site),
            EngineRequest::IsolateVideo { isolated, .. } => self.isolate_video(isolated),
            other => return Some(other),
        }
        None
    }

    fn travel(&self, request: EngineRequest) -> Option<EngineRequest> {
        let browser = self.browser()?;
        if moves(&request) {
            self.dismiss_dialogs();
        }
        match request {
            EngineRequest::Navigate { url, .. } => {
                if user_may_open(&url) {
                    self.navigate(&url);
                }
            }
            EngineRequest::Back { .. } => self.go(-1),
            EngineRequest::Forward { .. } => self.go(1),
            EngineRequest::Reload { ignore_cache, .. } => {
                lock(&self.visit).wish(None);
                if ignore_cache {
                    browser.reload_ignore_cache();
                } else {
                    browser.reload();
                }
            }
            EngineRequest::Stop { .. } => browser.stop_load(),
            other => return Some(other),
        }
        None
    }

    /// What works through the `DevTools` protocol.
    fn use_tool(self: &Arc<Self>, request: EngineRequest) -> Option<EngineRequest> {
        match request {
            EngineRequest::Capture { area, .. } => {
                let scale = f64::from(lock(&self.view).scale);
                self.capture(area, scale);
            }
            EngineRequest::TogglePlayback { .. } => self.toggle_playback(),
            EngineRequest::StartPicking { .. } => self.start_picking(),
            EngineRequest::StopPicking { .. } => self.stop_picking(),
            EngineRequest::FillCredentials {
                origin,
                username,
                password,
                ..
            } => {
                self.fill_login(&origin, &username, &password);
            }
            other => return Some(other),
        }
        None
    }

    fn act(self: &Arc<Self>, request: EngineRequest) {
        let Some(host) = self.host() else { return };
        match request {
            EngineRequest::Find { query, forward, .. } => {
                let query = CefString::from(query.as_str());
                // Chromium only counts the results unless it is asked to go to one; it knows by
                // itself whether the words are new.
                host.find(Some(&query), int(forward), 0, 1);
            }
            EngineRequest::StopFinding { .. } => host.stop_finding(1),
            EngineRequest::Print { .. } => self.print(),
            EngineRequest::SavePdf { path, .. } => self.save_pdf(path),
            EngineRequest::Download { url, .. } => {
                host.start_download(Some(&url.as_str().into()));
            }
            EngineRequest::ViewSource { .. } => self.view_source(),
            EngineRequest::ToggleDevTools { .. } => self.toggle_dev_tools(),
            EngineRequest::ExitFullscreen { .. } => host.exit_fullscreen(1),
            EngineRequest::Edit { command, .. } => {
                if let Some(frame) = self.browser().and_then(|browser| browser.focused_frame()) {
                    edit(&frame, command);
                }
            }
            EngineRequest::ReplaceMisspelled { word, .. } => {
                host.replace_misspelling(Some(&word.as_str().into()));
            }
            _ => {}
        }
    }

    /// A page that waits for the answer to a dialog can neither be left nor closed.
    pub(crate) fn dismiss_dialogs(&self) {
        self.shared
            .questions
            .withdraw(self.key, |topic| topic == Topic::Dialog);
    }

    fn view_source(&self) {
        let address = lock(&self.visit).address().to_owned();
        let shown = address.starts_with("http") || address.starts_with("file:");
        if shown {
            let url = format!("view-source:{address}");
            self.open_for_user(url, Disposition::NewTab);
        }
    }

    fn toggle_dev_tools(&self) {
        if self.role != Role::Content {
            return;
        }
        match (self.inspector(), self.tab()) {
            (Some(tools), _) => tools.close_now(),
            (None, Some(tab)) => {
                self.open_for_user(devtools_address(tab.0), Disposition::Split);
            }
            (None, None) => {}
        }
    }

    fn open_for_user(&self, url: String, disposition: Disposition) {
        let user_gesture = true;
        self.report(move |opener| EngineEvent::OpenRequested {
            opener,
            url,
            disposition,
            user_gesture,
        });
    }

    pub(crate) fn injections_changed(self: &Arc<Self>) {
        self.refresh_script(Slot::Tweaks);
    }

    pub(crate) fn policy_changed(self: &Arc<Self>) {
        self.refresh_script(Slot::PrivacySignal);
    }

    pub(crate) fn answer_leaving(&self, callback_question: Question, leave: bool) {
        if let Question::LeavePage(callback) = callback_question {
            if !leave {
                self.stay();
            }
            callback.cont(int(leave), None);
        }
    }
}

pub(crate) fn edit(frame: &Frame, command: EditCommand) {
    match command {
        EditCommand::Undo => frame.undo(),
        EditCommand::Redo => frame.redo(),
        EditCommand::Cut => frame.cut(),
        EditCommand::Copy => frame.copy(),
        EditCommand::Paste => frame.paste(),
        EditCommand::PasteAsPlainText => frame.paste_and_match_style(),
        EditCommand::Delete => frame.del(),
        EditCommand::SelectAll => frame.select_all(),
    }
}

/// Answers that need nothing from the page.
pub(crate) fn answer(shared: &crate::page::Shared, request: EngineRequest) {
    let take = |request: RequestId, topic| shared.questions.take(request, topic).map(|(_, q)| q);
    match request {
        EngineRequest::AnswerAuthentication {
            request,
            credentials,
        } => {
            if let Some(Question::Authentication(callback)) = take(request, Topic::Authentication) {
                match credentials {
                    Some((name, password)) => {
                        callback.cont(Some(&name.as_str().into()), Some(&password.reveal().into()));
                    }
                    None => callback.cancel(),
                }
            }
        }
        EngineRequest::AnswerCertificate { request, proceed } => {
            if let Some(Question::Certificate(callback)) = take(request, Topic::Certificate) {
                if proceed {
                    callback.cont();
                } else {
                    callback.cancel();
                }
            }
        }
        EngineRequest::AnswerDialog {
            request,
            accept,
            text,
        } => {
            if let Some(Question::Dialog(callback)) = take(request, Topic::Dialog) {
                callback.cont(int(accept), text.map(|text| text.as_str().into()).as_ref());
            }
        }
        _ => {}
    }
}
