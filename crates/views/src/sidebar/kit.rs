//! What the parts drawn later keep of the view: rows once they are in sight, menus once open.

use crate::view::View;
use crate::words::Words;
use solstice_application::Command;
use solstice_application::features::actions;
use solstice_domain::ids::{ItemId, SpaceId};
use solstice_domain::shortcuts::{Platform, action, ids};
use solstice_domain::workspace::MAX_PANES;
use solstice_ui::controls::{MenuItem, Tokens};
use solstice_ui::prelude::Modifiers;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// The actions that have an entry in a menu of the sidebar.
const IN_MENUS: [&str; 20] = [
    ids::NEW_TAB,
    ids::REOPEN_TAB,
    ids::CLOSE_TAB,
    ids::DUPLICATE_TAB,
    ids::RENAME_TAB,
    ids::TOGGLE_PIN,
    ids::TOGGLE_FAVORITE,
    ids::RETURN_HOME,
    ids::COPY_ADDRESS,
    ids::COPY_ADDRESS_AS_MARKDOWN,
    ids::TOGGLE_MUTE,
    ids::RELOAD,
    ids::SEPARATE_SPLIT,
    ids::CLEAR_TODAY,
    ids::NEW_FOLDER,
    ids::NEW_LIVE_FOLDER,
    ids::NEW_SPACE,
    ids::EDIT_SPACE,
    ids::DELETE_SPACE,
    ids::LIBRARY,
];

#[derive(Clone, Debug)]
pub(super) struct Kit {
    pub tokens: Tokens,
    pub words: Words,
    platform: Platform,
    /// The space on screen.
    pub space: SpaceId,
    pub spaces: Rc<[Neighbour]>,
    /// Rows chosen together, from top to bottom.
    pub selection: Rc<[ItemId]>,
    /// The row on screen, if there is room for one more pane next to it.
    pub beside: Option<ItemId>,
    shortcuts: Rc<BTreeMap<&'static str, String>>,
    /// Those of [`IN_MENUS`] that would do nothing now.
    unavailable: Rc<BTreeSet<&'static str>>,
}

/// A space where things can be sent.
#[derive(Clone, Debug)]
pub(super) struct Neighbour {
    pub id: SpaceId,
    pub name: String,
}

impl Kit {
    pub(super) fn new(view: &View<'_>) -> Self {
        let platform = view.state.environment.platform;
        let label = |id: &'static str| {
            let shortcut = view.state.keymap.shortcuts_of(id).first()?;
            Some((id, view.words.keys(*shortcut, platform)))
        };
        let is_unavailable = |id: &&str| !actions::is_available(view.state, view.window, id);
        let workspace = view.state.workspace_of(view.window);
        let spaces = workspace.spaces().iter();
        let selected = &view.window.sidebar.selection;
        let selection = if selected.is_empty() {
            Vec::new()
        } else {
            let mut rows = workspace.items_of(view.window.space);
            rows.retain(|row| selected.contains(row));
            rows
        };
        let full = view.state.active_panes(view.window).len() >= MAX_PANES;
        Self {
            tokens: view.look.tokens,
            words: view.words,
            platform,
            space: view.window.space,
            spaces: spaces
                .map(|space| Neighbour {
                    id: space.id,
                    name: space.name.clone(),
                })
                .collect(),
            selection: selection.into(),
            beside: view.state.active_item(view.window).filter(|_| !full),
            shortcuts: Rc::new(IN_MENUS.into_iter().filter_map(label).collect()),
            unavailable: Rc::new(IN_MENUS.into_iter().filter(is_unavailable).collect()),
        }
    }

    pub(super) fn shortcut(&self, id: &str) -> Option<&str> {
        self.shortcuts.get(id).map(String::as_str)
    }

    /// An entry that does what an action does, under the name of the action.
    pub(super) fn action(&self, id: &str, command: impl Into<Command>) -> MenuItem<Command> {
        let label = action(id).map(|action| self.words.action(action.label_key, action.number));
        self.entry(id, label.unwrap_or_default(), command)
    }

    /// An entry that does what an action does, under a name that fits what it applies to.
    pub(super) fn entry(
        &self,
        id: &str,
        label: impl Into<std::borrow::Cow<'static, str>>,
        command: impl Into<Command>,
    ) -> MenuItem<Command> {
        let item = MenuItem::new(label, command.into());
        match self.shortcut(id) {
            Some(keys) => item.keys(keys.to_owned()),
            None => item,
        }
    }

    /// An action about the space on screen. `None` when it would do nothing: nothing was closed
    /// that could be opened again, or the window is private and nobody edits its space.
    pub(super) fn available(
        &self,
        id: &str,
        command: impl Into<Command>,
    ) -> Option<MenuItem<Command>> {
        (!self.unavailable.contains(id)).then(|| self.action(id, command))
    }

    pub(super) fn selects(&self, item: ItemId) -> bool {
        self.selection.contains(&item)
    }

    /// Whether what is done to this row is done to others too.
    pub(super) fn selects_with_others(&self, item: ItemId) -> bool {
        self.selection.len() > 1 && self.selects(item)
    }

    /// Whether a click adds a row to the selection or takes it away.
    pub(super) fn picks_one_more(&self, modifiers: Modifiers) -> bool {
        match self.platform {
            Platform::MacOs => modifiers.meta,
            Platform::Linux => modifiers.control,
        }
    }
}
