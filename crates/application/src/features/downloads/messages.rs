//! What the user hears about their files, inside the browser and outside of it.

use super::DownloadCommand;
use crate::asks::Purpose;
use crate::command::Command;
use crate::core::Context;
use crate::effect::{Effect, SystemRequest, WindowRequest};
use crate::features::tabs;
use crate::features::toasts::{self, Message, Offer};
use crate::internal_page::{InternalPage, LibrarySection};
use crate::ports::system::Notification;
use crate::ports::vocabulary::Text;
use crate::state::WindowKind;
use solstice_domain::ids::{DownloadId, WindowId};
use solstice_domain::library::Download;

pub(super) fn started(ctx: &mut Context<'_>, download: DownloadId, file_name: String) {
    let show = crate::features::library::LibraryCommand::Open(LibrarySection::Downloads);
    let offer = (Offer::Show, show.into());
    say(ctx, download, Message::DownloadStarted { file_name }, offer);
}

pub(super) fn finished(ctx: &mut Context<'_>, download: &Download) {
    let file_name = download.file_name.clone();
    let offer = (Offer::Open, DownloadCommand::Open(download.id).into());
    say(
        ctx,
        download.id,
        Message::DownloadFinished { file_name },
        offer,
    );
    notify(ctx, download, &Text::DownloadFinished);
}

pub(super) fn failed(ctx: &mut Context<'_>, download: &Download) {
    let file_name = download.file_name.clone();
    let offer = (Offer::Retry, DownloadCommand::Retry(download.id).into());
    say(
        ctx,
        download.id,
        Message::DownloadFailed { file_name },
        offer,
    );
    notify(ctx, download, &Text::DownloadFailed);
}

/// Whoever cancels a file knows it: its start is no longer worth reading, and nothing replaces it.
pub(super) fn cancelled(ctx: &mut Context<'_>, download: &Download) {
    for window in ctx.state.windows.values_mut() {
        window
            .toasts
            .retain(|toast| subject(&toast.message) != Some(&download.file_name));
    }
}

/// Speaks in the window used last among those that share the privacy of the file.
fn say(ctx: &mut Context<'_>, download: DownloadId, message: Message, offer: (Offer, Command)) {
    let private = ctx.state.transfers.is_private(download);
    let Some(window) = last_window(ctx, |kind| (kind == WindowKind::Private) == private) else {
        return;
    };
    let current = std::mem::replace(&mut ctx.window, window);
    if let Some(window) = ctx.window_mut() {
        // "Started" is no longer worth reading once the file is there.
        let name = subject(&message);
        window
            .toasts
            .retain(|toast| subject(&toast.message) != name);
    }
    toasts::show(ctx, message, Some(offer));
    ctx.window = current;
}

/// The file a message is about.
fn subject(message: &Message) -> Option<&str> {
    match message {
        Message::DownloadStarted { file_name }
        | Message::DownloadFinished { file_name }
        | Message::DownloadFailed { file_name } => Some(file_name),
        _ => None,
    }
}

/// Reaches a user who is looking at something else than the browser.
fn notify(ctx: &mut Context<'_>, download: &Download, title: &Text) {
    if ctx.state.windows.values().any(|window| window.focused) {
        return;
    }
    // Notifications stay in the history of the system: the name of a private file must not.
    let body = if ctx.state.transfers.is_private(download.id) {
        String::new()
    } else {
        download.file_name.clone()
    };
    let title = ctx.text(title);
    let ask = ctx.ask(Purpose::DownloadNotification(download.id));
    let notification = Notification { title, body };
    ctx.system(SystemRequest::Notify { ask, notification });
}

/// Brings the list of downloads to the front.
pub(super) fn show_list(ctx: &mut Context<'_>) {
    if let Some(window) = last_window(ctx, |kind| kind != WindowKind::Mini) {
        ctx.window = window;
        ctx.effect(Effect::Window(window, WindowRequest::Focus));
        tabs::show_internal(ctx, InternalPage::Library(LibrarySection::Downloads));
    }
}

fn last_window(ctx: &Context<'_>, suits: impl Fn(WindowKind) -> bool) -> Option<WindowId> {
    let known = |id: &WindowId| ctx.state.window(*id).is_some_and(|it| suits(it.kind));
    ctx.state.focus_order.iter().copied().find(known)
}
