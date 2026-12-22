use crate::command::Command;
use crate::features::browsing::PageMenu;
use crate::features::capture::Capture;
use crate::features::command_bar::CommandBar;
use crate::features::folders::FeedEditor;
use crate::features::preview::Preview;
use crate::features::sidebar::Sidebar;
use crate::features::spaces::SpaceDraft;
use crate::features::switcher::Switcher;
use crate::features::toasts::Toast;
use crate::features::tweaks::TweakEditor;
use crate::ports::system::WindowPlacement;
use solstice_domain::geometry::Size;
use solstice_domain::ids::{SpaceId, TabId, WindowId};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowKind {
    Main,
    Private,
    /// One page outside any space.
    Mini,
}

/// Adding one to [`State::windows`](super::State::windows) opens it, removing one closes it.
#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "facts that do not depend on each other"
)]
pub struct Window {
    pub id: WindowId,
    pub kind: WindowKind,
    /// The inside, in logical pixels. Zero until the window is on screen.
    pub size: Size,
    pub scale: f32,
    pub focused: bool,
    /// Nobody can see it: behind others, minimized, on another desktop.
    pub covered: bool,
    pub placement: Option<WindowPlacement>,
    pub fullscreen: bool,
    /// The space on screen; for a mini window, the one its page would go to.
    pub space: SpaceId,
    /// The tab chosen last in each space, which may be a favourite.
    pub active: BTreeMap<SpaceId, TabId>,
    /// Tabs shown in this window, the most recent first.
    pub recent: Vec<TabId>,
    /// The page of a mini window. `None` while its command bar waits for an address.
    pub mini_tab: Option<TabId>,
    pub sidebar: Sidebar,
    pub overlay: Option<Overlay>,
    pub preview: Option<Preview>,
    pub tweak_editor: Option<TweakEditor>,
    pub page_menu: Option<PageMenu>,
    /// A page asked to cover the whole window.
    pub covering_tab: Option<TabId>,
    /// The window went full screen for that page, and comes back with it.
    pub(crate) fullscreen_for_page: bool,
    pub toasts: Vec<Toast>,
}

/// What takes the attention of the user in a window. One at a time.
#[derive(Clone, Debug, PartialEq)]
pub enum Overlay {
    CommandBar(CommandBar),
    Switcher(Switcher),
    SpaceEditor(Box<SpaceDraft>),
    FeedEditor(FeedEditor),
    /// About the site on screen: connection, permissions, protection.
    SitePanel,
    Capture(Capture),
    Confirm(Box<Confirmation>),
}

/// "Are you sure?"
#[derive(Clone, Debug, PartialEq)]
pub struct Confirmation {
    pub question: Question,
    /// Runs when the user agrees.
    pub command: Command,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    DeleteSpace {
        name: String,
        tabs: usize,
    },
    DeleteProfile {
        name: String,
    },
    DeleteFolder {
        name: String,
        tabs: usize,
    },
    ClearArchive,
    ClearData,
    DeleteBoard {
        name: String,
    },
    OpenDangerousFile {
        file_name: String,
    },
    DeletePassword {
        origin: String,
    },
    ResetPasswords,
    /// Their file cannot be opened: it leaves the place to a new one, and is not erased.
    SetPasswordsAside,
    /// Some files are still coming.
    QuitDuringDownloads {
        count: usize,
    },
}

impl Window {
    pub fn new(id: WindowId, kind: WindowKind, space: SpaceId) -> Self {
        Self {
            id,
            kind,
            size: Size::default(),
            scale: 1.0,
            focused: false,
            covered: false,
            placement: None,
            fullscreen: false,
            space,
            active: BTreeMap::new(),
            recent: Vec::new(),
            mini_tab: None,
            sidebar: Sidebar::default(),
            overlay: None,
            preview: None,
            tweak_editor: None,
            page_menu: None,
            covering_tab: None,
            fullscreen_for_page: false,
            toasts: Vec::new(),
        }
    }

    pub const fn command_bar(&self) -> Option<&CommandBar> {
        match &self.overlay {
            Some(Overlay::CommandBar(bar)) => Some(bar),
            _ => None,
        }
    }

    pub const fn switcher(&self) -> Option<&Switcher> {
        match &self.overlay {
            Some(Overlay::Switcher(switcher)) => Some(switcher),
            _ => None,
        }
    }

    pub const fn capture(&self) -> Option<&Capture> {
        match &self.overlay {
            Some(Overlay::Capture(capture)) => Some(capture),
            _ => None,
        }
    }
}
