//! The icon of each action: what it does, not the family it belongs to.

use solstice_domain::shortcuts::ids;

pub(super) fn of_action(id: &str) -> Option<&'static str> {
    of_tabs(id)
        .or_else(|| of_places(id))
        .or_else(|| of_page(id))
}

fn of_tabs(id: &str) -> Option<&'static str> {
    Some(match id {
        ids::NEW_TAB => "plus",
        ids::CLOSE_TAB | ids::CLOSE_PANE => "close",
        ids::REOPEN_TAB => "history",
        ids::TOGGLE_PIN => "pin",
        ids::TOGGLE_FAVORITE => "star",
        ids::DUPLICATE_TAB => "layers",
        ids::RENAME_TAB => "edit",
        ids::RETURN_HOME => "home",
        ids::COPY_ADDRESS => "copy",
        ids::COPY_CLEAN_ADDRESS => "sparkle",
        ids::COPY_ADDRESS_AS_MARKDOWN => "text",
        ids::NEXT_TAB | ids::MOVE_TAB_DOWN => "chevron-down",
        ids::PREVIOUS_TAB | ids::MOVE_TAB_UP => "chevron-up",
        ids::SWITCH_TAB | ids::SWITCH_TAB_BACK => "history",
        ids::CLEAR_TODAY => "sweep",
        ids::TIDY_TITLES => "type",
        ids::SPLIT_RIGHT => "split-right",
        ids::SPLIT_BELOW => "split-down",
        ids::FOCUS_NEXT_PANE => "chevron-right",
        ids::FOCUS_PREVIOUS_PANE => "chevron-left",
        ids::SEPARATE_SPLIT => "pane-out",
        _ => return None,
    })
}

fn of_places(id: &str) -> Option<&'static str> {
    Some(match id {
        ids::NEW_SPACE => "sun",
        ids::EDIT_SPACE => "palette",
        ids::DELETE_SPACE | ids::CLEAR_BROWSING_DATA => "trash",
        ids::NEXT_SPACE => "chevron-right",
        ids::PREVIOUS_SPACE => "chevron-left",
        ids::NEW_FOLDER => "folder-plus",
        ids::NEW_LIVE_FOLDER => "rss",
        ids::NEW_WINDOW => "window",
        ids::NEW_PRIVATE_WINDOW => "window-private",
        ids::NEW_MINI_WINDOW => "mini-window",
        ids::MOVE_TO_SPACE | ids::PROMOTE_PREVIEW => "arrow-up-right",
        ids::MINIMIZE_WINDOW => "window-minimize",
        ids::CLOSE_WINDOW | ids::CLOSE_PREVIEW | ids::QUIT => "close",
        ids::LIBRARY => "library",
        ids::HISTORY => "history",
        ids::DOWNLOADS => "download",
        ids::ARCHIVE => "archive",
        ids::NEW_BOARD => "board",
        ids::NEW_NOTE => "note",
        ids::SETTINGS => "settings",
        ids::IMPORT_DATA => "package",
        ids::SET_DEFAULT_BROWSER => "check",
        _ => return None,
    })
}

fn of_page(id: &str) -> Option<&'static str> {
    Some(match id {
        ids::EDIT_ADDRESS => "link",
        ids::SHOW_ACTIONS => "bolt",
        ids::TOGGLE_SIDEBAR => "sidebar",
        ids::TOGGLE_TOOLBAR => "window",
        ids::FULL_SCREEN => "maximize",
        ids::BACK => "back",
        ids::FORWARD => "forward",
        ids::RELOAD | ids::HARD_RELOAD => "reload",
        ids::STOP => "stop",
        ids::FIND => "search",
        ids::FIND_NEXT => "chevron-down",
        ids::FIND_PREVIOUS => "chevron-up",
        ids::ZOOM_IN => "zoom-in",
        ids::ZOOM_OUT => "zoom-out",
        ids::ZOOM_RESET => "target",
        ids::PRINT => "printer",
        ids::SAVE_PDF => "file",
        ids::CAPTURE => "crop",
        ids::CAPTURE_FULL_PAGE => "camera",
        ids::VIEW_SOURCE => "code",
        ids::DEVELOPER_TOOLS => "cursor",
        ids::TOGGLE_MUTE => "volume-off",
        ids::TOGGLE_PLAYBACK => "play",
        ids::MINI_PLAYER => "video",
        ids::NEW_TWEAK => "brush",
        ids::TOGGLE_TWEAK => "sliders",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_domain::shortcuts::catalogue;
    use solstice_render::icon_names;

    #[test]
    fn every_action_of_the_command_bar_has_an_icon_that_exists() {
        for action in catalogue().filter(|action| action.listed) {
            let icon = of_action(action.id);
            let exists = icon.is_some_and(|icon| icon_names().any(|name| name == icon));
            assert!(exists, "{}: {icon:?}", action.id);
        }
    }

    #[test]
    fn an_action_looks_like_what_it_does() {
        assert_eq!(of_action(ids::CLOSE_TAB), Some("close"));
        assert_eq!(of_action(ids::TOGGLE_SIDEBAR), Some("sidebar"));
        assert_eq!(of_action(ids::ARCHIVE), Some("archive"));
    }
}
