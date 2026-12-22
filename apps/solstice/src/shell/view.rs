//! What the loop remembers about a window.

use super::access::Audience;
use super::areas::Area;
use solstice_application::Command;
use solstice_domain::ids::TabId;
use solstice_ui::accesskit::TreeUpdate;
use solstice_ui::geometry::Point;
use solstice_ui::input::{Cursor, Modifiers};
use solstice_ui::scene::Scene;
use solstice_ui::{Fonts, SurfacePlacement, TextInputArea, Time, Ui, Wake};

/// How long to wait when the system has nothing to draw on.
const PATIENCE: f64 = 100.0;

#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one independent reason to draw or not"
)]
pub(super) struct WindowView {
    pub(super) ui: Ui<Command>,
    pub(super) title: String,
    /// The last picture made by the toolkit, without the drop-downs of pages.
    pub(super) scene: Scene,
    /// The state changed since the picture was made.
    pub(super) is_old: bool,
    /// The picture, or a page in it, is not on screen yet.
    pub(super) is_unpainted: bool,
    /// When the picture will be out of date by itself.
    pub(super) wake: Wake,
    /// When to try again, after the system had nothing to draw on.
    pub(super) postponed: Option<Time>,
    /// Nobody can see the window.
    pub(super) is_covered: bool,
    pub(super) frame_requested: bool,
    pub(super) surfaces: Vec<SurfacePlacement>,
    pub(super) text_input: Option<TextInputArea>,
    pub(super) cursor: Cursor,
    pub(super) pointer: Option<Point>,
    /// The pointer moved since the toolkit was told.
    pub(super) has_moved: bool,
    pub(super) buttons_held: u8,
    /// Where the pointer holds the window, until it moves it or lets it go.
    pub(super) grip: Option<Point>,
    /// The modifiers held since the switcher of tabs was opened.
    pub(super) switching: Option<Modifiers>,
    /// The page the user is on, as of the last time the window had the keyboard.
    pub(super) subject: Option<TabId>,
    /// The page the keyboard was offered to, until something takes it.
    pub(super) offered: Option<TabId>,
    /// A part of the window that takes the keyboard as soon as it is there.
    pub(super) awaited: Option<Area>,
    /// What the core knows.
    pub(super) reported_focus: Option<TabId>,
    /// What the host knows.
    pub(super) shown_cursor: Cursor,
    pub(super) told_text_area: Option<TextInputArea>,
    pub(super) audience: Audience,
    pub(super) system_buttons: bool,
}

impl std::fmt::Debug for WindowView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowView")
            .field("is_old", &self.is_old)
            .field("is_unpainted", &self.is_unpainted)
            .field("wake", &self.wake)
            .finish_non_exhaustive()
    }
}

impl WindowView {
    pub(super) fn new(fonts: Fonts) -> Self {
        Self {
            ui: Ui::new(fonts),
            title: String::new(),
            scene: Scene::default(),
            is_old: true,
            is_unpainted: true,
            wake: Wake::Idle,
            postponed: None,
            is_covered: false,
            frame_requested: false,
            surfaces: Vec::new(),
            text_input: None,
            cursor: Cursor::Default,
            pointer: None,
            has_moved: false,
            buttons_held: 0,
            grip: None,
            switching: None,
            subject: None,
            offered: None,
            awaited: None,
            reported_focus: None,
            shown_cursor: Cursor::Default,
            told_text_area: None,
            audience: Audience::default(),
            system_buttons: true,
        }
    }

    /// The interface for assistive technologies, which say the name of the window when the user
    /// comes to it.
    pub(super) fn describe(&self) -> TreeUpdate {
        let mut description = self.ui.accessibility_tree();
        let root = description.tree.as_ref().map(|tree| tree.root);
        let mut nodes = description.nodes.iter_mut();
        if let Some((_, window)) = nodes.find(|(id, _)| Some(*id) == root) {
            window.set_label(self.title.as_str());
        }
        description
    }

    /// Whether the toolkit has something new to draw.
    pub(super) fn is_due(&self, now: Time) -> bool {
        self.is_old || is_past(self.wake, now)
    }

    /// When to draw, or `Idle` for a window that nobody sees.
    pub(super) fn next(&self) -> Wake {
        if self.is_covered {
            Wake::Idle
        } else if let Some(at) = self.postponed {
            Wake::At(at)
        } else if self.is_old || self.is_unpainted {
            Wake::Now
        } else {
            self.wake
        }
    }

    pub(super) fn wants_frame(&self, now: Time) -> bool {
        is_past(self.next(), now)
    }

    pub(super) fn postpone(&mut self, now: Time) {
        self.postponed = Some(now + PATIENCE);
    }

    pub(super) fn placement_of(&self, tab: TabId) -> Option<&SurfacePlacement> {
        self.surfaces.iter().find(|place| place.surface == tab.0)
    }

    pub(super) fn shows(&self, tab: TabId) -> bool {
        self.placement_of(tab).is_some_and(|place| place.visible)
    }
}

fn is_past(wake: Wake, now: Time) -> bool {
    match wake {
        Wake::Now => true,
        Wake::At(at) => at <= now,
        Wake::Idle => false,
    }
}
