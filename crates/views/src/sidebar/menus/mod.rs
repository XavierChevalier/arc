//! What a press with the secondary button offers.

mod folder;
mod space;
mod tab;

pub(super) use folder::of_folder;
pub(super) use space::{of_empty_area, of_space};
pub(super) use tab::{of_split, of_tab};

use super::kit::Kit;
use crate::Element;
use solstice_application::Command;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::ids::ItemId;
use solstice_ui::controls::{MenuItem, menu};
use std::rc::Rc;

type Item = MenuItem<Command>;

/// A menu that is only built once it is open.
pub(super) struct Menu {
    kit: Kit,
    build: Box<dyn Fn(&Kit) -> Element>,
}

impl Menu {
    fn new(kit: &Kit, items: impl Fn(&Kit) -> Vec<Item> + 'static) -> Self {
        Self::of(kit, move |kit| menu(&kit.tokens, items(kit)))
    }

    fn of(kit: &Kit, build: impl Fn(&Kit) -> Element + 'static) -> Self {
        Self {
            kit: kit.clone(),
            build: Box::new(build),
        }
    }

    pub(super) fn open(&self) -> Element {
        (self.build)(&self.kit)
    }
}

/// The other spaces, if there are any.
fn to_another_space(kit: &Kit, items: Vec<ItemId>) -> Option<Item> {
    let others: Rc<[_]> = kit
        .spaces
        .iter()
        .filter(|space| space.id != kit.space)
        .cloned()
        .collect();
    let submenu = move || {
        let choices = others.iter().map(|space| {
            let (items, space_id) = (items.clone(), space.id);
            let command = TabCommand::MoveToSpace {
                items,
                space: space_id,
            };
            MenuItem::new(space.name.clone(), command.into())
        });
        choices.collect()
    };
    (kit.spaces.len() > 1).then(|| MenuItem::submenu(kit.words.row_move_to_space(), submenu))
}

/// Puts a line between groups, none before the first nor after the last.
fn grouped(groups: impl IntoIterator<Item = Vec<Item>>) -> Vec<Item> {
    let mut items = Vec::new();
    for group in groups.into_iter().filter(|group| !group.is_empty()) {
        if !items.is_empty() {
            items.push(MenuItem::separator());
        }
        items.extend(group);
    }
    items
}
