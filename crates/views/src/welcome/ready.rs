//! What is worth knowing on the first day.

use super::remark;
use crate::Element;
use crate::library::parts::group;
use crate::view::View;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::ports::system::DefaultBrowser;
use solstice_domain::shortcuts::ids;
use solstice_ui::controls::{ButtonLook, button, shortcut_hint};
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>) -> Vec<Element> {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let platform = view.state.environment.platform;
    let keys = |action: &str| {
        let shortcuts = view.state.keymap.shortcuts_of(action);
        let keys = shortcuts.first().map(|keys| words.keys(*keys, platform));
        keys.map(|keys| shortcut_hint(tokens, keys))
    };
    let tips = [
        (
            "search",
            words.welcome_go_anywhere(),
            words.welcome_go_anywhere_note(),
            ids::NEW_TAB,
        ),
        (
            "bolt",
            words.welcome_find_actions(),
            words.welcome_find_actions_note(),
            ids::SHOW_ACTIONS,
        ),
        (
            "sidebar",
            words.welcome_only_the_page(),
            words.welcome_only_the_page_note(),
            ids::TOGGLE_SIDEBAR,
        ),
    ];
    let tips = tips
        .map(|(picto, title, note, action)| remark(view, picto, title, Some(note), keys(action)));
    let mut cards = vec![group(view).padding(4.0).children(tips)];
    if view.state.default_browser != DefaultBrowser::Yes {
        cards.push(default_browser(view));
    }
    cards
}

fn default_browser(view: &View<'_>) -> Element {
    let words = view.words;
    let accept = button(
        &view.look.on_panel(),
        ButtonLook::Plain,
        words.settings_make_default(),
    )
    .on_click(SettingsCommand::MakeDefaultBrowser.into());
    let remark = remark(view, "globe", words.welcome_default(), None, Some(accept));
    group(view)
        .key("default")
        .padding(4.0)
        .child(remark)
        .presence(Presence::fade().collapse(), motion::ROWS)
}
