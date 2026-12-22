//! Sends events to the features.

use super::{Boot, Context};
use crate::asks::{AskId, Purpose};
use crate::command::Command;
use crate::effect::{Effect, SystemRequest, VaultRequest};
use crate::event::{Event, StorageEvent};
use crate::features::toasts::{Message, Problem};
use crate::features::{
    actions, boards, browsing, capture, command_bar, downloads, find, folders, import, library,
    media, passwords, permissions, preview, prompts, routing, settings, sidebar, spaces, splits,
    switcher, tabs, toasts, tweaks, windows,
};
use crate::ports::engine::EngineEvent;
use crate::ports::system::SystemEvent;
use crate::reply::Reply;
use crate::state::Overlay;

pub(super) fn started(ctx: &mut Context<'_>, boot: Boot) {
    let before = windows::Before::new(ctx.state);
    windows::restore(ctx, &boot.documents.session);
    if boot.documents.workspace.is_none() && !boot.documents.session.welcomed {
        import::show_welcome(ctx);
    }
    ctx.effect(Effect::Vault(VaultRequest::Refresh));
    ctx.system(SystemRequest::CheckDefaultBrowser);
    tell_what_was_lost(ctx, &boot);
    if !boot.addresses.is_empty() {
        routing::receive(ctx, boot.addresses);
    }
    downloads::started(ctx);
    if !boot.recovered {
        boards::clean_images(ctx);
    }
    tick(ctx);
    before.settle(ctx);
    settle(ctx);
}

fn tell_what_was_lost(ctx: &mut Context<'_>, boot: &Boot) {
    let documents = match (boot.started_over, boot.recovered) {
        (true, _) => Some(Problem::StartedOver),
        (false, true) => Some(Problem::Recovered),
        (false, false) => None,
    };
    let history = boot.history_trouble.clone().map(Problem::HistoryNotKept);
    for problem in documents.into_iter().chain(history) {
        ctx.say(Message::Problem(problem));
    }
}

pub(super) fn event(ctx: &mut Context<'_>, event: Event) {
    let before = windows::Before::new(ctx.state);
    match event {
        Event::Command(_, order) => command(ctx, order),
        Event::Engine(fact) => engine(ctx, &fact),
        Event::System(fact) => system(ctx, fact),
        Event::Storage(fact) => storage(ctx, fact),
        Event::Window(_, fact) => windows::on_event(ctx, fact),
        Event::Tick => tick(ctx),
    }
    before.settle(ctx);
    settle(ctx);
}

/// What follows from what is on screen, however it came there, and what lost its reason to be:
/// questions of a page that closed, a password whose list left the screen, files of a private
/// window.
fn settle(ctx: &mut Context<'_>) {
    sidebar::settle(ctx);
    library::settle(ctx);
    prompts::settle(ctx);
    passwords::settle(ctx);
    downloads::settle(ctx);
    settings::settle(ctx);
    import::settle(ctx);
}

pub(super) fn command(ctx: &mut Context<'_>, command: Command) {
    sidebar::notice(ctx, &command);
    match command {
        Command::Action(id) => actions::run(ctx, id),
        Command::Tab(command) => tabs::handle(ctx, command),
        Command::Page(tab, command) => browsing::handle(ctx, tab, command),
        Command::Space(command) => spaces::handle(ctx, command),
        Command::Profile(command) => spaces::handle_profile(ctx, command),
        Command::Folder(command) => folders::handle(ctx, command),
        Command::Split(command) => splits::handle(ctx, command),
        Command::CommandBar(command) => command_bar::handle(ctx, command),
        Command::Find(command) => find::handle(ctx, command),
        Command::Preview(command) => preview::handle(ctx, command),
        Command::MiniPlayer(command) => media::handle(ctx, command),
        Command::Switcher(command) => switcher::handle(ctx, command),
        Command::Sidebar(command) => sidebar::handle(ctx, command),
        Command::Window(command) => windows::handle(ctx, command),
        Command::Library(command) => library::handle(ctx, command),
        Command::History(command) => library::handle_history(ctx, command),
        Command::Download(command) => downloads::handle(ctx, command),
        Command::Settings(command) => settings::handle(ctx, command),
        Command::Routing(command) => routing::handle(ctx, command),
        Command::Tweak(command) => tweaks::handle(ctx, command),
        Command::Capture(command) => capture::handle(ctx, command),
        Command::Board(command) => boards::handle(ctx, command),
        Command::Password(command) => passwords::handle(ctx, command),
        Command::Site(command) => permissions::handle(ctx, command),
        Command::Prompt(command) => prompts::handle(ctx, command),
        Command::Import(command) => import::handle(ctx, command),
        Command::Welcome(command) => import::handle_welcome(ctx, command),
        Command::Toast(command) => toasts::handle(ctx, &command),
        Command::Confirm(agreed) => confirm(ctx, agreed),
        Command::Dismiss => windows::dismiss(ctx),
    }
}

fn confirm(ctx: &mut Context<'_>, agreed: bool) {
    let Some(window) = ctx.window_mut() else {
        return;
    };
    if !matches!(window.overlay, Some(Overlay::Confirm(_))) {
        return;
    }
    if let Some(Overlay::Confirm(confirmation)) = window.overlay.take()
        && agreed
    {
        command(ctx, confirmation.command);
    }
}

/// Every feature sees the fact and picks what concerns it. The page itself comes first, so that
/// the others find it up to date.
fn engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    if tabs::spares(ctx, fact) {
        return;
    }
    browsing::on_engine(ctx, fact);
    besides_browsing(ctx, fact);
}

/// The page that a tab had before its present one is gone: the tab itself is not concerned, only
/// what was waiting for that page.
pub(super) fn previous_page_closed(ctx: &mut Context<'_>, fact: &EngineEvent) {
    besides_browsing(ctx, fact);
}

