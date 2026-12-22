//! What each answer does. Refusing is always possible, and always tells the engine.

use super::memory::TrustedCertificate;
use super::{Answer, Departure, PageQuestion, PromptCommand};
use crate::core::Context;
use crate::effect::SystemRequest;
use crate::features::{downloads, passwords, permissions, tabs, windows};
use crate::ports::engine::{CertificateSummary, DialogKind, EngineRequest, RequestId};
use solstice_domain::ids::TabId;
use solstice_domain::permissions::{PermissionDecision, PermissionKind};

pub(super) fn give(ctx: &mut Context<'_>, tab: TabId, question: PageQuestion, answer: Answer) {
    let agreed = answer.is_positive();
    match question {
        PageQuestion::Permission {
            request,
            origin,
            permissions,
        } => {
            remember(ctx, tab, &origin, &permissions, &answer);
            let allow = agreed;
            ctx.engine(EngineRequest::AnswerPermission { request, allow });
        }
        PageQuestion::Authentication { request, .. } => {
            let credentials = match answer {
                Answer::Login { username, password } => Some((username, password)),
                _ => None,
            };
            ctx.engine(EngineRequest::AnswerAuthentication {
                request,
                credentials,
            });
        }
        PageQuestion::Certificate {
            request,
            url,
            certificate,
            ..
        } => {
            let proceed = agreed;
            ctx.engine(EngineRequest::AnswerCertificate { request, proceed });
            if agreed {
                trust(ctx, tab, &url, certificate.as_ref());
            }
        }
        PageQuestion::LeavePage { request, departure } => {
            leave_page(ctx, tab, request, departure, agreed);
        }
        PageQuestion::Dialog {
            request,
            kind,
            default_text,
            ..
        } => dialog(ctx, tab, request, kind, default_text, answer),
        PageQuestion::SavePassword {
            origin,
            username,
            password,
            ..
        } => match answer {
            Answer::RefuseAlways => passwords::never_save(ctx, tab, &origin),
            _ if agreed => passwords::save(ctx, tab, origin, username, password),
            _ => {}
        },
        PageQuestion::OpenApplication { url, origin } => {
            application(ctx, tab, url, origin.as_deref(), &answer);
        }
        PageQuestion::DangerousDownload { download, .. } if agreed => {
            downloads::accept(ctx, download);
        }
        PageQuestion::DangerousDownload { download, .. } => downloads::refuse(ctx, download),
    }
}

fn leave_page(
    ctx: &mut Context<'_>,
    tab: TabId,
    request: RequestId,
    departure: Departure,
    leave: bool,
) {
    match departure {
        Departure::Window | Departure::Browser if leave => windows::give_up(ctx, tab, request),
        _ => {
            ctx.engine(EngineRequest::AnswerLeavePage { request, leave });
            if leave {
                windows::go_on(ctx);
            } else {
                tabs::keep(ctx, tab);
            }
        }
    }
    // A question also loses its object when its page is gone, which is no reason to stay.
    if !leave && departure != Departure::Elsewhere && ctx.state.page(tab).is_some() {
        windows::stay(ctx);
    }
}

fn dialog(
    ctx: &mut Context<'_>,
    tab: TabId,
    request: RequestId,
    kind: DialogKind,
    proposed: String,
    answer: Answer,
) {
    if answer.is_for_good() {
        ctx.state.prompt_memory.silence(tab);
    }
    let accept = answer.is_positive();
    let text = match answer {
        Answer::Text(text) => Some(text),
        _ => (accept && kind == DialogKind::Prompt).then_some(proposed),
    };
    ctx.engine(EngineRequest::AnswerDialog {
        request,
        accept,
        text,
    });
}

fn application(
    ctx: &mut Context<'_>,
    tab: TabId,
    url: String,
    origin: Option<&str>,
    answer: &Answer,
) {
    if let Some(origin) = origin {
        remember(ctx, tab, origin, &[PermissionKind::OpenExternalApp], answer);
    }
    if answer.is_positive() {
        ctx.system(SystemRequest::OpenAddress(url));
    }
}

impl Answer {
    const fn is_positive(&self) -> bool {
        !matches!(self, Self::Refuse | Self::RefuseAlways)
    }

    const fn is_for_good(&self) -> bool {
        matches!(self, Self::AcceptAlways | Self::RefuseAlways)
    }
}

/// Keeps an answer given for good, for the permissions that allow it.
fn remember(
    ctx: &mut Context<'_>,
    tab: TabId,
    origin: &str,
    asked: &[PermissionKind],
    answer: &Answer,
) {
    if !answer.is_for_good() {
        return;
    }
    let decision = if answer.is_positive() {
        PermissionDecision::Allow
    } else {
        PermissionDecision::Deny
    };
    let kinds = asked.iter().filter(|kind| kind.can_be_remembered());
    for permission in kinds {
        permissions::remember(ctx, tab, origin, *permission, decision);
    }
}

/// Until the browser closes. The same question may be waiting in other tabs.
fn trust(ctx: &mut Context<'_>, tab: TabId, url: &str, certificate: Option<&CertificateSummary>) {
    let page = ctx.state.page(tab);
    let Some(certificate) =
        page.and_then(|page| TrustedCertificate::new(page.storage, url, certificate))
    else {
        return;
    };
    let same: Vec<_> = ctx
        .state
        .prompts
        .iter()
        .filter(|prompt| {
            let PageQuestion::Certificate {
                url,
                certificate: asked,
                ..
            } = &prompt.question
            else {
                return false;
            };
            ctx.state.page(prompt.tab).is_some_and(|page| {
                let asked = TrustedCertificate::new(page.storage, url, asked.as_ref());
                asked.as_ref() == Some(&certificate)
            })
        })
        .map(|prompt| prompt.id)
        .collect();
    ctx.state.prompt_memory.trust(certificate);
    for prompt in same {
        let answer = Answer::Accept;
        super::handle(ctx, PromptCommand { prompt, answer });
    }
}
