//! The menus macOS shows at the top of the screen.

use crate::words::Words;
use solstice_application::State;
use solstice_application::features::actions;
use solstice_application::ports::engine::EditCommand;
use solstice_application::ports::system::{Menu, MenuEntry, MenuRole, SystemItem};
use solstice_application::state::{Window, WindowKind};
use solstice_domain::shortcuts::{action, ids};
use std::borrow::Cow;

pub fn menu_bar(state: &State) -> Vec<Menu> {
    let bar = Bar {
        state,
        window: state.front_window().and_then(|id| state.window(id)),
        words: Words::new(state.language()),
    };
    vec![
        bar.application(),
        bar.file(),
        bar.edit(),
        bar.view(),
        bar.spaces(),
        bar.tabs(),
        bar.history(),
        bar.windows(),
        bar.help(),
    ]
}

struct Bar<'a> {
    state: &'a State,
    window: Option<&'a Window>,
    words: Words,
}

impl Bar<'_> {
    fn application(&self) -> Menu {
        let words = self.words;
        let hiding = vec![
            system(SystemItem::HideApplication, words.menu_hide_application()),
            system(SystemItem::HideOthers, words.menu_hide_others()),
            system(SystemItem::ShowAll, words.menu_show_all()),
        ];
        let groups = [
            self.actions(&[ids::SETTINGS, ids::SET_DEFAULT_BROWSER]),
            self.actions(&[ids::IMPORT_DATA, ids::CLEAR_BROWSING_DATA]),
            vec![system(SystemItem::Services, words.menu_services())],
            hiding,
            self.actions(&[ids::QUIT]),
        ];
        menu("Solstice".into(), groups)
    }

    fn file(&self) -> Menu {
        let groups = [
            self.actions(&[
                ids::NEW_TAB,
                ids::NEW_WINDOW,
                ids::NEW_PRIVATE_WINDOW,
                ids::NEW_MINI_WINDOW,
            ]),
            self.actions(&[ids::NEW_BOARD, ids::NEW_NOTE]),
            self.actions(&[ids::EDIT_ADDRESS]),
            self.actions(&[ids::REOPEN_TAB, ids::CLOSE_TAB, ids::CLOSE_WINDOW]),
            self.actions(&[ids::CAPTURE, ids::CAPTURE_FULL_PAGE]),
            self.actions(&[ids::SAVE_PDF, ids::PRINT]),
        ];
        menu(self.words.menu_file(), groups)
    }

    fn edit(&self) -> Menu {
        let words = self.words;
        let edit = |command, label| system(SystemItem::Edit(command), label);
        let groups = [
            vec![
                edit(EditCommand::Undo, words.page_menu_undo()),
                edit(EditCommand::Redo, words.page_menu_redo()),
            ],
            vec![
                edit(EditCommand::Cut, words.page_menu_cut()),
                edit(EditCommand::Copy, words.page_menu_copy()),
                edit(EditCommand::Paste, words.page_menu_paste()),
                edit(EditCommand::PasteAsPlainText, words.page_menu_paste_plain()),
                edit(EditCommand::SelectAll, words.page_menu_select_all()),
            ],
            self.actions(&[
                ids::COPY_ADDRESS,
                ids::COPY_CLEAN_ADDRESS,
                ids::COPY_ADDRESS_AS_MARKDOWN,
            ]),
            self.actions(&[ids::FIND, ids::FIND_NEXT, ids::FIND_PREVIOUS]),
        ];
        menu(self.words.menu_edit(), groups)
    }

    fn view(&self) -> Menu {
        let groups = [
            self.actions(&[ids::TOGGLE_SIDEBAR, ids::TOGGLE_TOOLBAR, ids::FULL_SCREEN]),
            self.actions(&[ids::RELOAD, ids::HARD_RELOAD, ids::STOP]),
            self.actions(&[ids::ZOOM_IN, ids::ZOOM_OUT, ids::ZOOM_RESET]),
            self.actions(&[ids::NEW_TWEAK, ids::TOGGLE_TWEAK]),
            self.actions(&[ids::VIEW_SOURCE, ids::DEVELOPER_TOOLS]),
        ];
        menu(self.words.menu_view(), groups)
    }

    fn spaces(&self) -> Menu {
        let groups = [
            self.actions(&[ids::NEW_SPACE, ids::EDIT_SPACE, ids::DELETE_SPACE]),
            self.actions(&[ids::NEW_FOLDER, ids::NEW_LIVE_FOLDER]),
            self.actions(&[ids::NEXT_SPACE, ids::PREVIOUS_SPACE]),
            self.space_names(),
        ];
        menu(self.words.menu_spaces(), groups)
    }

    /// The spaces themselves, with a tick on the one that is open.
    fn space_names(&self) -> Vec<MenuEntry> {
        let Some(window) = self.window else {
            return Vec::new();
        };
        let spaces = self.state.workspace_of(window).spaces().iter();
        let entries = spaces.zip(ids::GO_TO_SPACE).filter_map(|(space, id)| {
            let name = Cow::Owned(space.name.clone());
            let open = window.kind != WindowKind::Mini && window.space == space.id;
            self.entry(id, Some(name), Some(open))
        });
        entries.collect()
    }

    fn tabs(&self) -> Menu {
        let split = [
            self.actions(&[ids::SPLIT_RIGHT, ids::SPLIT_BELOW]),
            self.actions(&[ids::FOCUS_NEXT_PANE, ids::FOCUS_PREVIOUS_PANE]),
            self.actions(&[ids::CLOSE_PANE, ids::SEPARATE_SPLIT]),
        ];
        let nested = vec![
            MenuEntry::Submenu(menu(self.words.menu_split(), split)),
            MenuEntry::Submenu(menu(
                self.words.menu_go_to_tab(),
                [self.actions(&ids::GO_TO_TAB)],
            )),
        ];
        let groups = [
            self.actions(&[
                ids::TOGGLE_PIN,
                ids::TOGGLE_FAVORITE,
                ids::RENAME_TAB,
                ids::DUPLICATE_TAB,
                ids::RETURN_HOME,
            ]),
            self.actions(&[ids::TOGGLE_MUTE, ids::TOGGLE_PLAYBACK, ids::MINI_PLAYER]),
            self.actions(&[ids::NEXT_TAB, ids::PREVIOUS_TAB]),
            self.actions(&[ids::SWITCH_TAB, ids::SWITCH_TAB_BACK]),
            nested,
            self.actions(&[ids::MOVE_TAB_UP, ids::MOVE_TAB_DOWN, ids::MOVE_TO_SPACE]),
            self.actions(&[ids::TIDY_TITLES, ids::CLEAR_TODAY]),
        ];
        menu(self.words.menu_tabs(), groups)
    }

    fn history(&self) -> Menu {
        let groups = [
            self.actions(&[ids::BACK, ids::FORWARD]),
            self.actions(&[ids::HISTORY, ids::ARCHIVE, ids::DOWNLOADS, ids::LIBRARY]),
        ];
        menu(self.words.menu_history(), groups)
    }

    fn windows(&self) -> Menu {
        let mut size = self.actions(&[ids::MINIMIZE_WINDOW]);
        size.push(system(SystemItem::Zoom, self.words.menu_zoom_window()));
        let front = system(
            SystemItem::BringAllToFront,
            self.words.menu_bring_to_front(),
        );
        let groups = [
            size,
            self.actions(&[ids::PROMOTE_PREVIEW, ids::CLOSE_PREVIEW]),
            vec![front],
        ];
        Menu {
            role: MenuRole::Windows,
            ..menu(self.words.menu_window(), groups)
        }
    }

    fn help(&self) -> Menu {
        Menu {
            role: MenuRole::Help,
            ..menu(self.words.menu_help(), [self.actions(&[ids::SHOW_ACTIONS])])
        }
    }

    fn actions(&self, ids: &[&str]) -> Vec<MenuEntry> {
        let entries = ids.iter().map(|id| self.entry(id, None, self.tick(id)));
        entries.flatten().collect()
    }

    fn entry(
        &self,
        id: &str,
        label: Option<Cow<'static, str>>,
        checked: Option<bool>,
    ) -> Option<MenuEntry> {
        let action = action(id)?;
        let label = label.unwrap_or_else(|| self.words.action(action.label_key, action.number));
        let enabled = match self.window {
            Some(window) => actions::is_available(self.state, window, id),
            None => actions::is_available_without_window(id),
        };
        Some(MenuEntry::Action {
            id: id.to_owned(),
            label: label.into_owned(),
            shortcut: self.state.keymap.shortcuts_of(id).first().copied(),
            enabled,
            checked,
        })
    }

    /// Entries that say whether something is there carry a tick.
    fn tick(&self, id: &str) -> Option<bool> {
        match id {
            ids::TOGGLE_SIDEBAR => Some(self.window.is_some_and(|window| window.sidebar.docked)),
            ids::TOGGLE_TOOLBAR => Some(self.state.settings.show_toolbar),
            ids::FULL_SCREEN => Some(self.window.is_some_and(|window| window.fullscreen)),
            _ => None,
        }
    }
}

fn system(item: SystemItem, label: Cow<'static, str>) -> MenuEntry {
    MenuEntry::System {
        item,
        label: label.into_owned(),
    }
}

/// Puts a line between groups that have something to show.
fn menu(title: Cow<'static, str>, groups: impl IntoIterator<Item = Vec<MenuEntry>>) -> Menu {
    let mut entries = Vec::new();
    for group in groups.into_iter().filter(|group| !group.is_empty()) {
        if !entries.is_empty() {
            entries.push(MenuEntry::Separator);
        }
        entries.extend(group);
    }
    Menu {
        title: title.into_owned(),
        role: MenuRole::Ordinary,
        entries,
    }
}
