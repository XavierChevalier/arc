//! Doing what the core asks.

use super::Shell;
use super::view::WindowView;
use crate::host::Host;
use solstice_application::effect::{Document, Effect, FileRequest, SystemRequest, WindowRequest};
use solstice_application::event::{StorageEvent, WindowEvent};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_application::ports::storage::{DocumentKey, Documents as _};
use solstice_application::ports::system::SystemError;
use solstice_application::{AskId, Event};
use solstice_domain::ids::{ProfileId, TabId, WindowId};
use std::path::PathBuf;

impl Shell {
    pub(super) fn perform(&mut self, host: &mut dyn Host, effect: Effect) {
        match effect {
            Effect::Engine(request) => self.order(host, request),
            Effect::Save(document) => self.save(*document),
            Effect::DeleteDocument(key) => self.documents.delete(key),
            Effect::ForgetPrevious(key) => self.documents.forget_previous(key),
            Effect::History(request) => self.records.request(request),
            Effect::Vault(request) => self.safe.request(request, self.profiles()),
            Effect::File(FileRequest::KeepAssets(_)) if self.has_unread_boards() => {}
            Effect::File(request) => self.files.request(request, self.download_folder()),
            Effect::Window(id, request) => self.change_window(host, id, request),
            Effect::System(request) => self.ask_system(host, request),
            Effect::Quit => host.quit(),
        }
    }

    /// Boards that could not be read may be repaired one day: nobody knows which images are theirs.
    fn has_unread_boards(&self) -> bool {
        self.documents.has_boards_aside().unwrap_or(true)
    }

    fn profiles(&self) -> Vec<ProfileId> {
        let profiles = self.core.state().workspace.profiles();
        profiles.iter().map(|profile| profile.id).collect()
    }

    fn download_folder(&self) -> PathBuf {
        let state = self.core.state();
        let chosen = state.settings.download_directory.clone();
        chosen.unwrap_or_else(|| state.environment.downloads.clone())
    }

    fn save(&mut self, document: Document) {
        let documents = &mut self.documents;
        match document {
            Document::Workspace(value) => documents.save(DocumentKey::Workspace, value),
            Document::Settings(value) => documents.save(DocumentKey::Settings, value),
            Document::Tweaks(value) => documents.save(DocumentKey::Tweaks, value),
            Document::RoutingRules(value) => documents.save(DocumentKey::RoutingRules, value),
            Document::Permissions(value) => documents.save(DocumentKey::Permissions, value),
            Document::NeverSavePasswords(value) => {
                documents.save(DocumentKey::NeverSavePasswords, value);
            }
            Document::Downloads(value) => documents.save(DocumentKey::Downloads, value),
            Document::Session(value) => documents.save(DocumentKey::Session, value),
            Document::Board(value) => documents.save(DocumentKey::Board(value.id), value),
            Document::Note(value) => documents.save(DocumentKey::Note(value.id), value),
        }
    }

    fn order(&mut self, host: &mut dyn Host, request: EngineRequest) {
        match request {
            EngineRequest::Open { tab, .. } => {
                self.pages.opened(tab);
                self.ask_engine(request);
                // The place of the page may have had the keyboard before the page existed, when
                // it was asleep or crashed.
                if self.focused_page == Some(tab) {
                    let focused = true;
                    self.ask_engine(EngineRequest::Focus { tab, focused });
                }
            }
            EngineRequest::Close { tab } => {
                // The core keeps the page while it may refuse to go: it stays on screen.
                if !self.core.state().pages.contains_key(&tab) {
                    self.pages.closing(tab, host.pictures());
                }
                self.ask_engine(request);
            }
            EngineRequest::SetVisible { tab, visible } => {
                self.pages.shown(tab, visible, host.pictures());
                self.ask_engine(request);
            }
            request => self.ask_engine(request),
        }
    }

    pub(super) fn ask_engine(&mut self, request: EngineRequest) {
        self.schedule.stir_engine();
        self.engine.request(request);
    }

