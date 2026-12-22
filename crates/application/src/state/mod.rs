//! Everything the browser knows. The interface reads it; only the core changes it.

mod live_page;
mod placement;
mod session;
mod window;

pub(crate) use live_page::Arrival;
pub use live_page::LivePage;
pub use placement::Placement;
pub use session::{SavedWindow, Session};
pub use window::{Confirmation, Overlay, Question, Window, WindowKind};

use crate::asks::Asks;
use crate::features::boards::BoardSession;
use crate::features::downloads::Transfers;
use crate::features::folders::{Attempt, FeedStatus};
use crate::features::import::{Import, WelcomeStep};
use crate::features::library::Library;
use crate::features::media::MiniPlayer;
use crate::features::passwords::Vault;
use crate::features::prompts::{Prompt, PromptMemory};
use crate::features::settings::SettingsForm;
use crate::features::tweaks::TweakImport;
use crate::features::windows::Leaving;
use crate::internal_page::InternalPage;
use crate::ports::system::{DefaultBrowser, SystemPreferences};
use crate::ports::vocabulary::Language;
use crate::tracked::{Tracked, TrackedMap};
use solstice_domain::credentials::NeverSave;
use solstice_domain::ids::{BoardId, FolderId, IdSequence, ItemId, ProfileId, TabId, WindowId};
use solstice_domain::library::Download;
use solstice_domain::page::{DEFAULT_ZOOM, Zooms};
use solstice_domain::permissions::Grants;
use solstice_domain::routing::RoutingRule;
use solstice_domain::settings::Settings;
use solstice_domain::shortcuts::{Keymap, Platform};
use solstice_domain::theme::{Palette, Scheme};
use solstice_domain::time::Timestamp;
use solstice_domain::tweaks::Tweak;
use solstice_domain::workspace::{Split, Workspace};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// What never changes while the browser runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Environment {
    pub platform: Platform,
    /// To understand `~/notes.html` in the command bar.
    pub home: Option<PathBuf>,
    /// Where files go when the user chose nothing.
    pub downloads: PathBuf,
    pub version: String,
    /// That of Chromium, as people know it: `158.0.8127.108`.
    pub engine_version: String,
}

#[derive(Debug)]
pub struct State {
    pub environment: Environment,
    // Saved.
    pub workspace: Tracked<Workspace>,
    pub settings: Tracked<Settings>,
    pub tweaks: Tracked<Vec<Tweak>>,
    pub rules: Tracked<Vec<RoutingRule>>,
    pub grants: Tracked<Grants>,
    pub never_save: Tracked<NeverSave>,
    /// Those of private windows are not saved.
    pub zooms: Tracked<Zooms>,
    /// Newest first.
    pub downloads: Tracked<Vec<Download>>,
    pub boards: TrackedMap<BoardId, BoardSession>,
    // Alive.
    /// The tabs of private windows; forgotten when the last one closes.
    pub private: Option<Workspace>,
    /// Sites whose protection was lifted from a private window: written nowhere, and forgotten
    /// with the last of these windows.
    pub(crate) private_exceptions: Vec<String>,
    pub pages: BTreeMap<TabId, LivePage>,
    pub windows: BTreeMap<WindowId, Window>,
    /// The window used last comes first.
    pub focus_order: Vec<WindowId>,
    pub prompts: Vec<Prompt>,
    pub mini_player: Option<MiniPlayer>,
    pub transfers: Transfers,
    pub feeds: BTreeMap<FolderId, FeedStatus>,
    /// When to ask each feed again.
    pub(crate) feed_attempts: BTreeMap<FolderId, Attempt>,
    pub library: Library,
    pub vault: Vault,
    pub settings_form: SettingsForm,
    pub tweak_import: Option<TweakImport>,
    pub import: Import,
    pub welcome: WelcomeStep,
    pub system: SystemPreferences,
    pub default_browser: DefaultBrowser,
    /// Derived from the settings.
    pub keymap: Keymap,
    pub(crate) prompt_memory: PromptMemory,
    /// The browser, or its last window, ends as soon as the pages agree.
    pub(crate) leaving: Option<Leaving>,
    /// When the filter lists were last asked for.
    pub(crate) filters_asked_at: Option<Timestamp>,
    pub(crate) ids: IdSequence,
    pub(crate) asks: Asks,
}

impl State {
    pub fn window(&self, id: WindowId) -> Option<&Window> {
        self.windows.get(&id)
    }

    /// The window used last.
    pub fn front_window(&self) -> Option<WindowId> {
        self.focus_order.first().copied()
    }

    /// The tabs a window shows: those of the user, or the private ones.
    pub fn workspace_of(&self, window: &Window) -> &Workspace {
        match (&self.private, window.kind) {
            (Some(private), WindowKind::Private) => private,
            _ => &self.workspace,
        }
    }

