//! What a page asks, and whether the user has to hear about it.

use super::memory::TrustedCertificate;
use super::{PageQuestion, ask, withdraw};
use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::SystemRequest;
use crate::features::{permissions, tabs};
use crate::ports::engine::{CertificateSummary, EngineEvent, EngineRequest, FileChoice, RequestId};
use crate::ports::system::{FileDialog, FileDialogKind, FileFilter};
use crate::ports::vocabulary::Text;
use solstice_domain::ids::TabId;
use solstice_domain::permissions::{PermissionKind, PermissionOutcome};
use solstice_domain::web_address::{Frame, NavigationVerdict, navigation_verdict};

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    match fact {
        EngineEvent::PermissionAsked { .. } | EngineEvent::ExternalProtocol { .. } => {
            permission(ctx, fact);
        }
        EngineEvent::AuthenticationAsked {
            request,
            tab,
            url,
            embedded,
            host,
            realm,
            proxy,
        } => {
            let question = PageQuestion::Authentication {
                request: *request,
                url: url.clone(),
                embedded: *embedded,
                host: host.clone(),
                realm: realm.clone(),
                proxy: *proxy,
            };
            ask(ctx, *tab, question);
        }
        EngineEvent::CertificateRejected {
            request,
            tab,
            url,
            name,
            certificate,
        } => {
            let question = PageQuestion::Certificate {
                request: *request,
                url: url.clone(),
                name: name.clone(),
                certificate: certificate.clone(),
            };
            if trusts(ctx, *tab, url, certificate.as_ref()) {
                let (request, proceed) = (*request, true);
                ctx.engine(EngineRequest::AnswerCertificate { request, proceed });
            } else {
                ask(ctx, *tab, question);
            }
        }
        EngineEvent::LeavePageAsked { request, tab } => leave_page(ctx, *request, *tab),
        EngineEvent::DialogAsked { .. } => dialog(ctx, fact),
        EngineEvent::FilesAsked {
            request,
            tab,
            choice,
            extensions,
        } => files(ctx, *request, *tab, choice, extensions),
        EngineEvent::Navigated {
            tab,
            in_page: false,
            ..
        }
        | EngineEvent::LoadFailed { tab, .. }
        | EngineEvent::Crashed { tab } => {
            ctx.state.prompt_memory.begin_document(*tab);
            withdraw(ctx, *tab, belongs_to_document);
        }
        EngineEvent::Closed { tab } => withdraw(ctx, *tab, |_| true),
        _ => {}
    }
}

/// A login usually leads to another page, and a file comes whatever the page becomes: these two
/// questions stay when the document leaves.
const fn belongs_to_document(question: &PageQuestion) -> bool {
    !matches!(
        question,
        PageQuestion::SavePassword { .. } | PageQuestion::DangerousDownload { .. }
    )
}

fn permission(ctx: &mut Context<'_>, fact: &EngineEvent) {
    match fact {
        EngineEvent::PermissionAsked {
            request,
            tab,
            origin,
            permissions,
            user_gesture,
        } => {
            let request = *request;
            let asked = permissions::Asked {
                tab: *tab,
                origin,
                user_gesture: *user_gesture,
            };
            let allow = match permissions::outcome(ctx.state, asked, permissions) {
                PermissionOutcome::Allowed => true,
                PermissionOutcome::Denied => false,
                PermissionOutcome::Ask => {
                    let question = PageQuestion::Permission {
                        request,
                        origin: origin.clone(),
                        permissions: permissions.clone(),
                    };
                    return ask(ctx, *tab, question);
                }
            };
            ctx.engine(EngineRequest::AnswerPermission { request, allow });
        }
        EngineEvent::ExternalProtocol {
            tab,
            url,
            origin,
            user_gesture,
        } => offer_application(ctx, *tab, url, origin.clone(), *user_gesture),
        _ => {}
    }
}