    pub(super) fn hear_engine(&mut self, host: &mut dyn Host, event: EngineEvent) {
        match event {
            EngineEvent::Closed { tab } => self.pages.closed(tab, host.pictures()),
            EngineEvent::KeyboardReleased { tab, backwards } => {
                self.leave_page(host, tab, backwards);
            }
            _ => {}
        }
        self.dispatch(host, Event::Engine(event));
    }

    fn change_window(&mut self, host: &mut dyn Host, id: WindowId, request: WindowRequest) {
        match &request {
            WindowRequest::Open { .. } => {
                self.windows.insert(id, WindowView::new(self.fonts.clone()));
            }
            WindowRequest::Close => {
                self.windows.remove(&id);
                self.gallery.window_closed(id);
            }
            WindowRequest::StartMoving => {
                self.grip(id);
                return;
            }
            WindowRequest::MoveKeyboard(way) => {
                self.move_keyboard(host, id, *way);
                return;
            }
            WindowRequest::SetTitle(title) => {
                if let Some(view) = self.windows.get_mut(&id) {
                    view.title.clone_from(title);
                }
            }
            _ => {}
        }
        if let Err(error) = host.window(id, request) {
            tracing::error!(%error, "a window cannot be opened");
            self.failure = Some(error);
            let closed = WindowEvent::CloseRequested;
            self.events.push_back(Event::Window(id, closed));
        }
    }

    fn ask_system(&mut self, host: &mut dyn Host, request: SystemRequest) {
        let now = host.now();
        let system = host.system();
        match request {
            SystemRequest::Copy(content) => report("copy", system.clipboard.write(content)),
            SystemRequest::CopySecret(secret) => {
                report("copy", system.clipboard.write_secret(secret.reveal()));
            }
            SystemRequest::Paste { ask } => {
                let text = system.clipboard.read_text().unwrap_or_else(|error| {
                    report("paste", Err(error));
                    None
                });
                self.answer(StorageEvent::TextPasted { ask, text });
            }
            SystemRequest::PasteImage { ask } => {
                let png = system.clipboard.read_image().unwrap_or_else(|error| {
                    report("paste", Err(error));
                    None
                });
                self.answer(StorageEvent::ImagePasted { ask, png });
            }
            SystemRequest::ShowDialog { ask, dialog } => system.dialogs.show(ask, dialog),
            SystemRequest::Fetch { ask, request } => system.fetcher.fetch(ask, request),
            SystemRequest::CancelFetch(ask) => system.fetcher.cancel(ask),
            SystemRequest::OpenAddress(url) => {
                report("open an address", system.desktop.open_address(&url));
            }
            SystemRequest::OpenFile(path) => {
                report("open a file", system.desktop.open_file(&path));
            }
            SystemRequest::RevealFile(path) => {
                report("show a file", system.desktop.reveal_file(&path));
            }
            SystemRequest::PrintFile(path) => system.printer.print(path),
            SystemRequest::CheckDefaultBrowser => system.desktop.check_default_browser(),
            SystemRequest::BecomeDefaultBrowser => system.desktop.become_default_browser(),
            SystemRequest::Notify { ask, notification } => {
                system.notifier.notify(ask, notification);
            }
            SystemRequest::RefreshFilters => self.filters.refresh(now),
        }
    }

    fn answer(&mut self, event: StorageEvent) {
        self.events.push_back(Event::Storage(event));
    }

    pub(super) fn is_own(ask: AskId) -> bool {
        ask.0 > super::OWN_ASKS
    }

    /// Chromium has to paint the pages on screen again, although nothing changed in them.
    pub(super) fn repaint_pages(&mut self) {
        let shown: Vec<TabId> = self.core.state().placements().into_keys().collect();
        for tab in shown {
            for visible in [false, true] {
                self.ask_engine(EngineRequest::SetVisible { tab, visible });
            }
        }
    }
}

/// Never with the address or the path: they say what the user does.
fn report(what: &str, result: Result<(), SystemError>) {
    match result {
        Ok(()) => {}
        Err(SystemError::Refused(_)) => tracing::warn!("refused to {what}: it is not safe"),
        Err(error) => tracing::warn!(%error, "could not {what}"),
    }
}