fn besides_browsing(ctx: &mut Context<'_>, fact: &EngineEvent) {
    find::on_engine(ctx, fact);
    media::on_engine(ctx, fact);
    prompts::on_engine(ctx, fact);
    passwords::on_engine(ctx, fact);
    downloads::on_engine(ctx, fact);
    tweaks::on_engine(ctx, fact);
    capture::on_engine(ctx, fact);
}

fn system(ctx: &mut Context<'_>, fact: SystemEvent) {
    match fact {
        SystemEvent::FilesChosen { ask, paths } => reply(ctx, ask, Reply::Files(paths)),
        SystemEvent::Fetched { ask, result } => reply(ctx, ask, Reply::Fetched(result)),
        SystemEvent::NotificationClicked(ask) => reply(ctx, ask, Reply::NotificationClicked),
        SystemEvent::AddressesReceived(addresses) => {
            // Whoever sends something to the browser needs it: this is no time to end.
            windows::stay(ctx);
            routing::receive(ctx, addresses);
        }
        SystemEvent::PreferencesChanged(preferences) => ctx.state.system = preferences,
        SystemEvent::DefaultBrowserChecked(answer) => settings::on_default_browser(ctx, answer),
        SystemEvent::MenuChosen(id) => {
            if let Some(action) = solstice_domain::shortcuts::action(&id) {
                actions::run(ctx, action.id);
            }
        }
        // The keyboard is where the shell put it: it gives the command to the page or the field.
        SystemEvent::EditChosen(_) | SystemEvent::TextChosen(_) => {}
    }
}

fn storage(ctx: &mut Context<'_>, fact: StorageEvent) {
    match fact {
        StorageEvent::HistoryFound { ask, page } => reply(ctx, ask, Reply::History(page)),
        StorageEvent::HistorySuggested { ask, entries } => {
            reply(ctx, ask, Reply::Suggested(entries));
        }
        StorageEvent::PasswordRevealed {
            ask,
            credential,
            password,
        } => reply(
            ctx,
            ask,
            Reply::Password {
                credential,
                password,
            },
        ),
        StorageEvent::PasswordCompared { ask, same } => reply(ctx, ask, Reply::SamePassword(same)),
        StorageEvent::RandomBytesDrawn { ask, bytes } => {
            reply(ctx, ask, Reply::RandomBytes(bytes));
        }
        StorageEvent::DirectoryListed { ask, names } => reply(ctx, ask, Reply::Names(names)),
        StorageEvent::AssetStored { ask, name, size } => {
            reply(ctx, ask, Reply::Asset { name, size });
        }
        StorageEvent::FileRead { ask, bytes } => reply(ctx, ask, Reply::Read(bytes)),
        StorageEvent::FileWritten { ask, path } => reply(ctx, ask, Reply::Written(path)),
        StorageEvent::FileRefused { ask, reason } => reply(ctx, ask, Reply::Refused(reason)),
        StorageEvent::TextPasted { ask, text } => reply(ctx, ask, Reply::Pasted(text)),
        StorageEvent::ImagePasted { ask, png } => {
            reply(ctx, ask, png.map_or(Reply::NoPicture, Reply::Read));
        }
        StorageEvent::VaultChanged { state, credentials } => {
            passwords::changed(ctx, state, credentials);
        }
        StorageEvent::VaultRefused(error) => passwords::refused(ctx, &error),
        StorageEvent::BrowsersFound(sources) => import::found(ctx, sources),
        StorageEvent::BrowserRead { ask, data } => reply(ctx, ask, Reply::Imported(data)),
        StorageEvent::HistoryRefused(error) => library::refused(ctx, error),
        StorageEvent::NotSaved(failure) => {
            ctx.say(Message::Problem(Problem::NotSaved(failure.error)));
        }
    }
}

fn reply(ctx: &mut Context<'_>, ask: AskId, reply: Reply) {
    let Some(purpose) = ctx.state.asks.answer(ask) else {
        return;
    };
    match purpose {
        Purpose::RemoteSuggestions(window) | Purpose::HistorySuggestions(window) => {
            ctx.window = window;
            command_bar::on_reply(ctx, ask, reply);
        }
        Purpose::HistoryList => library::on_reply(ctx, reply),
        Purpose::Feed(folder) => folders::on_reply(ctx, folder, reply),
        Purpose::FeedDraft(window) => {
            ctx.window = window;
            folders::on_draft_reply(ctx, reply);
        }
        Purpose::PageFiles(request) => prompts::on_files(ctx, request, reply),
        Purpose::DownloadPlace(download) | Purpose::DownloadNotification(download) => {
            downloads::on_reply(ctx, download, reply);
        }
        Purpose::DownloadDirectory => settings::on_directory(ctx, reply),
        Purpose::PdfPlace(tab) => browsing::on_pdf_place(ctx, tab, reply),
        Purpose::PicturePlace(window) => {
            ctx.window = window;
            capture::on_reply(ctx, reply);
        }
        Purpose::BoardImage { board, origin } => boards::on_reply(ctx, board, origin, reply),
        Purpose::ImportFile | Purpose::ExportPlace => import::on_reply(ctx, &purpose, reply),
        Purpose::TweaksFromClipboard => tweaks::on_reply(ctx, reply),
        Purpose::FillPassword { .. }
        | Purpose::ShowPassword(_)
        | Purpose::CopyPassword(_)
        | Purpose::ComparePassword(_)
        | Purpose::GeneratePassword { .. } => passwords::on_reply(ctx, &purpose, reply),
    }
}

fn tick(ctx: &mut Context<'_>) {
    tabs::tick(ctx);
    folders::tick(ctx);
    permissions::tick(ctx);
    passwords::tick(ctx);
}