    /// The workspace that holds a tab. Previews and pages of mini windows belong to none.
    pub fn workspace_with(&self, tab: TabId) -> Option<&Workspace> {
        [Some(&*self.workspace), self.private.as_ref()]
            .into_iter()
            .flatten()
            .find(|workspace| workspace.tab(tab).is_some())
    }

    /// The live page of a tab; `None` when it is not loaded, or is a page of the browser itself.
    pub fn page(&self, tab: TabId) -> Option<&LivePage> {
        self.pages.get(&tab)
    }

    /// How large the page of a tab is shown, like all those of its site.
    pub fn zoom(&self, tab: TabId) -> f64 {
        self.page(tab).map_or(DEFAULT_ZOOM, |live| {
            self.zooms.factor(live.storage.profile(), &live.page.url)
        })
    }

    /// The address a tab shows, loaded or not.
    pub fn address(&self, tab: TabId) -> Option<&str> {
        self.pages
            .get(&tab)
            .map(|page| page.page.url.as_str())
            .or_else(|| Some(self.workspace_with(tab)?.tab(tab)?.url.as_str()))
    }

    pub fn internal_page(&self, tab: TabId) -> Option<InternalPage> {
        InternalPage::parse(&self.workspace_with(tab)?.tab(tab)?.url)
    }

    /// Whether a page of the browser is on screen, in any window.
    pub fn shows(&self, page: InternalPage) -> bool {
        let mut shown = self
            .windows
            .values()
            .flat_map(|window| self.active_panes(window));
        shown.any(|tab| self.internal_page(tab) == Some(page))
    }

    /// The tab with the attention of the user in a window: the focused pane of a split, or the
    /// page of a mini window. Previews float above it.
    pub fn active_tab(&self, window: &Window) -> Option<TabId> {
        match window.kind {
            WindowKind::Mini => window.mini_tab,
            WindowKind::Main | WindowKind::Private => {
                let tab = window.active.get(&window.space).copied()?;
                self.workspace_of(window).tab(tab).map(|_| tab)
            }
        }
    }

    /// The page the user looks at, which orders about "the page" are for: a preview hides the tab
    /// it floats over.
    pub fn seen_tab(&self, window: &Window) -> Option<TabId> {
        let preview = window.preview.map(|preview| preview.tab);
        preview.or_else(|| self.active_tab(window))
    }

    /// The row on screen: a tab, or the split that holds it.
    pub fn active_item(&self, window: &Window) -> Option<ItemId> {
        let tab = self.active_tab(window)?;
        Some(match window.kind {
            WindowKind::Mini => tab.into(),
            _ => self.workspace_of(window).row_of(tab),
        })
    }

    pub fn active_split(&self, window: &Window) -> Option<&Split> {
        let tab = self.active_tab(window)?;
        self.workspace_of(window).split_of(tab)
    }

    /// The tabs side by side in a window; one when there is no split.
    pub fn active_panes(&self, window: &Window) -> Vec<TabId> {
        match (self.active_split(window), self.active_tab(window)) {
            (Some(split), _) => split.panes.clone(),
            (None, tab) => tab.into_iter().collect(),
        }
    }

    pub fn active_profile(&self, window: &Window) -> Option<ProfileId> {
        let space = self.workspace_of(window).space(window.space)?;
        Some(space.profile)
    }

    /// The sites where trackers are let through, those of private windows included.
    pub fn tracker_exceptions(&self) -> impl Iterator<Item = &String> {
        let saved = self.settings.tracker_exceptions.iter();
        saved.chain(&self.private_exceptions)
    }

    /// The question a window has to show about a page on screen: the first of those that wait.
    pub fn prompt_for(&self, tab: TabId) -> Option<&Prompt> {
        self.prompts.iter().find(|prompt| prompt.tab == tab)
    }

    pub fn language(&self) -> Language {
        Language::choose(self.settings.language, &self.system.locale)
    }

    pub fn reduced_motion(&self) -> bool {
        self.settings.reduce_motion || self.system.reduced_motion
    }

    /// Light or dark, before a space has its say.
    pub fn scheme(&self) -> Scheme {
        let system = if self.system.dark {
            Scheme::Dark
        } else {
            Scheme::Light
        };
        self.settings.appearance.scheme(system)
    }

    /// The colours of a space. The one being edited shows its draft.
    pub fn palette(&self, window: &Window) -> Palette {
        if let Some(Overlay::SpaceEditor(draft)) = &window.overlay {
            return Palette::new(&draft.theme, self.scheme());
        }
        self.workspace_of(window).space(window.space).map_or_else(
            || {
                Palette::new(
                    &solstice_domain::theme::SpaceTheme::default(),
                    self.scheme(),
                )
            },
            |space| Palette::new(&space.theme, self.scheme()),
        )
    }

    /// Whether pages of a window are asked to be dark: they follow what surrounds them.
    pub fn wants_dark_pages(&self, window: &Window) -> bool {
        self.workspace_of(window).space(window.space).map_or_else(
            || self.scheme(),
            |space| space.theme.appearance.scheme(self.scheme()),
        ) == Scheme::Dark
    }
}
