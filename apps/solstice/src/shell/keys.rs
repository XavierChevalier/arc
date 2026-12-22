//! The keyboard: shortcuts first, then the toolkit, then the page.

use super::Shell;
use crate::host::Host;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::features::switcher::SwitcherCommand;
use solstice_application::ports::engine::EditCommand;
use solstice_application::state::Window;
use solstice_application::{Command, Event};
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::shortcuts::ids;
use solstice_platform::shortcut_press;
use solstice_ui::input::{Input, Key, KeyInput, Modifiers, Platform};

/// What makes sense to do again and again while the keys are held.
const REPEATED: [&str; 13] = [
    ids::ZOOM_IN,
    ids::ZOOM_OUT,
    ids::NEXT_TAB,
    ids::PREVIOUS_TAB,
    ids::SWITCH_TAB,
    ids::SWITCH_TAB_BACK,
    ids::MOVE_TAB_UP,
    ids::MOVE_TAB_DOWN,
    ids::FIND_NEXT,
    ids::FIND_PREVIOUS,
    ids::NEXT_SPACE,
    ids::PREVIOUS_SPACE,
    ids::FOCUS_NEXT_PANE,
];

impl Shell {
    pub(super) fn key_down(&mut self, host: &mut dyn Host, id: WindowId, input: KeyInput) {
        let press = shortcut_press(&input);
        if self.core.state().settings_form.recording.is_some() {
            if let Some(press) = press.filter(|_| !input.repeat) {
                let command = SettingsCommand::KeysPressed(press);
                self.dispatch(host, Event::Command(id, command.into()));
            }
            return;
        }
        let is_escape = input.key == Key::Escape && input.modifiers == Modifiers::NONE;
        if is_escape && let Some(command) = self.meaning_of_escape(id) {
            self.dispatch(host, Event::Command(id, command));
            return;
        }
        let action = press.and_then(|press| self.core.state().keymap.action_for(press));
        if let Some(action) = action {
            if !input.repeat || REPEATED.contains(&action) {
                self.dispatch(host, Event::Command(id, Command::Action(action)));
                self.hold_switcher(id, input.modifiers);
            }
            return;
        }
        let consumed = self.forward(host, id, Input::KeyDown(input));
        if is_escape && !consumed {
            self.dispatch(host, Event::Command(id, Command::Dismiss));
        }
    }

    /// A choice of the Edit menu is for whatever has the keyboard: a page, or a field of ours.
    pub(super) fn edit(&mut self, host: &mut dyn Host, command: EditCommand) {
        let Some(id) = self.core.state().front_window() else {
            return;
        };
        let view = self.windows.get(&id);
        let page = view.and_then(|view| view.ui.focused_surface()).map(TabId);
        if let Some(tab) = page {
            let command = Command::Page(tab, PageCommand::Edit(command));
            self.dispatch(host, Event::Command(id, command));
        } else {
            // The toolkit knows these commands by their keys.
            let keys = KeyInput::new(keys_of(command, Platform::CURRENT));
            self.forward(host, id, Input::KeyDown(keys));
        }
    }

    /// What Escape does before the page sees it.
    fn meaning_of_escape(&self, id: WindowId) -> Option<Command> {
        let window = self.core.state().window(id)?;
        if let Some(tab) = window.covering_tab {
            return Some(Command::Page(tab, PageCommand::ExitFullscreen));
        }
        // Otherwise the toolkit knows better what is open, starting with its own menus.
        let page_has_keys = self.windows.get(&id)?.ui.focused_surface().is_some();
        (page_has_keys && has_something_above(window)).then_some(Command::Dismiss)
    }

    /// The switcher of tabs stays open as long as the modifiers of its shortcut are held.
    fn hold_switcher(&mut self, id: WindowId, modifiers: Modifiers) {
        let is_open = |window: &Window| window.switcher().is_some();
        let held = Modifiers {
            shift: false,
            ..modifiers
        };
        if held != Modifiers::NONE
            && self.core.state().window(id).is_some_and(is_open)
            && let Some(view) = self.windows.get_mut(&id)
        {
            view.switching.get_or_insert(held);
        }
    }

    pub(super) fn modifiers_changed(
        &mut self,
        host: &mut dyn Host,
        id: WindowId,
        now_held: Modifiers,
    ) {
        self.forward(host, id, Input::ModifiersChanged(now_held));
        let view = self.windows.get_mut(&id);
        let released =
            view.and_then(|view| view.switching.take_if(|held| !within(*held, now_held)));
        if released.is_some() {
            let command = SwitcherCommand::Commit;
            self.dispatch(host, Event::Command(id, command.into()));
        }
    }

    /// The release of the keys will never be told to a window in the background.
    pub(super) fn abandon_switcher(&mut self, host: &mut dyn Host, id: WindowId) {
        let view = self.windows.get_mut(&id);
        if view.is_some_and(|view| view.switching.take().is_some()) {
            let command = SwitcherCommand::Cancel;
            self.dispatch(host, Event::Command(id, command.into()));
        }
    }

    pub(super) fn release_switcher_if_closed(&mut self) {
        let state = self.core.state();
        for (id, view) in &mut self.windows {
            let window = state.window(*id);
            if window.is_none_or(|window| window.switcher().is_none()) {
                view.switching = None;
            }
        }
    }
}

fn keys_of(command: EditCommand, platform: Platform) -> (Modifiers, Key) {
    let held = match platform {
        Platform::MacOs => Modifiers::META,
        Platform::Linux => Modifiers::CONTROL,
    };
    let with_shift = Modifiers {
        shift: true,
        ..held
    };
    match command {
        EditCommand::Undo => (held, 'z'.into()),
        EditCommand::Redo => (with_shift, 'z'.into()),
        EditCommand::Cut => (held, 'x'.into()),
        EditCommand::Copy => (held, 'c'.into()),
        EditCommand::Paste => (held, 'v'.into()),
        EditCommand::PasteAsPlainText => (with_shift, 'v'.into()),
        EditCommand::Delete => (Modifiers::NONE, Key::Delete),
        EditCommand::SelectAll => (held, 'a'.into()),
    }
}

const fn has_something_above(window: &Window) -> bool {
    window.page_menu.is_some() || window.overlay.is_some() || window.preview.is_some()
}

/// Whether all the modifiers of `wanted` are held.
const fn within(wanted: Modifiers, held: Modifiers) -> bool {
    (!wanted.control || held.control)
        && (!wanted.alt || held.alt)
        && (!wanted.meta || held.meta)
        && (!wanted.shift || held.shift)
}
