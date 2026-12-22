//! The menu bar at the top of the screen.

use crate::menu_keys::shortcuts;
use crate::reporter::Reporter;
use muda::accelerator::{Key as MenuKey, KeyAccelerator, Modifiers as MenuModifiers, NamedKey};
use muda::{CheckMenuItem, IsMenuItem, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use solstice_application::ports::engine::EditCommand;
use solstice_application::ports::system::{
    Menu, MenuBar, MenuEntry, MenuRole, SystemEvent, SystemItem,
};
use solstice_domain::shortcuts::{Key, KeyPress, Modifiers, Shortcut};
use std::sync::{Arc, Mutex, PoisonError};

/// The keys of our entries in the bar on screen. The views that let the window have them have no
/// other way to know the bar.
static SHOWN: Mutex<Vec<Shortcut>> = Mutex::new(Vec::new());

/// Whether a press is for one of our entries.
pub(super) fn shows(press: KeyPress) -> bool {
    let shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    shown.iter().any(|shortcut| press.may_mean(*shortcut))
}

/// Build the event loop without its default menu, which this one replaces.
pub struct SystemMenuBar {
    /// Menus vanish with this value.
    bar: Option<muda::Menu>,
}

impl std::fmt::Debug for SystemMenuBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemMenuBar").finish_non_exhaustive()
    }
}

impl SystemMenuBar {
    pub fn new(reporter: Reporter) -> Self {
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            reporter.report(SystemEvent::MenuChosen(event.id.0));
        })));
        Self { bar: None }
    }
}

impl MenuBar for SystemMenuBar {
    fn show(&mut self, menus: &[Menu]) {
        let bar = muda::Menu::new();
        for menu in menus {
            match submenu(menu).and_then(|submenu| bar.append(&submenu).map(|()| submenu)) {
                // The system fills these menus only once they are in the bar.
                Ok(submenu) => match menu.role {
                    MenuRole::Ordinary => {}
                    MenuRole::Windows => submenu.set_as_windows_menu_for_nsapp(),
                    MenuRole::Help => submenu.set_as_help_menu_for_nsapp(),
                },
                Err(error) => tracing::error!(%error, menu = menu.title, "a menu is missing"),
            }
        }
        bar.init_for_nsapp();
        *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) = shortcuts(menus);
        self.bar = Some(bar);
    }
}

fn submenu(menu: &Menu) -> muda::Result<Submenu> {
    let submenu = Submenu::new(&menu.title, true);
    for entry in &menu.entries {
        submenu.append(&*item(entry)?)?;
    }
    Ok(submenu)
}

fn item(entry: &MenuEntry) -> muda::Result<Box<dyn IsMenuItem>> {
    Ok(match entry {
        MenuEntry::Separator => Box::new(PredefinedMenuItem::separator()),
        MenuEntry::Submenu(menu) => Box::new(submenu(menu)?),
        MenuEntry::System { item, label } => Box::new(system_item(*item, label)),
        MenuEntry::Action {
            id,
            label,
            shortcut,
            enabled,
            checked,
        } => {
            let shortcut = shortcut.and_then(accelerator);
            let (item, shown): (Box<dyn IsMenuItem>, _) = if let Some(checked) = checked {
                let item = CheckMenuItem::with_id(id, label, *enabled, *checked, None);
                let shown = item.set_key_accelerator(shortcut);
                (Box::new(item), shown)
            } else {
                let item = MenuItem::with_id(id, label, *enabled, None);
                let shown = item.set_key_accelerator(shortcut);
                (Box::new(item), shown)
            };
            if let Err(error) = shown {
                // The entry is worth more than the reminder of its keys.
                tracing::warn!(%error, id, "a menu cannot show a shortcut");
            }
            item
        }
    })
}

fn system_item(item: SystemItem, label: &str) -> PredefinedMenuItem {
    let label = Some(label);
    match item {
        SystemItem::Edit(command) => match command {
            EditCommand::Undo => PredefinedMenuItem::undo(label),
            EditCommand::Redo => PredefinedMenuItem::redo(label),
            EditCommand::Cut => PredefinedMenuItem::cut(label),
            EditCommand::Copy => PredefinedMenuItem::copy(label),
            EditCommand::Paste => PredefinedMenuItem::paste(label),
            EditCommand::PasteAsPlainText => PredefinedMenuItem::paste_and_match_style(label),
            EditCommand::Delete => PredefinedMenuItem::delete(label),
            EditCommand::SelectAll => PredefinedMenuItem::select_all(label),
        },
        SystemItem::Services => PredefinedMenuItem::services(label),
        SystemItem::HideApplication => PredefinedMenuItem::hide(label),
        SystemItem::HideOthers => PredefinedMenuItem::hide_others(label),
        SystemItem::ShowAll => PredefinedMenuItem::show_all(label),
        SystemItem::Minimize => PredefinedMenuItem::minimize(label),
        SystemItem::Zoom => PredefinedMenuItem::maximize(label),
        SystemItem::BringAllToFront => PredefinedMenuItem::bring_all_to_front(label),
    }
}

/// `None` for the rare keys that menus cannot show; the shortcut itself still works.
fn accelerator(shortcut: Shortcut) -> Option<KeyAccelerator> {
    let Modifiers {
        control,
        alt,
        shift,
        meta,
    } = shortcut.modifiers;
    let modifiers = [
        (control, MenuModifiers::CONTROL),
        (alt, MenuModifiers::ALT),
        (shift, MenuModifiers::SHIFT),
        (meta, MenuModifiers::META),
    ]
    .into_iter()
    .filter_map(|(held, modifier)| held.then_some(modifier))
    .collect();
    let key = match shortcut.key {
        // Upper case would mean that Shift is held.
        Key::Char(c) => return Some(KeyAccelerator::new(modifiers, character(c))),
        Key::Space => return Some(KeyAccelerator::new(modifiers, character(' '))),
        Key::Function(number) => format!("F{number}").parse().ok()?,
        Key::Backspace => NamedKey::Backspace,
        Key::Delete => NamedKey::Delete,
        Key::Down => NamedKey::ArrowDown,
        Key::End => NamedKey::End,
        Key::Enter => NamedKey::Enter,
        Key::Escape => NamedKey::Escape,
        Key::Home => NamedKey::Home,
        Key::Left => NamedKey::ArrowLeft,
        Key::PageDown => NamedKey::PageDown,
        Key::PageUp => NamedKey::PageUp,
        Key::Right => NamedKey::ArrowRight,
        Key::Tab => NamedKey::Tab,
        Key::Up => NamedKey::ArrowUp,
    };
    Some(KeyAccelerator::new(modifiers, MenuKey::Named(key)))
}

fn character(c: char) -> MenuKey {
    MenuKey::Character(c.to_lowercase().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_domain::shortcuts::{Platform, catalogue};

    #[test]
    fn menus_can_show_every_default_shortcut() {
        for action in catalogue() {
            for shortcut in action.default_shortcuts(Platform::MacOs) {
                assert!(accelerator(shortcut).is_some(), "{shortcut:?}");
            }
        }
    }

    #[test]
    fn letters_do_not_ask_for_shift() {
        let shortcut = Shortcut::parse("CmdOrCtrl+T", Platform::MacOs).unwrap();
        let expected = KeyAccelerator::new(MenuModifiers::META, character('t'));
        assert_eq!(accelerator(shortcut), Some(expected));
    }
}
