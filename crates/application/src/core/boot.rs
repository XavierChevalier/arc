use crate::asks::Asks;
use crate::features::boards::BoardSession;
use crate::features::downloads::Transfers;
use crate::features::import::{Import, WelcomeStep};
use crate::features::library::Library;
use crate::features::passwords::Vault;
use crate::features::prompts::PromptMemory;
use crate::features::settings::SettingsForm;
use crate::ports::storage::StorageError;
use crate::ports::system::{DefaultBrowser, SystemPreferences};
use crate::ports::vocabulary::{Language, Text, Vocabulary};
use crate::state::{Environment, Session, State};
use crate::tracked::{Tracked, TrackedMap};
use solstice_domain::canvas::Board;
use solstice_domain::credentials::NeverSave;
use solstice_domain::ids::IdSequence;
use solstice_domain::library::Download;
use solstice_domain::page::Zooms;
use solstice_domain::permissions::Grants;
use solstice_domain::routing::RoutingRule;
use solstice_domain::settings::Settings;
use solstice_domain::shortcuts::Keymap;
use solstice_domain::tweaks::Tweak;
use solstice_domain::workspace::Workspace;
use std::collections::BTreeMap;

/// Everything the core needs to start.
#[derive(Clone, Debug)]
pub struct Boot {
    pub environment: Environment,
    pub system: SystemPreferences,
    pub documents: Documents,
    /// A document could not be read: its previous version is used, if there is one.
    pub recovered: bool,
    /// A document had no usable version at all, and starts over.
    pub started_over: bool,
    /// Why the history of this session is only in memory, and goes with it.
    pub history_trouble: Option<StorageError>,
    /// Addresses given on the command line.
    pub addresses: Vec<String>,
}

/// What was saved. `None` and empty lists at the first launch.
#[derive(Clone, Debug, Default)]
pub struct Documents {
    pub workspace: Option<Workspace>,
    pub settings: Settings,
    pub tweaks: Vec<Tweak>,
    pub rules: Vec<RoutingRule>,
    pub grants: Grants,
    pub never_save: NeverSave,
    pub zooms: Zooms,
    pub downloads: Vec<Download>,
    pub session: Session,
    pub boards: Vec<Board>,
}

pub(super) fn state(boot: &Boot, words: &dyn Vocabulary) -> State {
    let documents = boot.documents.clone();
    let mut ids = IdSequence::default();
    skip_used(&mut ids, &documents);
    let is_first = documents.workspace.is_none();
    let language = Language::choose(documents.settings.language, &boot.system.locale);
    let mut workspace = Tracked::new(documents.workspace.unwrap_or_else(|| {
        // Numbered as at the first launch: when the workspace was lost, the passwords, the history
        // and the cookies of its first profile are found again.
        let workspace = Workspace::new_default(
            &mut IdSequence::default(),
            &words.text(language, &Text::DefaultProfile),
            &words.text(language, &Text::DefaultSpace),
        );
        workspace.reserve_ids(&mut ids);
        workspace
    }));
    if is_first {
        // Counts as a change, so that it gets written.
        let _ = &mut *workspace;
    }
    State {
        keymap: Keymap::new(
            boot.environment.platform,
            &documents.settings.shortcut_overrides,
        ),
        environment: boot.environment.clone(),
        workspace,
        settings: Tracked::new(documents.settings),
        tweaks: Tracked::new(documents.tweaks),
        rules: Tracked::new(documents.rules),
        grants: Tracked::new(documents.grants),
        never_save: Tracked::new(documents.never_save),
        zooms: Tracked::new(documents.zooms),
        downloads: Tracked::new(documents.downloads),
        boards: TrackedMap::new(
            documents
                .boards
                .into_iter()
                .map(|board| (board.id, BoardSession::new(board))),
        ),
        private: None,
        private_exceptions: Vec::new(),
        pages: BTreeMap::new(),
        windows: BTreeMap::new(),
        focus_order: Vec::new(),
        prompts: Vec::new(),
        mini_player: None,
        transfers: Transfers::default(),
        feeds: BTreeMap::new(),
        feed_attempts: BTreeMap::new(),
        library: Library::default(),
        vault: Vault::default(),
        settings_form: SettingsForm::default(),
        tweak_import: None,
        import: Import::default(),
        welcome: if documents.session.welcomed {
            WelcomeStep::Ready
        } else {
            WelcomeStep::Hello
        },
        system: boot.system.clone(),
        default_browser: DefaultBrowser::Unknown,
        prompt_memory: PromptMemory::default(),
        leaving: None,
        filters_asked_at: None,
        ids,
        asks: Asks::default(),
    }
}

/// New things must not take the identifier of a saved one.
fn skip_used(ids: &mut IdSequence, documents: &Documents) {
    if let Some(workspace) = &documents.workspace {
        workspace.reserve_ids(ids);
    }
    let used = [
        documents.tweaks.iter().map(|tweak| tweak.id.0).max(),
        documents.rules.iter().map(|rule| rule.id.0).max(),
        documents
            .downloads
            .iter()
            .map(|download| download.id.0)
            .max(),
        documents.boards.iter().map(|board| board.id.0).max(),
    ];
    for raw in used.into_iter().flatten() {
        ids.skip_past(raw);
    }
}
