//! Questions a page asks the user. Each one belongs to a tab and is shown over it; questions of
//! a tab in the background wait.

use crate::core::Context;
use crate::ports::engine::EngineEvent;
use crate::ports::engine::{CertificateSummary, DialogKind, RequestId, Secret};
use crate::reply::Reply;
use solstice_domain::ids::{DownloadId, PromptId, TabId};
use solstice_domain::permissions::PermissionKind;

#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub id: PromptId,
    pub tab: TabId,
    pub question: PageQuestion,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PageQuestion {
    Permission {
        request: RequestId,
        origin: String,
        permissions: Vec<PermissionKind>,
    },
    Authentication {
        request: RequestId,
        host: String,
        realm: String,
        proxy: bool,
    },
    Certificate {
        request: RequestId,
        url: String,
        /// Such as `ERR_CERT_DATE_INVALID`.
        name: String,
        certificate: Option<CertificateSummary>,
    },
    LeavePage {
        request: RequestId,
        /// The tab closes when the user agrees, instead of going elsewhere.
        closing: bool,
    },
    Dialog {
        request: RequestId,
        kind: DialogKind,
        origin: String,
        message: String,
        default_text: String,
    },
    SavePassword {
        origin: String,
        username: String,
        password: Secret,
        /// The account is known and its password changed.
        update: bool,
    },
    OpenApplication {
        url: String,
    },
    DangerousDownload {
        download: DownloadId,
        file_name: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptCommand {
    pub prompt: PromptId,
    pub answer: Answer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The positive answer: allow, sign in, proceed, leave, OK, save, open, keep.
    Accept,
    /// The positive answer, remembered for next time.
    AcceptAlways,
    Refuse,
    /// The negative answer, remembered: never ask again.
    RefuseAlways,
    /// The text of a `prompt()` dialog.
    Text(String),
    Login {
        username: String,
        password: Secret,
    },
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: PromptCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    let _ = (ctx, fact);
}

pub(crate) fn on_files(ctx: &mut Context<'_>, request: RequestId, reply: Reply) {
    let _ = (ctx, request, reply);
}
