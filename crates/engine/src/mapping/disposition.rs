use cef::WindowOpenDisposition;
use solstice_domain::page::Disposition;

/// What to do with a link or a script that does not target the current page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opening {
    /// Chromium goes on in the same page.
    SamePage,
    Elsewhere(Disposition),
    /// Alt+click on a link.
    Download,
    Nothing,
}

pub(crate) fn opening(wanted: WindowOpenDisposition) -> Opening {
    match wanted {
        WindowOpenDisposition::CURRENT_TAB => Opening::SamePage,
        WindowOpenDisposition::SINGLETON_TAB
        | WindowOpenDisposition::NEW_FOREGROUND_TAB
        | WindowOpenDisposition::SWITCH_TO_TAB => Opening::Elsewhere(Disposition::NewTab),
        WindowOpenDisposition::NEW_BACKGROUND_TAB => Opening::Elsewhere(Disposition::BackgroundTab),
        WindowOpenDisposition::NEW_POPUP | WindowOpenDisposition::NEW_PICTURE_IN_PICTURE => {
            Opening::Elsewhere(Disposition::MiniWindow)
        }
        // Only a click with Shift asks for a whole window. It opens above the page instead: a
        // glance is what people want from it, and a preview is one step away from a tab.
        WindowOpenDisposition::NEW_WINDOW => Opening::Elsewhere(Disposition::Preview),
        WindowOpenDisposition::OFF_THE_RECORD => Opening::Elsewhere(Disposition::NewWindow),
        WindowOpenDisposition::NEW_SPLIT_VIEW => Opening::Elsewhere(Disposition::Split),
        WindowOpenDisposition::SAVE_TO_DISK => Opening::Download,
        _ => Opening::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn middle_click_opens_behind_and_shift_click_above() {
        assert_eq!(
            opening(WindowOpenDisposition::NEW_BACKGROUND_TAB),
            Opening::Elsewhere(Disposition::BackgroundTab)
        );
        assert_eq!(
            opening(WindowOpenDisposition::NEW_WINDOW),
            Opening::Elsewhere(Disposition::Preview)
        );
    }

    #[test]
    fn a_window_with_features_is_a_mini_window() {
        assert_eq!(
            opening(WindowOpenDisposition::NEW_POPUP),
            Opening::Elsewhere(Disposition::MiniWindow)
        );
    }

    #[test]
    fn alt_click_saves_the_target() {
        assert_eq!(
            opening(WindowOpenDisposition::SAVE_TO_DISK),
            Opening::Download
        );
    }

    #[test]
    fn an_ignored_or_unknown_wish_opens_nothing() {
        assert_eq!(
            opening(WindowOpenDisposition::IGNORE_ACTION),
            Opening::Nothing
        );
        assert_eq!(opening(WindowOpenDisposition::UNKNOWN), Opening::Nothing);
    }
}
