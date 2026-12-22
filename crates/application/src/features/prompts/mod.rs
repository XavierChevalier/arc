//! Questions a page asks the user. Each one belongs to a tab and is shown over it; questions of
//! a tab in the background wait.
//!
//! A question leaves the list as soon as it is answered, by the user or by the departure of the
//! page: that is what makes the engine hear one answer, never two.

mod answers;
mod arrival;
mod memory;

pub(crate) use arrival::{offer_application, on_engine};
pub(crate) use memory::PromptMemory;

use crate::core::Context;
use crate::features::permissions;
use crate::ports::engine::{CertificateSummary, DialogKind, EngineRequest, RequestId, Secret};
use crate::reply::Reply;
use solstice_domain::ids::{DownloadId, PromptId, TabId};
use solstice_domain::permissions::{PermissionKind, PermissionOutcome};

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
        /// What the server protects: the page, or something it embeds.
        url: String,
        embedded: bool,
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
        departure: Departure,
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
        /// The site that leads there, which is not always the one of the tab. Without one, no
        /// answer can be remembered.
        origin: Option<String>,
    },
    DangerousDownload {
        download: DownloadId,
        file_name: String,
    },
}

/// What happens when the user agrees to leave a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Departure {
    /// The tab goes to another page.
    Elsewhere,
    Tab,
    /// The last window closes, and the browser stays, as on macOS.
    Window,
    Browser,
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
    /// The negative answer, remembered: never ask again. For a dialog, the page shows no other one
    /// until it is left.
    RefuseAlways,
    /// The text of a `prompt()` dialog.
    Text(String),
    Login {
        username: String,
        password: Secret,
    },
}

/// Shows a question over a page, at once or when the user comes back to its tab.
pub(crate) fn ask(ctx: &mut Context<'_>, tab: TabId, question: PageQuestion) {
    let id = ctx.state.ids.allocate();
    let prompts = &mut ctx.state.prompts;
    // The user just decided to leave: behind an older question, they would think nothing happened.
    let is_urgent = matches!(question, PageQuestion::LeavePage { .. });
    let first = prompts.iter().position(|prompt| prompt.tab == tab);
    let place = first.filter(|_| is_urgent).unwrap_or(prompts.len());
    prompts.insert(place, Prompt { id, tab, question });
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: PromptCommand) {
    let PromptCommand { prompt, answer } = command;
    let mut prompts = ctx.state.prompts.iter();
    if let Some(index) = prompts.position(|asked| asked.id == prompt) {
        let asked = ctx.state.prompts.remove(index);
        answers::give(ctx, asked.tab, asked.question, answer);
    }
}

/// Refuses the questions of a page that lost their object.
pub(crate) fn withdraw(ctx: &mut Context<'_>, tab: TabId, lost: impl Fn(&PageQuestion) -> bool) {
    let pending = ctx.state.prompts.iter();
    let dropped: Vec<_> = pending
        .filter(|prompt| prompt.tab == tab && lost(&prompt.question))
        .map(|prompt| prompt.id)
        .collect();
    for prompt in dropped {
        let answer = Answer::Refuse;
        handle(ctx, PromptCommand { prompt, answer });
    }
}

/// The user chose files for a page, or closed the dialog.
pub(crate) fn on_files(ctx: &mut Context<'_>, request: RequestId, reply: Reply) {
    let paths = match reply {
        Reply::Files(paths) => paths,
        _ => Vec::new(),
    };
    ctx.engine(EngineRequest::AnswerFiles { request, paths });
}

pub(crate) fn settle(ctx: &mut Context<'_>) {
    let state = &mut *ctx.state;
    state.prompt_memory.forget_closed(&state.pages);
    let prompts = state.prompts.iter();
    let orphans: Vec<_> = prompts
        .filter(|prompt| !state.pages.contains_key(&prompt.tab))
        .map(|prompt| prompt.tab)
        .collect();
    for tab in orphans {
        withdraw(ctx, tab, |_| true);
    }
    follow_grants(ctx);
}

/// An answer for good to one page also answers the same question of the others.
fn follow_grants(ctx: &mut Context<'_>) {
    let decided: Vec<_> = ctx
        .state
        .prompts
        .iter()
        .filter_map(|prompt| {
            let PageQuestion::Permission {
                origin,
                permissions,
                ..
            } = &prompt.question
            else {
                return None;
            };
            // The gesture was checked when the question came.
            let asked = permissions::Asked {
                tab: prompt.tab,
                origin,
                user_gesture: true,
            };
            let answer = match permissions::outcome(ctx.state, asked, permissions) {
                PermissionOutcome::Allowed => Answer::Accept,
                PermissionOutcome::Denied => Answer::Refuse,
                PermissionOutcome::Ask => return None,
            };
            let prompt = prompt.id;
            Some(PromptCommand { prompt, answer })
        })
        .collect();
    for command in decided {
        handle(ctx, command);
    }
}