/// A page leads to another application, or something in it that belongs to `origin`. What nobody
/// clicked on is refused.
pub(crate) fn offer_application(
    ctx: &mut Context<'_>,
    tab: TabId,
    url: &str,
    origin: Option<String>,
    user_gesture: bool,
) {
    let Some(from) = ctx.state.address(tab) else {
        return;
    };
    if navigation_verdict(url, Some(from), Frame::Main) != NavigationVerdict::External {
        return;
    }
    let outcome = match &origin {
        Some(origin) => {
            let asked = permissions::Asked {
                tab,
                origin,
                user_gesture,
            };
            permissions::outcome(ctx.state, asked, &[PermissionKind::OpenExternalApp])
        }
        // A new tab, whose address comes from the user, or a document that belongs to no site.
        None if user_gesture => PermissionOutcome::Ask,
        None => PermissionOutcome::Denied,
    };
    let url = url.to_owned();
    match outcome {
        PermissionOutcome::Allowed => ctx.system(SystemRequest::OpenAddress(url)),
        PermissionOutcome::Ask => {
            // A second click on the same link asks nothing new.
            let question = PageQuestion::OpenApplication { url, origin };
            withdraw(ctx, tab, |pending| *pending == question);
            ask(ctx, tab, question);
        }
        PermissionOutcome::Denied => {}
    }
}

fn trusts(
    ctx: &Context<'_>,
    tab: TabId,
    url: &str,
    certificate: Option<&CertificateSummary>,
) -> bool {
    ctx.state
        .page(tab)
        .and_then(|page| TrustedCertificate::new(page.storage, url, certificate))
        .is_some_and(|certificate| ctx.state.prompt_memory.trusts(&certificate))
}

fn leave_page(ctx: &mut Context<'_>, request: RequestId, tab: TabId) {
    let closing = ctx.state.page(tab).is_some_and(|page| page.closing);
    let is_first = !ctx.state.prompts.iter().any(
        |prompt| matches!(prompt.question, PageQuestion::LeavePage { closing, .. } if closing),
    );
    ask(ctx, tab, PageQuestion::LeavePage { request, closing });
    // The user closed a tab that may be out of sight: nothing would seem to happen.
    if closing && is_first {
        tabs::activate_tab(ctx, tab);
    }
}

fn dialog(ctx: &mut Context<'_>, fact: &EngineEvent) {
    let EngineEvent::DialogAsked {
        request,
        tab,
        kind,
        origin,
        message,
        default_text,
    } = fact
    else {
        return;
    };
    if ctx.state.prompt_memory.is_silenced(*tab) {
        return ctx.engine(EngineRequest::AnswerDialog {
            request: *request,
            accept: false,
            text: None,
        });
    }
    let question = PageQuestion::Dialog {
        request: *request,
        kind: *kind,
        origin: origin.clone(),
        message: message.clone(),
        default_text: default_text.clone(),
    };
    ask(ctx, *tab, question);
}

fn files(
    ctx: &mut Context<'_>,
    request: RequestId,
    tab: TabId,
    choice: &FileChoice,
    extensions: &[String],
) {
    if ctx.state.shown_in(tab).is_none() {
        // The dialog of the system would come out of nowhere.
        let paths = Vec::new();
        return ctx.engine(EngineRequest::AnswerFiles { request, paths });
    }
    let (kind, title) = match choice {
        FileChoice::One => (FileDialogKind::OpenFile, Text::ChooseFile),
        FileChoice::Several => (FileDialogKind::OpenFiles, Text::ChooseFile),
        FileChoice::Folder => (FileDialogKind::OpenDirectory, Text::ChooseFile),
        FileChoice::Save { file_name } => {
            let file_name = file_name.clone();
            (FileDialogKind::Save { file_name }, Text::SaveFile)
        }
    };
    let dialog = FileDialog {
        kind,
        title: ctx.text(&title),
        directory: None,
        filters: filter(extensions).into_iter().collect(),
    };
    let ask = ctx.ask(Purpose::PageFiles(request));
    ctx.system(SystemRequest::ShowDialog { ask, dialog });
}

/// `None` when the page takes everything.
fn filter(extensions: &[String]) -> Option<FileFilter> {
    /// `image/*` stands for dozens of extensions.
    const NAMED: usize = 4;
    let extensions: Vec<String> = extensions
        .iter()
        .map(|extension| extension.trim_start_matches('.').to_owned())
        .filter(|extension| !extension.is_empty())
        .collect();
    let mut names: Vec<_> = extensions
        .iter()
        .take(NAMED)
        .map(|e| format!("*.{e}"))
        .collect();
    if extensions.len() > NAMED {
        names.push("…".into());
    }
    let name = names.join(", ");
    (!extensions.is_empty()).then_some(FileFilter { name, extensions })
}
